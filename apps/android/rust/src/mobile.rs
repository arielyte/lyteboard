use std::{
    collections::{BTreeMap, VecDeque},
    net::SocketAddr,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use lyteboard_core::{
    bulk::{self, Media, Payload},
    peer::{Endpoint, PairingStatus, lan},
};
use lyteboard_protocol::peer::{LanInvite, NoiseKey, validate_lan_address};
use tokio::{
    sync::{Notify, OwnedSemaphorePermit, Semaphore, mpsc, oneshot},
    task::JoinHandle,
    time::{Instant, sleep, timeout},
};
use zeroize::Zeroizing;

mod transfer;

const RETRY_MAX: Duration = Duration::from_secs(30);
const HINT_LIFETIME: Duration = Duration::from_secs(120);

#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum MobileError {
    #[error("{message}")]
    Operation { message: String },
}

impl MobileError {
    pub(crate) fn message(message: impl Into<String>) -> Self {
        Self::Operation {
            message: message.into(),
        }
    }
}

#[uniffi::export(callback_interface)]
pub trait LanAccess: Send + Sync {
    fn is_on_link(&self, numeric_ip: String) -> bool;
}

#[derive(Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Connection {
    Offline,
    Connecting,
    Connected,
}

#[derive(uniffi::Record)]
pub struct Device {
    pub id: String,
    pub label: String,
    pub address: Option<String>,
    pub connection: Connection,
}

#[derive(Clone, Default, uniffi::Enum)]
pub enum PairState {
    #[default]
    Idle,
    Connecting,
    Compare {
        code: String,
    },
    WaitingForPeer,
    Complete,
    Failed {
        message: String,
    },
}

#[derive(Clone, Copy, uniffi::Enum)]
pub enum Kind {
    Text,
    Png,
    Jpeg,
    Webp,
}

impl From<Kind> for Media {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Text => Self::Text,
            Kind::Png => Self::Png,
            Kind::Jpeg => Self::Jpeg,
            Kind::Webp => Self::Webp,
        }
    }
}

impl From<Media> for Kind {
    fn from(kind: Media) -> Self {
        match kind {
            Media::Text => Self::Text,
            Media::Png => Self::Png,
            Media::Jpeg => Self::Jpeg,
            Media::Webp => Self::Webp,
        }
    }
}

#[derive(uniffi::Record)]
pub struct Received {
    pub sequence: u64,
    pub device_id: String,
    pub kind: Kind,
    pub size: u32,
    pub sha256: String,
}

#[derive(uniffi::Record)]
pub struct HistoryItem {
    pub device_id: String,
    pub kind: Kind,
    pub sent: bool,
    pub timestamp: u64,
    pub bytes: Vec<u8>,
}

#[derive(uniffi::Record)]
pub struct Outgoing {
    pub id: String,
    pub device_id: String,
    pub state: String,
}

#[derive(uniffi::Record)]
pub struct Snapshot {
    pub id: String,
    pub devices: Vec<Device>,
    pub revoked_devices: Vec<Device>,
    pub pairing: PairState,
    pub send_status: String,
    pub outgoing: Vec<Outgoing>,
    pub outgoing_error: Option<String>,
    pub latest: Option<Received>,
}

#[derive(uniffi::Object)]
pub struct Mobile {
    driver: Option<(tokio::runtime::Handle, oneshot::Sender<()>)>,
    engine: Arc<Engine>,
}

struct Engine {
    #[cfg(target_os = "android")]
    outbox: Result<lyteboard_core::outbox::Outbox, String>,
    endpoint: Endpoint,
    label: String,
    access: Box<dyn LanAccess>,
    model: Mutex<Model>,
    outgoing: Arc<Semaphore>,
    incoming: Arc<Semaphore>,
    dialing: Semaphore,
}

#[derive(Default)]
struct Model {
    active: bool,
    sequence: u64,
    pairing: PairState,
    pair: Option<PairJob>,
    peers: BTreeMap<NoiseKey, Peer>,
    hints: BTreeMap<NoiseKey, (SocketAddr, Instant)>,
    latest: Option<(u64, NoiseKey, Arc<Payload>)>,
    incoming: VecDeque<(u64, NoiseKey, Arc<Payload>)>,
    notifications: VecDeque<u64>,
    collect_history: bool,
    history_bytes: usize,
    history: VecDeque<(NoiseKey, bool, u64, Arc<Payload>)>,
    send_status: String,
    sending: Option<NoiseKey>,
}

struct PairJob {
    id: u64,
    task: JoinHandle<()>,
    approval: Option<oneshot::Sender<String>>,
}

struct Peer {
    id: u64,
    task: JoinHandle<()>,
    state: Connection,
    sender: Option<mpsc::Sender<Job>>,
    wake: Arc<Notify>,
}

struct Job {
    kind: Media,
    bytes: Zeroizing<Vec<u8>>,
    permit: OwnedSemaphorePermit,
}

#[uniffi::export]
pub fn open_mobile(label: String, access: Box<dyn LanAccess>) -> Result<Arc<Mobile>, MobileError> {
    #[cfg(target_os = "android")]
    {
        let endpoint = super::keystore::PREPARED
            .lock()
            .map_err(|_| MobileError::message("Profile initialization failed."))?
            .take()
            .ok_or_else(|| MobileError::message("Android credential store was not initialized."))?;
        Mobile::with_endpoint(endpoint, label, access).map(Arc::new)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (label, access);
        Err(MobileError::message("Android Keystore is required."))
    }
}

impl Mobile {
    #[cfg(target_os = "android")]
    fn with_endpoint(
        endpoint: Endpoint,
        label: String,
        access: Box<dyn LanAccess>,
    ) -> Result<Self, MobileError> {
        lyteboard_protocol::peer::validate_label(&label)
            .map_err(|_| MobileError::message("Invalid device label."))?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| MobileError::message("Could not start the LAN worker."))?;
        // Keep a dedicated driver running even while Kotlin is idle.
        let handle = runtime.handle().clone();
        let (done, stopped) = oneshot::channel::<()>();
        std::thread::Builder::new()
            .name("lyteboard-lan".into())
            .spawn(move || {
                let _ = runtime.block_on(stopped);
                runtime.shutdown_background();
            })
            .map_err(|_| MobileError::message("Could not start the LAN worker."))?;
        Ok(Self {
            driver: Some((handle, done)),
            engine: Arc::new(Engine {
                outbox: endpoint.open_outbox().map_err(|error| error.to_string()),
                endpoint,
                label,
                access,
                model: Mutex::default(),
                outgoing: Arc::new(Semaphore::new(1)),
                incoming: Arc::new(Semaphore::new(2)),
                dialing: Semaphore::new(4),
            }),
        })
    }

    fn handle(&self) -> &tokio::runtime::Handle {
        &self
            .driver
            .as_ref()
            .expect("driver exists while Mobile is live")
            .0
    }
}

#[uniffi::export]
impl Mobile {
    pub fn set_active(&self, active: bool) {
        let mut model = self.engine.model();
        if model.active == active {
            return;
        }
        model.active = active;
        if active {
            self.engine.schedule(self.handle(), &mut model);
        } else {
            model.pause();
        }
    }

    pub fn snapshot(&self) -> Result<Snapshot, MobileError> {
        let model = self.engine.model();
        let devices = self
            .engine
            .endpoint
            .trusted_devices()
            .map_err(|error| MobileError::message(error.to_string()))?;
        #[cfg(target_os = "android")]
        let outgoing = self
            .engine
            .outbox
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|queue| queue.rows().map_err(|error| error.to_string()))
            .map(|rows| {
                rows.into_iter()
                    .map(|row| Outgoing {
                        id: hex::encode(row.id),
                        device_id: hex::encode(row.peer),
                        state: row.state.label().into(),
                    })
                    .collect()
            });
        #[cfg(not(target_os = "android"))]
        let outgoing: Result<Vec<Outgoing>, String> = Ok(Vec::new());
        let (outgoing, outgoing_error) = match outgoing {
            Ok(rows) => (rows, None),
            Err(error) => (Vec::new(), Some(error)),
        };
        Ok(Snapshot {
            outgoing,
            outgoing_error,
            revoked_devices: self
                .engine
                .endpoint
                .revoked_devices()
                .map_err(|e| MobileError::message(e.to_string()))?
                .into_iter()
                .map(|device| Device {
                    id: hex::encode(device.noise_key),
                    label: device.label,
                    address: device.last_known_address.map(|a| a.to_string()),
                    connection: Connection::Offline,
                })
                .collect(),
            id: hex::encode(self.engine.endpoint.noise_key()),
            devices: devices
                .into_iter()
                .map(|device| Device {
                    id: hex::encode(device.noise_key),
                    label: device.label,
                    address: device.last_known_address.map(|address| address.to_string()),
                    connection: model
                        .peers
                        .get(&device.noise_key)
                        .map_or(Connection::Offline, |peer| peer.state),
                })
                .collect(),
            pairing: model.pairing.clone(),
            send_status: model.send_status.clone(),
            latest: model
                .latest
                .as_ref()
                .map(|(sequence, peer, payload)| Received {
                    sequence: *sequence,
                    device_id: hex::encode(peer),
                    kind: payload.media().into(),
                    size: payload.bytes().len() as u32,
                    sha256: hex::encode(payload.digest()),
                }),
        })
    }

    pub fn set_history_enabled(&self, enabled: bool) {
        let mut model = self.engine.model();
        model.collect_history = enabled;
        if !enabled {
            model.history.clear();
            model.history_bytes = 0;
        }
    }

    pub fn next_history_item(&self) -> Option<HistoryItem> {
        let mut model = self.engine.model();
        let (key, sent, timestamp, payload) = model.history.pop_front()?;
        model.history_bytes -= payload.bytes().len();
        Some(HistoryItem {
            device_id: hex::encode(key),
            kind: payload.media().into(),
            sent,
            timestamp,
            bytes: payload.bytes().to_vec(),
        })
    }

    /// The OS reported a change to the local network. Old discovery hints and sockets
    /// may belong to a different interface. Retain the authenticated device registry.
    pub fn network_changed(&self) {
        let mut model = self.engine.model();
        if model.active {
            model.invalidate_connections();
            self.engine.schedule(self.handle(), &mut model);
        }
    }

    /// Existing wire records have no authenticated sensitivity provenance.
    pub fn notification_preview(&self, sequence: u64, enabled: bool) -> Option<String> {
        let model = self.engine.model();
        model.incoming.iter().find(|entry| entry.0 == sequence)?;
        lyteboard_core::notification::preview(enabled, None, None)
    }

    pub fn received_bytes(&self, sequence: u64) -> Result<Vec<u8>, MobileError> {
        self.engine
            .model()
            .incoming
            .iter()
            .find(|entry| entry.0 == sequence)
            .map(|entry| entry.2.bytes().to_vec())
            .ok_or_else(|| MobileError::message("That received item is no longer available."))
    }

    /// Drain acceptance events independently of optional history and UI snapshots.
    pub fn next_received_notification(&self) -> Option<Received> {
        self.engine.model().next_notification()
    }

    pub fn import_invitation(&self, invitation: String) -> Result<(), MobileError> {
        let invitation = Zeroizing::new(invitation);
        let parsed = LanInvite::decode_qr(&invitation)
            .map_err(|_| MobileError::message("Invalid LAN invitation."))?;
        let mut model = self.engine.model();
        if !model.active || model.pair.is_some() {
            return Err(MobileError::message(
                "Open Lyteboard and finish the current pairing first.",
            ));
        }
        let id = model.next();
        let engine = Arc::clone(&self.engine);
        let task = self.handle().spawn(async move {
            let result = engine.pair(id, &invitation, parsed.address).await;
            let mut model = engine.model();
            if model.pair.as_ref().is_some_and(|job| job.id == id) {
                model.pair = None;
                model.pairing = match result {
                    Ok(()) => PairState::Complete,
                    Err(message) => PairState::Failed { message },
                };
                engine.schedule(&tokio::runtime::Handle::current(), &mut model);
            }
        });
        model.pairing = PairState::Connecting;
        model.pair = Some(PairJob {
            id,
            task,
            approval: None,
        });
        Ok(())
    }

    pub fn confirm_pairing(&self, code: String) -> Result<(), MobileError> {
        let mut model = self.engine.model();
        let sender = model
            .pair
            .as_mut()
            .and_then(|job| job.approval.take())
            .ok_or_else(|| MobileError::message("There is no code to approve."))?;
        sender
            .send(code)
            .map_err(|_| MobileError::message("Pairing has expired."))?;
        model.pairing = PairState::WaitingForPeer;
        Ok(())
    }

    pub fn cancel_pairing(&self) {
        self.engine.model().cancel_pairing();
    }

    /// A numeric socket address is always a hint. KK checks the already trusted pin.
    pub fn connect(&self, device_id: String, address: String) -> Result<String, MobileError> {
        let peer = parse_pin(&device_id)?;
        let address = address
            .parse()
            .map_err(|_| MobileError::message("Enter a numeric IP and port."))?;
        validate_lan_address(address).map_err(|_| MobileError::message("Invalid LAN address."))?;
        if !self.engine.access.is_on_link(address.ip().to_string()) {
            return Err(MobileError::message(
                "Address is outside the local network.",
            ));
        }
        let mut model = self.engine.model();
        if !model.active || !self.engine.is_trusted(peer) {
            return Err(MobileError::message(
                "Open Lyteboard and select a trusted device.",
            ));
        }
        model.incoming.retain(|entry| entry.1 != peer);
        model.remove_peer(peer);
        model.hints.insert(peer, (address, Instant::now()));
        self.engine.schedule(self.handle(), &mut model);
        Ok(address.to_string())
    }

    pub fn discovery_hint(&self, device_id: String, address: String) {
        let (Ok(peer), Ok(address)) = (parse_pin(&device_id), address.parse::<SocketAddr>()) else {
            return;
        };
        let mut model = self.engine.model();
        if model.active && validate_lan_address(address).is_ok() && self.engine.is_trusted(peer) {
            let previous = model.hints.insert(peer, (address, Instant::now()));
            if previous.is_none_or(|(old, _)| old != address)
                && let Some(connection) = model.peers.get(&peer)
            {
                connection.wake.notify_one();
            }
        }
    }

    pub fn forget_revoked(&self, device_id: String, confirmed: bool) -> Result<(), MobileError> {
        if !confirmed {
            return Err(MobileError::message(
                "Confirm forgetting this revocation; fresh pairing is required.",
            ));
        }
        let peer = parse_pin(&device_id)?;
        let mut model = self.engine.model();
        #[cfg(target_os = "android")]
        {
            if !self
                .engine
                .endpoint
                .revoked_devices()
                .map_err(|error| MobileError::message(error.to_string()))?
                .iter()
                .any(|device| device.noise_key == peer)
            {
                return Err(MobileError::message("Select a revoked device."));
            }
            self.engine
                .outbox
                .as_ref()
                .map_err(|error| MobileError::message(error.clone()))?
                .cancel_peer(peer)
                .map_err(|error| MobileError::message(error.to_string()))?;
        }
        self.engine
            .endpoint
            .forget_revoked(peer)
            .map_err(|e| MobileError::message(e.to_string()))?;
        model.incoming.retain(|entry| entry.1 != peer);
        model.remove_peer(peer);
        model.hints.remove(&peer);
        Ok(())
    }

    pub fn remove_device(&self, device_id: String) -> Result<(), MobileError> {
        let peer = parse_pin(&device_id)?;
        let mut model = self.engine.model();
        self.engine
            .endpoint
            .revoke(peer)
            .map_err(|error| MobileError::message(error.to_string()))?;
        #[cfg(target_os = "android")]
        if let Ok(queue) = &self.engine.outbox {
            let _ = queue.cancel_peer(peer);
        }
        model.incoming.retain(|entry| entry.1 != peer);
        model.remove_peer(peer);
        model.hints.remove(&peer);
        if model.latest.as_ref().is_some_and(|entry| entry.1 == peer) {
            model.latest = None;
        }
        Ok(())
    }

    /// Returns a persistent receipt ID when the selected trusted device is offline.
    pub fn send_manual(
        &self,
        device_id: String,
        kind: Kind,
        bytes: Vec<u8>,
        online_only: bool,
    ) -> Result<Option<String>, MobileError> {
        #[cfg(target_os = "android")]
        {
            let peer = parse_pin(&device_id)?;
            if self
                .engine
                .model()
                .peers
                .get(&peer)
                .is_some_and(|peer| peer.state == Connection::Connected)
            {
                return self.send(device_id, kind, bytes).map(|()| None);
            }
            let bytes = Zeroizing::new(bytes);
            if online_only {
                return Err(MobileError::message(
                    "This content can only be sent to an online device.",
                ));
            }
            let payload = self
                .handle()
                .block_on(Payload::validate(kind.into(), bytes, None))
                .map_err(|error| MobileError::message(error.to_string()))?;
            let model = self.engine.model();
            if !model.active || !self.engine.is_trusted(peer) {
                return Err(MobileError::message(
                    "Select a trusted device while Lyteboard is open.",
                ));
            }
            self.engine
                .outbox
                .as_ref()
                .map_err(|error| MobileError::message(error.clone()))?
                .enqueue(peer, &payload, false)
                .map(|id| Some(hex::encode(id)))
                .map_err(|error| MobileError::message(error.to_string()))
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = online_only;
            self.send(device_id, kind, bytes).map(|()| None)
        }
    }

    pub fn cancel_outgoing(&self, id: String) -> Result<(), MobileError> {
        #[cfg(target_os = "android")]
        {
            let mut transfer = [0; 16];
            hex::decode_to_slice(id, &mut transfer)
                .map_err(|_| MobileError::message("Invalid transfer ID."))?;
            self.engine
                .outbox
                .as_ref()
                .map_err(|error| MobileError::message(error.clone()))?
                .cancel(transfer)
                .map_err(|error| MobileError::message(error.to_string()))
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = id;
            Err(MobileError::message("Offline queue requires Android."))
        }
    }

    pub fn send(&self, device_id: String, kind: Kind, bytes: Vec<u8>) -> Result<(), MobileError> {
        let peer = parse_pin(&device_id)?;
        let bytes = Zeroizing::new(bytes);
        let kind = kind.into();
        bulk::validate_size(kind, bytes.len())
            .map_err(|error| MobileError::message(error.to_string()))?;
        let mut model = self.engine.model();
        let permit = Arc::clone(&self.engine.outgoing)
            .try_acquire_owned()
            .map_err(|_| MobileError::message("Wait for the current transfer."))?;
        let sender = model
            .peers
            .get(&peer)
            .and_then(|peer| peer.sender.as_ref())
            .ok_or_else(|| MobileError::message("The device is offline."))?;
        sender
            .try_send(Job {
                kind,
                bytes,
                permit,
            })
            .map_err(|_| MobileError::message("The connection closed."))?;
        model.sending = Some(peer);
        model.send_status = "Sending…".into();
        Ok(())
    }
}

impl Drop for Mobile {
    fn drop(&mut self) {
        self.engine.model().pause();
        if let Some((_, done)) = self.driver.take() {
            let _ = done.send(());
        }
    }
}

impl Model {
    fn accept_received(&mut self, key: NoiseKey, payload: Payload) {
        let sequence = self.next();
        let payload = Arc::new(payload);
        while self.incoming.len() >= 16
            || self
                .incoming
                .iter()
                .map(|e| e.2.bytes().len())
                .sum::<usize>()
                + payload.bytes().len()
                > 20 * 1024 * 1024
        {
            self.incoming.pop_front();
        }
        self.incoming
            .push_back((sequence, key, Arc::clone(&payload)));
        self.notifications.push_back(sequence);
        while self.notifications.len() > 16 {
            self.notifications.pop_front();
        }
        self.latest = Some((sequence, key, Arc::clone(&payload)));
        self.record(key, false, payload);
    }

    fn next_notification(&mut self) -> Option<Received> {
        while let Some(sequence) = self.notifications.pop_front() {
            if let Some((_, peer, payload)) = self.incoming.iter().find(|entry| entry.0 == sequence)
            {
                return Some(Received {
                    sequence,
                    device_id: hex::encode(peer),
                    kind: payload.media().into(),
                    size: payload.bytes().len() as u32,
                    sha256: hex::encode(payload.digest()),
                });
            }
        }
        None
    }
    fn next(&mut self) -> u64 {
        self.sequence += 1;
        self.sequence
    }

    fn cancel_pairing(&mut self) {
        if let Some(job) = self.pair.take() {
            job.task.abort();
        }
        self.pairing = PairState::Idle;
    }

    fn remove_peer(&mut self, peer: NoiseKey) {
        if let Some(peer) = self.peers.remove(&peer) {
            peer.task.abort();
        }
        self.finish_send(peer, "Connection changed before delivery was confirmed.");
    }

    fn finish_send(&mut self, peer: NoiseKey, message: &str) {
        if self.sending == Some(peer) {
            self.sending = None;
            self.send_status = message.into();
        }
    }

    fn pause(&mut self) {
        self.active = false;
        self.cancel_pairing();
        self.invalidate_connections();
        self.send_status.clear();
    }

    fn invalidate_connections(&mut self) {
        for peer in std::mem::take(&mut self.peers).into_values() {
            peer.task.abort();
        }
        self.hints.clear();
        if let Some(peer) = self.sending {
            self.finish_send(peer, "Network changed before delivery was confirmed.");
        }
    }

    fn record(&mut self, key: NoiseKey, sent: bool, payload: Arc<Payload>) {
        if !self.collect_history {
            return;
        }
        let size = payload.bytes().len();
        while self.history.len() >= 32 || self.history_bytes + size > 20 * 1024 * 1024 {
            if let Some((_, _, _, previous)) = self.history.pop_front() {
                self.history_bytes -= previous.bytes().len();
            }
        }
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.history_bytes += size;
        self.history.push_back((key, sent, timestamp, payload));
    }
}

impl Engine {
    fn model(&self) -> MutexGuard<'_, Model> {
        self.model.lock().expect("mobile state lock")
    }

    fn is_trusted(&self, peer: NoiseKey) -> bool {
        self.endpoint.is_trusted(peer).unwrap_or(false)
    }

    fn schedule(self: &Arc<Self>, runtime: &tokio::runtime::Handle, model: &mut Model) {
        if !model.active {
            return;
        }
        let Ok(devices) = self.endpoint.trusted_devices() else {
            return;
        };
        for device in devices {
            let key = device.noise_key;
            if model.peers.contains_key(&key) {
                continue;
            }
            let id = model.next();
            let engine = Arc::clone(self);
            let wake = Arc::new(Notify::new());
            let signal = Arc::clone(&wake);
            let task = runtime.spawn(async move { engine.reconnect(key, id, signal).await });
            model.peers.insert(
                key,
                Peer {
                    id,
                    task,
                    state: Connection::Offline,
                    sender: None,
                    wake,
                },
            );
        }
    }

    async fn pair(&self, id: u64, invitation: &str, address: SocketAddr) -> Result<(), String> {
        if !self.access.is_on_link(address.ip().to_string()) {
            return Err("Invitation address is outside the local network.".into());
        }
        let mut pending = lan::connect_pairing(&self.endpoint, invitation, &self.label)
            .await
            .map_err(|error| match error {
                lan::Error::Io(_) | lan::Error::Timeout(_) => String::from(
                    "Could not reach Linux. Check its LAN listener address and port, allow that TCP port through the firewall, and check for Wi-Fi client isolation.",
                ),
                _ => error.to_string(),
            })?;
        let (approval, mut approved) = oneshot::channel();
        {
            let mut model = self.model();
            let job = model
                .pair
                .as_mut()
                .filter(|job| job.id == id)
                .ok_or("Pairing canceled.")?;
            job.approval = Some(approval);
            model.pairing = PairState::Compare {
                code: pending.verification_code().as_str().to_owned(),
            };
        }
        let window = pending
            .approval_window()
            .map_err(|error| error.to_string())?;
        let code = timeout(window, async {
            loop {
                tokio::select! {
                    result = &mut approved => break result.map_err(|_| "Pairing canceled.".to_owned()),
                    input = pending.wait_for_input() => {
                        input.map_err(|error| error.to_string())?;
                        pending.receive_before_approval().await.map_err(|error| error.to_string())?;
                    }
                }
            }
        }).await.map_err(|_| "Pairing expired.")??;
        match pending
            .approve(&code)
            .await
            .map_err(|error| error.to_string())?
        {
            PairingStatus::Complete => Ok(()),
            _ => Err("Pairing ended before both devices confirmed.".into()),
        }
    }

    async fn reconnect(&self, key: NoiseKey, id: u64, wake: Arc<Notify>) {
        let mut delay = Duration::from_secs(1);
        let mut use_saved = false;
        loop {
            let saved = self
                .endpoint
                .trusted_devices()
                .ok()
                .and_then(|devices| devices.into_iter().find(|device| device.noise_key == key))
                .and_then(|device| device.last_known_address);
            let hint = self
                .model()
                .hints
                .get(&key)
                .filter(|(_, at)| at.elapsed() < HINT_LIFETIME)
                .map(|(address, _)| *address);
            let address = if use_saved {
                saved.or(hint)
            } else {
                hint.or(saved)
            };
            use_saved = !use_saved;
            if let Some(address) =
                address.filter(|address| self.access.is_on_link(address.ip().to_string()))
            {
                if !self.state(key, id, Connection::Connecting, None) {
                    return;
                }
                let connection = {
                    let Ok(_permit) = self.dialing.acquire().await else {
                        return;
                    };
                    lan::connect_session(&self.endpoint, address, key).await
                };
                if let Ok(session) = connection {
                    let (sender, jobs) = mpsc::channel(1);
                    if !self.state(key, id, Connection::Connected, Some(sender)) {
                        return;
                    }
                    delay = Duration::from_secs(1);
                    transfer::run(self, session, jobs).await;
                }
            }
            if !self.state(key, id, Connection::Offline, None) {
                return;
            }
            tokio::select! {
                _ = sleep(delay) => delay = (delay * 2).min(RETRY_MAX),
                _ = wake.notified() => {
                    use_saved = false;
                    delay = Duration::from_secs(1);
                }
            }
        }
    }

    fn state(
        &self,
        key: NoiseKey,
        id: u64,
        state: Connection,
        sender: Option<mpsc::Sender<Job>>,
    ) -> bool {
        let mut model = self.model();
        let Some(peer) = model.peers.get_mut(&key).filter(|peer| peer.id == id) else {
            return false;
        };
        peer.state = state;
        peer.sender = sender;
        if state == Connection::Offline {
            model.finish_send(key, "Connection closed before delivery was confirmed.");
        }
        true
    }

    fn receive(&self, key: NoiseKey, payload: Payload) -> bool {
        let mut model = self.model();
        if !model.active || !self.is_trusted(key) {
            return false;
        }
        model.accept_received(key, payload);
        true
    }

    fn delivered(&self, key: NoiseKey, payload: Payload, live: bool) {
        let mut model = self.model();
        model.record(key, true, Arc::new(payload));
        // A queued attempt may finish while a foreground job waits for this session.
        if live {
            model.finish_send(key, "Delivered.");
        }
    }
}

fn parse_pin(id: &str) -> Result<NoiseKey, MobileError> {
    let mut key = [0; 32];
    hex::decode_to_slice(id, &mut key).map_err(|_| MobileError::message("Invalid device ID."))?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_events_are_once_only_bounded_and_independent_of_history() {
        let mut model = Model::default();
        for i in 0..20 {
            model.accept_received([1; 32], Payload::text(format!("Content {i}")).unwrap());
        }
        assert!(model.history.is_empty());
        assert_eq!(model.incoming.len(), 16);
        let first = model.next_notification().unwrap();
        let second = model.next_notification().unwrap();
        assert_ne!(first.sequence, second.sequence);
        assert_eq!(
            model
                .incoming
                .iter()
                .find(|e| e.0 == first.sequence)
                .unwrap()
                .2
                .as_text(),
            Some("Content 4")
        );
        for _ in 0..14 {
            assert!(model.next_notification().is_some());
        }
        assert!(model.next_notification().is_none());
        model.incoming.clear();
        assert!(model.next_notification().is_none());
    }

    struct NoLan;
    impl LanAccess for NoLan {
        fn is_on_link(&self, _: String) -> bool {
            false
        }
    }

    #[test]
    fn offline_ack_does_not_complete_a_waiting_foreground_send() {
        let peer = [1; 32];
        let engine = Engine {
            #[cfg(target_os = "android")]
            outbox: Err("unused".into()),
            endpoint: Endpoint::new_lan(lyteboard_core::peer::DeviceIdentity::generate().unwrap()),
            label: "Test".into(),
            access: Box::new(NoLan),
            model: Mutex::new(Model {
                sending: Some(peer),
                send_status: "Sending…".into(),
                collect_history: true,
                ..Model::default()
            }),
            outgoing: Arc::new(Semaphore::new(1)),
            incoming: Arc::new(Semaphore::new(1)),
            dialing: Semaphore::new(1),
        };
        engine.delivered(peer, Payload::text("Queued".into()).unwrap(), false);
        {
            let model = engine.model();
            assert_eq!(model.sending, Some(peer));
            assert_eq!(model.send_status, "Sending…");
            assert_eq!(model.history.len(), 1);
        }
        engine.delivered(peer, Payload::text("Foreground".into()).unwrap(), true);
        let model = engine.model();
        assert_eq!(model.sending, None);
        assert_eq!(model.send_status, "Delivered.");
        assert_eq!(model.history.len(), 2);
    }
}
