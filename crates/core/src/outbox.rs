//! Local outgoing records. Each item is atomically replaced under the durable profile lock.
use crate::{
    bulk::{Payload, validate_size},
    peer::storage::unix::{read_private, write_private},
};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::AeadInPlace};
use lyteboard_protocol::{
    ipc::network::{OutboxRow, OutboxState},
    peer::{MAX_IMAGE_BYTES, NoiseKey, TransferId},
};
use rustix::fs::{AtFlags, Dir, unlinkat};
use std::{
    collections::BTreeMap,
    fs::File,
    sync::{Arc, Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};
use zeroize::Zeroizing;

const LIMIT: usize = 32;
const BYTES: usize = 20 * 1024 * 1024;
const LIFETIME: u64 = 24 * 3600;
const HEADER: usize = 1024;
const FILE_LIMIT: usize = MAX_IMAGE_BYTES + HEADER + 64;
const NONCE: usize = 24;

#[derive(Clone, Copy, Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "Offline queue is unavailable. Check the protected identity and private profile, then restart Lyteboard."
    )]
    Unavailable,
    #[error("Offline queue contains invalid or unreadable encrypted records.")]
    Corrupt,
    #[error("Offline queue is full. Cancel a queued transfer or wait for delivery or expiration.")]
    Full,
    #[error("Sensitive clipboard content cannot be queued.")]
    Sensitive,
    #[error("Only a waiting transfer can be cancelled.")]
    NotWaiting,
}

#[derive(Clone)]
pub struct Outbox(Arc<Mutex<Store>>);
struct Store {
    dir: File,
    _lock: File,
    key: Zeroizing<[u8; 32]>,
    entries: BTreeMap<TransferId, OutboxRow>,
    unhealthy: bool,
}

pub struct Attempt {
    queue: Outbox,
    id: TransferId,
    outcome: OutboxState,
    created: u64,
}

impl Attempt {
    pub fn id(&self) -> TransferId {
        self.id
    }
    pub fn can_send(&self) -> bool {
        now().is_ok_and(|time| time >= self.created && time - self.created < LIFETIME)
    }

    pub fn finish(mut self, outcome: OutboxState) {
        self.outcome = outcome;
    }
}

impl Drop for Attempt {
    fn drop(&mut self) {
        if let Ok(mut store) = self.queue.store()
            && let Some(mut row) = store.entries.get(&self.id).cloned()
            && row.state == OutboxState::Sending
        {
            row.state = self.outcome;
            let _ = store.save(row, &[]);
        }
    }
}

fn now() -> Result<u64, Error> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|_| Error::Unavailable)
}

fn filename(id: TransferId) -> String {
    format!("{:032x}.box", u128::from_be_bytes(id))
}

impl Outbox {
    pub(crate) fn open(dir: File, key: Zeroizing<[u8; 32]>) -> Result<Self, Error> {
        let lock =
            crate::peer::storage::lock_named(&dir, "queue.lock").map_err(|_| Error::Unavailable)?;
        let mut store = Store {
            dir,
            _lock: lock,
            key,
            entries: BTreeMap::new(),
            unhealthy: false,
        };
        for entry in Dir::read_from(&store.dir).map_err(|_| Error::Unavailable)? {
            let entry = entry.map_err(|_| Error::Unavailable)?;
            let name = entry.file_name().to_str().map_err(|_| Error::Corrupt)?;
            if matches!(name, "." | ".." | "queue.lock") {
                continue;
            }
            // Atomic replacement may leave one ciphertext-only temporary file after a crash.
            if name.starts_with('.') && name.ends_with(".tmp") {
                unlinkat(&store.dir, name, AtFlags::empty()).map_err(|_| Error::Unavailable)?;
                continue;
            }
            let id = name
                .strip_suffix(".box")
                .filter(|s| s.len() == 32)
                .and_then(|s| u128::from_str_radix(s, 16).ok())
                .ok_or(Error::Corrupt)?
                .to_be_bytes();
            if store.entries.len() >= LIMIT {
                return Err(Error::Corrupt);
            }
            let (row, _, _) = store.read(id)?;
            if store.entries.insert(id, row).is_some() || store.bytes() > BYTES {
                return Err(Error::Corrupt);
            }
        }
        for mut row in store
            .entries
            .values()
            .filter(|row| row.state == OutboxState::Sending)
            .cloned()
            .collect::<Vec<_>>()
        {
            row.state = OutboxState::Uncertain;
            store.save(row, &[])?;
        }
        store.expire(now()?)?;
        Ok(Self(Arc::new(Mutex::new(store))))
    }

    fn store(&self) -> Result<MutexGuard<'_, Store>, Error> {
        let store = self.0.lock().map_err(|_| Error::Unavailable)?;
        if store.unhealthy {
            return Err(Error::Unavailable);
        }
        Ok(store)
    }

    pub fn enqueue(
        &self,
        peer: NoiseKey,
        payload: &Payload,
        sensitive: bool,
    ) -> Result<TransferId, Error> {
        if sensitive {
            return Err(Error::Sensitive);
        }
        let created = now()?;
        let mut store = self.store()?;
        store.expire(created)?;
        if store.bytes() + payload.bytes().len() > BYTES {
            return Err(Error::Full);
        }
        if store.entries.len() >= LIMIT {
            let oldest = store
                .entries
                .values()
                .filter(|row| !row.state.is_live())
                .min_by_key(|row| row.created)
                .ok_or(Error::Full)?
                .id;
            store.remove(oldest)?;
        }
        let mut id = [0; 16];
        getrandom::fill(&mut id).map_err(|_| Error::Unavailable)?;
        if store.entries.contains_key(&id) {
            return Err(Error::Unavailable);
        }
        store.save(
            OutboxRow {
                id,
                peer,
                media: payload.media(),
                size: payload.bytes().len() as u32,
                created,
                state: OutboxState::Queued,
            },
            payload.bytes(),
        )?;
        Ok(id)
    }

    pub fn rows(&self) -> Result<Vec<OutboxRow>, Error> {
        let mut store = self.store()?;
        store.expire(now()?)?;
        let mut rows: Vec<_> = store.entries.values().cloned().collect();
        rows.sort_by_key(|row| (std::cmp::Reverse(row.created), row.id));
        Ok(rows)
    }

    pub fn cancel(&self, id: TransferId) -> Result<(), Error> {
        let mut store = self.store()?;
        store.expire(now()?)?;
        store.cancel(id)
    }

    pub fn cancel_peer(&self, peer: NoiseKey) -> Result<(), Error> {
        let mut store = self.store()?;
        let ids: Vec<_> = store
            .entries
            .values()
            .filter(|row| row.peer == peer && row.state == OutboxState::Queued)
            .map(|row| row.id)
            .collect();
        for id in ids {
            store.cancel(id)?;
        }
        Ok(())
    }

    /// Call only from an authenticated idle session with current trust and a transfer slot.
    /// Commits the one-shot dispatch before handing any payload bytes to the transport.
    pub fn begin(&self, peer: NoiseKey) -> Result<Option<(Attempt, Payload)>, Error> {
        let mut store = self.store()?;
        store.expire(now()?)?;
        if store
            .entries
            .values()
            .any(|row| row.state == OutboxState::Sending)
        {
            return Ok(None);
        }
        let Some(id) = store
            .entries
            .values()
            .filter(|row| row.state == OutboxState::Queued && row.peer == peer)
            .min_by_key(|row| (row.created, row.id))
            .map(|row| row.id)
        else {
            return Ok(None);
        };
        let (mut row, bytes, offset) = match store.read(id) {
            Ok(record) => record,
            Err(error) => {
                store.unhealthy = true;
                return Err(error);
            }
        };
        if row != store.entries[&id] {
            store.unhealthy = true;
            return Err(Error::Corrupt);
        }
        let payload = Payload::from_outbox(row.media, Zeroizing::new(bytes[offset..].to_vec()))
            .map_err(|_| Error::Corrupt)?;
        if now()?.saturating_sub(row.created) >= LIFETIME {
            row.state = OutboxState::Expired;
            store.save(row, &[])?;
            return Ok(None);
        }
        let created = row.created;
        row.state = OutboxState::Sending;
        store.save(row, &[])?;
        Ok(Some((
            Attempt {
                queue: self.clone(),
                id,
                outcome: OutboxState::Uncertain,
                created,
            },
            payload,
        )))
    }
}

impl Store {
    fn bytes(&self) -> usize {
        self.entries
            .values()
            .filter(|row| row.state == OutboxState::Queued)
            .map(|row| row.size as usize)
            .sum()
    }

    fn read(&self, id: TransferId) -> Result<(OutboxRow, Zeroizing<Vec<u8>>, usize), Error> {
        let name = filename(id);
        let mut bytes = Zeroizing::new(
            read_private(&self.dir, &name, FILE_LIMIT)
                .map_err(|_| Error::Corrupt)?
                .ok_or(Error::Corrupt)?,
        );
        if bytes.len() < NONCE + 16 + 2 {
            return Err(Error::Corrupt);
        }
        let nonce: [u8; NONCE] = bytes[..NONCE].try_into().map_err(|_| Error::Corrupt)?;
        bytes.copy_within(NONCE.., 0);
        let length = bytes.len() - NONCE;
        bytes.truncate(length);
        XChaCha20Poly1305::new((&*self.key).into())
            .decrypt_in_place(XNonce::from_slice(&nonce), name.as_bytes(), &mut *bytes)
            .map_err(|_| Error::Corrupt)?;
        let len = u16::from_be_bytes([bytes[0], bytes[1]]) as usize;
        let offset = 2 + len;
        if len > HEADER || offset > bytes.len() {
            return Err(Error::Corrupt);
        }
        let row: OutboxRow =
            serde_json::from_slice(&bytes[2..offset]).map_err(|_| Error::Corrupt)?;
        validate_size(row.media, row.size as usize).map_err(|_| Error::Corrupt)?;
        let expected = if row.state == OutboxState::Queued {
            row.size as usize
        } else {
            0
        };
        if row.id != id || bytes.len() - offset != expected {
            return Err(Error::Corrupt);
        }
        Ok((row, bytes, offset))
    }

    fn save(&mut self, row: OutboxRow, payload: &[u8]) -> Result<(), Error> {
        let name = filename(row.id);
        let header = serde_json::to_vec(&row).map_err(|_| Error::Unavailable)?;
        if header.len() > HEADER {
            return Err(Error::Unavailable);
        }
        let mut nonce = [0; NONCE];
        getrandom::fill(&mut nonce).map_err(|_| Error::Unavailable)?;
        let mut bytes = Zeroizing::new(Vec::with_capacity(
            NONCE + 2 + header.len() + payload.len() + 16,
        ));
        bytes.extend_from_slice(&(header.len() as u16).to_be_bytes());
        bytes.extend_from_slice(&header);
        bytes.extend_from_slice(payload);
        XChaCha20Poly1305::new((&*self.key).into())
            .encrypt_in_place(XNonce::from_slice(&nonce), name.as_bytes(), &mut *bytes)
            .map_err(|_| Error::Unavailable)?;
        bytes.splice(..0, nonce);
        if write_private(&self.dir, &name, &bytes, FILE_LIMIT).is_err() {
            self.unhealthy = true;
            return Err(Error::Unavailable);
        }
        self.entries.insert(row.id, row);
        Ok(())
    }

    fn remove(&mut self, id: TransferId) -> Result<(), Error> {
        if unlinkat(&self.dir, filename(id).as_str(), AtFlags::empty()).is_err()
            || self.dir.sync_all().is_err()
        {
            self.unhealthy = true;
            return Err(Error::Unavailable);
        }
        self.entries.remove(&id);
        Ok(())
    }

    fn expire(&mut self, time: u64) -> Result<(), Error> {
        for mut row in self
            .entries
            .values()
            .filter(|row| {
                row.state == OutboxState::Queued
                    && (time < row.created || time - row.created >= LIFETIME)
            })
            .cloned()
            .collect::<Vec<_>>()
        {
            row.state = OutboxState::Expired;
            self.save(row, &[])?;
        }
        Ok(())
    }

    fn cancel(&mut self, id: TransferId) -> Result<(), Error> {
        let mut row = self
            .entries
            .get(&id)
            .filter(|row| row.state == OutboxState::Queued)
            .cloned()
            .ok_or(Error::NotWaiting)?;
        row.state = OutboxState::Cancelled;
        self.save(row, &[])
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    pub(super) fn open(path: &std::path::Path, seed: u8) -> Result<Outbox, Error> {
        Outbox::open(File::open(path).unwrap(), Zeroizing::new([seed; 32]))
    }

    #[test]
    fn encrypted_restart_and_one_shot_receipts() {
        let root = tempfile::tempdir().unwrap();
        let payload = Payload::text("Synthetic private queue value".into()).unwrap();
        let first = [1; 32];
        let second = [2; 32];
        let queue = open(root.path(), 7).unwrap();
        assert!(matches!(
            queue.enqueue(first, &payload, true),
            Err(Error::Sensitive)
        ));
        assert!(queue.rows().unwrap().is_empty());
        let id = queue.enqueue(first, &payload, false).unwrap();
        let other = queue.enqueue(second, &payload, false).unwrap();
        let ciphertext = std::fs::read(root.path().join(filename(id))).unwrap();
        assert!(
            !ciphertext
                .windows(payload.bytes().len())
                .any(|chunk| chunk == payload.bytes())
        );
        assert!(matches!(open(root.path(), 7), Err(Error::Unavailable)));
        drop(queue);
        assert!(matches!(open(root.path(), 8), Err(Error::Corrupt)));
        let queue = open(root.path(), 7).unwrap();
        let (attempt, restored) = queue.begin(first).unwrap().unwrap();
        assert_eq!(attempt.id(), id);
        assert_eq!(restored.bytes(), payload.bytes());
        assert!(queue.begin(second).unwrap().is_none());
        assert!(matches!(queue.cancel(id), Err(Error::NotWaiting)));
        drop(attempt); // Interrupted connection or lost ACK: no safe replay.
        assert!(queue.begin(first).unwrap().is_none());
        let (attempt, _) = queue.begin(second).unwrap().unwrap();
        assert_eq!(attempt.id(), other);
        attempt.finish(OutboxState::Delivered);
        drop(queue);
        let queue = open(root.path(), 7).unwrap();
        let rows = queue.rows().unwrap();
        assert!(
            rows.iter()
                .any(|row| row.id == id && row.state == OutboxState::Uncertain)
        );
        assert!(
            rows.iter()
                .any(|row| row.id == other && row.state == OutboxState::Delivered)
        );
    }

    #[test]
    fn expiration_cancellation_crash_and_tamper() {
        let root = tempfile::tempdir().unwrap();
        let queue = open(root.path(), 7).unwrap();
        let payload = Payload::text("Synthetic".into()).unwrap();
        let peer = [1; 32];
        let expired = queue.enqueue(peer, &payload, false).unwrap();
        {
            let mut store = queue.store().unwrap();
            let mut row = store.entries[&expired].clone();
            row.created = now().unwrap() - LIFETIME;
            store.save(row, payload.bytes()).unwrap();
        }
        let cancelled = queue.enqueue(peer, &payload, false).unwrap();
        queue.cancel_peer(peer).unwrap();
        let crashed = queue.enqueue(peer, &payload, false).unwrap();
        {
            let mut store = queue.store().unwrap();
            let mut row = store.entries[&crashed].clone();
            row.state = OutboxState::Sending; // Simulate the last durable write before a process crash.
            store.save(row, &[]).unwrap();
        }
        drop(queue);
        let queue = open(root.path(), 7).unwrap();
        assert!(queue.begin(peer).unwrap().is_none());
        let store = queue.store().unwrap();
        assert_eq!(store.entries[&expired].state, OutboxState::Expired);
        assert_eq!(store.entries[&cancelled].state, OutboxState::Cancelled);
        assert_eq!(store.entries[&crashed].state, OutboxState::Uncertain);
        drop(store);
        drop(queue);
        let path = root.path().join(filename(crashed));
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[NONCE] ^= 1;
        std::fs::write(path, bytes).unwrap();
        assert!(matches!(open(root.path(), 7), Err(Error::Corrupt)));
    }

    #[test]
    fn clock_rollback_expires_waiting_records_and_failed_dispatch_never_yields_payload() {
        let root = tempfile::tempdir().unwrap();
        let queue = open(root.path(), 7).unwrap();
        let peer = [1; 32];
        let payload = Payload::text("Synthetic".into()).unwrap();
        let future = queue.enqueue(peer, &payload, false).unwrap();
        {
            let mut store = queue.store().unwrap();
            let mut row = store.entries[&future].clone();
            row.created = now().unwrap() + LIFETIME;
            store.save(row, payload.bytes()).unwrap();
        }
        assert!(queue.begin(peer).unwrap().is_none());
        assert_eq!(queue.rows().unwrap()[0].state, OutboxState::Expired);

        let id = queue.enqueue(peer, &payload, false).unwrap();
        let record = root.path().join(filename(id));
        let saved = root.path().join("saved");
        std::fs::rename(&record, &saved).unwrap();
        std::fs::create_dir(&record).unwrap();
        // A read failure must poison dispatch even if the path is subsequently repaired.
        assert!(queue.begin(peer).is_err());
        std::fs::remove_dir(&record).unwrap();
        std::fs::rename(&saved, &record).unwrap();
        assert!(queue.begin(peer).is_err());
    }

    #[test]
    fn item_and_byte_limits_are_enforced() {
        let root = tempfile::tempdir().unwrap();
        let queue = open(root.path(), 7).unwrap();
        let peer = [1; 32];
        let small = Payload::text("x".into()).unwrap();
        for _ in 0..LIMIT {
            queue.enqueue(peer, &small, false).unwrap();
        }
        assert!(matches!(
            queue.enqueue(peer, &small, false),
            Err(Error::Full)
        ));
        queue.cancel_peer(peer).unwrap();
        let large = Payload::text("x".repeat(1024 * 1024)).unwrap();
        for _ in 0..20 {
            queue.enqueue(peer, &large, false).unwrap();
        }
        assert!(matches!(
            queue.enqueue(peer, &small, false),
            Err(Error::Full)
        ));
    }
}

#[cfg(all(test, target_os = "linux"))]
mod interrupted_tests {
    use super::*;
    use crate::{
        bulk::{Receiver, Sender},
        peer::{
            DeviceIdentity, Endpoint, SessionEvent,
            lan::{self, Incoming, Listener},
        },
    };
    use lyteboard_protocol::peer::BulkRecord;

    #[tokio::test]
    async fn interrupted_bulk_and_lost_ack_are_not_replayed() {
        let temp = tempfile::tempdir().unwrap();
        let outbox = super::tests::open(temp.path(), 7).unwrap();
        let mut listener = Listener::bind(None).await.unwrap();
        let a = Endpoint::new_lan(DeviceIdentity::generate().unwrap());
        let b = Endpoint::new_lan(DeviceIdentity::generate().unwrap());
        let invitation = listener.invite(&a).unwrap();
        let (outbound, inbound) = tokio::join!(
            lan::connect_pairing(&b, invitation.as_str(), "B"),
            listener.accept(&a, "A")
        );
        let outbound = outbound.unwrap();
        let Incoming::Pairing(inbound) = inbound.unwrap() else {
            panic!("expected pairing")
        };
        let code = Zeroizing::new(outbound.verification_code().as_str().to_owned());
        let (first, second) = tokio::join!(outbound.approve(&code), inbound.approve(&code));
        first.unwrap();
        second.unwrap();
        for accept_before_close in [false, true] {
            let content = Payload::text("Synthetic queued content".into()).unwrap();
            let peer = a.noise_key();
            let receipt = outbox.enqueue(peer, &content, false).unwrap();
            let (attempt, payload) = outbox.begin(peer).unwrap().unwrap();
            let address = listener.local_addr().unwrap();
            let (sending, receiving) = tokio::join!(
                lan::connect_session(&b, address, peer),
                listener.accept(&a, "A")
            );
            let mut sending = sending.unwrap();
            let Incoming::Session(mut receiving) = receiving.unwrap() else {
                panic!("expected session")
            };
            sending
                .send_bulk(BulkRecord::Begin(payload.manifest(receipt)))
                .await
                .unwrap();
            let SessionEvent::Bulk(BulkRecord::Begin(manifest)) =
                receiving.receive().await.unwrap()
            else {
                panic!("expected begin")
            };
            assert_eq!(manifest.id, receipt);
            if accept_before_close {
                let mut receiver = Receiver::new(manifest).unwrap();
                let mut sender = Sender::default();
                let chunk = sender.credit(receipt, &payload, receipt, 0).unwrap();
                let BulkRecord::Chunk { id, index, bytes } = chunk else {
                    panic!("expected chunk")
                };
                sending
                    .send_bulk(BulkRecord::Chunk { id, index, bytes })
                    .await
                    .unwrap();
                let SessionEvent::Bulk(BulkRecord::Chunk { id, index, bytes }) =
                    receiving.receive().await.unwrap()
                else {
                    panic!("expected chunk")
                };
                let next = receiver.chunk(id, index, &bytes).unwrap();
                sending
                    .send_bulk(sender.credit(receipt, &payload, receipt, next).unwrap())
                    .await
                    .unwrap();
                let SessionEvent::Bulk(BulkRecord::End { id }) = receiving.receive().await.unwrap()
                else {
                    panic!("expected end")
                };
                assert_eq!(receiver.finish(id).await.unwrap().bytes(), content.bytes());
            }
            // Peer drops before authenticated confirmation, including after consuming the full payload.
            drop(receiving);
            assert!(sending.receive().await.is_err());
            drop(attempt);
            assert!(outbox.begin(peer).unwrap().is_none());
            assert!(
                outbox
                    .rows()
                    .unwrap()
                    .iter()
                    .any(|row| row.id == receipt && row.state == OutboxState::Uncertain)
            );
        }
    }
}
