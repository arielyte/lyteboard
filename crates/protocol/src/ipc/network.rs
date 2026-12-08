//! Bounded same-user LAN controls. Debug deliberately omits payloads.

use std::{fmt, net::SocketAddr};

use serde::{Deserialize, Serialize};

use crate::peer::{Media, NoiseKey, TransferId};

pub const MAX_TEST_TEXT_BYTES: usize = 512;
pub const DEVICES_PER_PAGE: usize = 4;
pub const MAX_RECIPIENTS: usize = 32;
pub const HISTORY_PER_PAGE: usize = 16;
pub const MAX_HISTORY_QUERY_BYTES: usize = 256;
pub const MAX_HISTORY_PREVIEW_BYTES: usize = 128 * 1024;

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Status,
    ListenAutomatic,
    Outbox {
        offset: usize,
    },
    CancelOutgoing {
        id: TransferId,
    },
    Listen {
        address: SocketAddr,
    },
    Discover {
        offset: usize,
    },
    SetDiscovery {
        enabled: bool,
    },
    SetAddress {
        peer: NoiseKey,
        address: SocketAddr,
    },
    Invite,
    Accept {
        qr: String,
    },
    PairStatus,
    Confirm {
        code: String,
    },
    CancelPair,
    Devices {
        offset: usize,
    },
    Rename {
        peer: NoiseKey,
        name: String,
    },
    Remove {
        peer: NoiseKey,
    },
    Send {
        peer: NoiseKey,
        text: String,
    },
    Delivery {
        id: u64,
    },
    BulkUpload {
        peers: Vec<String>,
        media: Media,
        size: u32,
        #[serde(default)]
        offline_allowed: bool,
    },
    BulkDownload {
        offset: usize,
    },
    Revoked {
        offset: usize,
    },
    ForgetRevoked {
        peer: NoiseKey,
        confirmed: bool,
    },
    LatestReceived,
    BulkDownloadReceived {
        id: TransferId,
    },
    Received {
        offset: usize,
    },
    ClipboardAutoStatus,
    SetClipboardAuto {
        enabled: bool,
    },
    ClipboardSync(ClipboardSyncCommand),
    ClipboardPreferences,
    SetNotificationPreviews {
        enabled: bool,
    },
    SetClipboardPaused {
        paused: bool,
    },
    History(HistoryCommand),
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Reply {
    Ok,
    Error(String),
    Status {
        listener: SocketAddr,
        sessions: usize,
        discovery: DiscoveryState,
        #[serde(default)]
        automatic: bool,
        #[serde(default, serialize_with = "serialize_diagnostic")]
        problem: Option<String>,
    },
    Discovered {
        entries: Vec<Discovered>,
        more: bool,
    },
    Invite(String),
    Pair(PairStatus),
    Devices {
        entries: Vec<Device>,
        more: bool,
    },
    Queued(u64),
    BulkReady,
    BulkQueued(Vec<QueueOutcome>),
    Outbox {
        entries: Vec<OutboxRow>,
        more: bool,
    },
    BulkItem {
        media: Media,
        size: u32,
    },
    NoBulkItem,
    Delivery(Delivery),
    Received(Option<Message>),
    LatestReceived(Option<ReceivedItem>),
    ClipboardAuto {
        enabled: bool,
        #[serde(serialize_with = "serialize_diagnostic")]
        last_error: Option<String>,
    },
    ClipboardSync {
        enabled: bool,
        peers: Vec<String>,
        #[serde(serialize_with = "serialize_diagnostic")]
        last_error: Option<String>,
    },
    HistoryStatus(Option<HistoryLimits>),
    HistoryConfiguration(HistoryConfiguration),
    ClipboardPreferences(ClipboardPreferences),
    HistoryPage {
        entries: Vec<HistoryEntry>,
        more: bool,
    },
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub struct ReceivedItem {
    pub id: TransferId,
    pub peer: NoiseKey,
    pub media: Media,
    pub size: u32,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ClipboardSyncCommand {
    Status,
    Set { enabled: bool },
    Recipient { peer: NoiseKey, enabled: bool },
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum HistoryCommand {
    Status,
    Configuration,
    Configure {
        enabled: bool,
        limits: HistoryLimits,
    },
    List {
        before: Option<i64>,
    },
    Search {
        before: Option<i64>,
        query: String,
    },
    Preview {
        id: i64,
    },
    Restore {
        id: i64,
    },
    Resend {
        id: i64,
        peers: Vec<String>,
    },
    Delete {
        id: i64,
    },
    Clear,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct HistoryLimits {
    pub entries: u32,
    pub mib: u32,
    pub days: u32,
}

impl Default for HistoryLimits {
    fn default() -> Self {
        Self {
            entries: 100,
            mib: 100,
            days: 7,
        }
    }
}

impl HistoryLimits {
    pub fn is_valid(self) -> bool {
        (1..=10_000).contains(&self.entries)
            && (1..=1024).contains(&self.mib)
            && (1..=3650).contains(&self.days)
    }
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub struct HistoryConfiguration {
    pub enabled: bool,
    pub limits: HistoryLimits,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub struct ClipboardPreferences {
    #[serde(default)]
    pub notification_previews: bool,
    pub paused: bool,
    pub send: bool,
    pub apply: bool,
    pub peers: Vec<String>,
    pub send_active: bool,
    pub apply_active: bool,
    #[serde(serialize_with = "serialize_diagnostic")]
    pub send_error: Option<String>,
    #[serde(serialize_with = "serialize_diagnostic")]
    pub apply_error: Option<String>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct HistoryEntry {
    pub id: i64,
    pub timestamp: i64,
    pub media: Media,
    pub direction: HistoryDirection,
    pub peer: String,
    pub size: u32,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HistoryDirection {
    Sent,
    Received,
}

impl fmt::Debug for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NetworkCommand([redacted])")
    }
}

impl fmt::Debug for Reply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NetworkReply([redacted])")
    }
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum QueueOutcome {
    Queued(u64),
    Offline(TransferId),
    Error(#[serde(serialize_with = "serialize_queue_error")] String),
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PairStatus {
    Idle,
    Connecting,
    Compare { code: String },
    Approving,
    Paired,
    Failed(String),
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Delivery {
    Pending,
    Delivered,
    Failed(String),
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Device {
    pub key: NoiseKey,
    pub name: String,
    pub address: Option<SocketAddr>,
    pub state: ConnectionState,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DiscoveryState {
    Off,
    Loopback,
    Running,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    Offline,
    Connecting,
    Online,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Discovered {
    pub key: NoiseKey,
    pub address: SocketAddr,
    pub paired: bool,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub peer: NoiseKey,
    pub text: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::{MAX_FRAME_BYTES, Request, Response, decode, encode};

    #[test]
    fn network_payloads_fit_existing_frames_and_debug_is_redacted() {
        let text = "\u{1}".repeat(MAX_TEST_TEXT_BYTES);
        let request = Request::Network(Command::Send {
            peer: [255; 32],
            text: text.clone(),
        });
        let bytes = encode(&request).unwrap();
        assert!(bytes.len() <= MAX_FRAME_BYTES);
        assert_eq!(decode::<Request>(&bytes).unwrap(), request);
        let received = Response::Network(Reply::Received(Some(Message {
            peer: [255; 32],
            text,
        })));
        assert!(encode(&received).unwrap().len() <= MAX_FRAME_BYTES);
        let page = Response::Network(Reply::Devices {
            entries: (0..DEVICES_PER_PAGE)
                .map(|_| Device {
                    key: [255; 32],
                    name: "\\".repeat(64),
                    address: Some("[2001:db8::1]:65535".parse().unwrap()),
                    state: ConnectionState::Connecting,
                })
                .collect(),
            more: true,
        });
        assert!(encode(&page).unwrap().len() <= MAX_FRAME_BYTES);
        let discovered = Response::Network(Reply::Discovered {
            entries: (0..DEVICES_PER_PAGE)
                .map(|_| Discovered {
                    key: [255; 32],
                    address: "[2001:db8::1]:65535".parse().unwrap(),
                    paired: true,
                })
                .collect(),
            more: true,
        });
        assert!(encode(&discovered).unwrap().len() <= MAX_FRAME_BYTES);
        let auto = Request::Network(Command::SetClipboardAuto { enabled: true });
        let auto_frame = encode(&auto).unwrap();
        assert!(auto_frame.len() < MAX_FRAME_BYTES);
        assert_eq!(decode::<Request>(&auto_frame).unwrap(), auto);
        let sync = Response::Network(Reply::ClipboardSync {
            enabled: true,
            peers: vec!["ff".repeat(32); MAX_RECIPIENTS],
            last_error: Some("Clipboard monitoring is unavailable.".into()),
        });
        let sync_frame = encode(&sync).unwrap();
        assert!(sync_frame.len() <= MAX_FRAME_BYTES);
        assert_eq!(decode::<Response>(&sync_frame).unwrap(), sync);
        let upload = Request::Network(Command::BulkUpload {
            peers: vec!["ff".repeat(32); MAX_RECIPIENTS],
            media: Media::Webp,
            size: crate::peer::MAX_IMAGE_BYTES as u32,
            offline_allowed: true,
        });
        assert!(encode(&upload).unwrap().len() <= MAX_FRAME_BYTES);
        let report = Response::Network(Reply::BulkQueued(
            (0..MAX_RECIPIENTS)
                .map(|_| QueueOutcome::Error(char::from(92).to_string().repeat(48)))
                .collect(),
        ));
        assert!(encode(&report).unwrap().len() <= MAX_FRAME_BYTES);
        let qr = Request::Network(Command::Accept {
            qr: "private-qr".into(),
        });
        let code = Response::Network(Reply::Pair(PairStatus::Compare {
            code: "private-code".into(),
        }));
        assert_eq!(
            format!("{qr:?} {code:?}"),
            "Network(NetworkCommand([redacted])) Network(NetworkReply([redacted]))"
        );
    }

    #[test]
    fn history_search_and_preferences_fit_control_frames_and_debug_is_redacted() {
        let search = Request::Network(Command::History(HistoryCommand::Search {
            query: "\\".repeat(MAX_HISTORY_QUERY_BYTES),
            before: Some(i64::MAX),
        }));
        let encoded = encode(&search).unwrap();
        assert!(encoded.len() <= MAX_FRAME_BYTES);
        assert_eq!(decode::<Request>(&encoded).unwrap(), search);
        assert!(!format!("{search:?}").contains("\\\\"));
        let preferences = Response::Network(Reply::ClipboardPreferences(ClipboardPreferences {
            notification_previews: false,
            paused: true,
            send: true,
            apply: true,
            peers: vec!["ff".repeat(32); MAX_RECIPIENTS],
            send_active: false,
            apply_active: false,
            send_error: Some("a".repeat(512)),
            apply_error: Some("b".repeat(512)),
        }));
        assert!(encode(&preferences).unwrap().len() <= MAX_FRAME_BYTES);
    }

    #[test]
    fn history_metadata_and_max_recipient_request_fit_control_frames() {
        let page = Response::Network(Reply::HistoryPage {
            entries: (0..HISTORY_PER_PAGE)
                .map(|_| HistoryEntry {
                    id: i64::MAX,
                    timestamp: i64::MAX,
                    media: Media::Text,
                    direction: HistoryDirection::Received,
                    peer: "ff".repeat(32),
                    size: u32::MAX,
                })
                .collect(),
            more: true,
        });
        let resend = Request::Network(Command::History(HistoryCommand::Resend {
            peers: vec!["ff".repeat(32); MAX_RECIPIENTS],
            id: i64::MAX,
        }));
        let encoded = encode(&page).unwrap();
        assert!(encoded.len() <= MAX_FRAME_BYTES);
        assert_eq!(decode::<Response>(&encoded).unwrap(), page);
        let encoded = encode(&resend).unwrap();
        assert!(encoded.len() <= MAX_FRAME_BYTES);
        assert_eq!(decode::<Request>(&encoded).unwrap(), resend);
    }
}

/// Includes JSON quotes and any escaping; two such fields fit with 32 hex peer IDs.
pub const MAX_DIAGNOSTIC_JSON_BYTES: usize = 512;
fn diagnostic_prefix(value: &str, limit: usize) -> std::borrow::Cow<'_, str> {
    let mut used = 2; // JSON quotes
    let mut prefix = 0;
    for (at, ch) in value.char_indices() {
        let cost = match ch {
            '\"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
            '\u{0}'..='\u{1f}' => 6,
            _ => ch.len_utf8(),
        };
        used += cost;
        if used <= limit - 3 {
            prefix = at + ch.len_utf8();
        }
        if used > limit {
            return std::borrow::Cow::Owned(format!("{}...", &value[..prefix]));
        }
    }
    std::borrow::Cow::Borrowed(value)
}
fn serialize_diagnostic<S: serde::Serializer>(
    value: &Option<String>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(value) => {
            serializer.serialize_some(&diagnostic_prefix(value, MAX_DIAGNOSTIC_JSON_BYTES))
        }
        None => serializer.serialize_none(),
    }
}

// Reserve enough space for 32 outcomes even if every diagnostic needs escaping.
fn serialize_queue_error<S: serde::Serializer>(
    value: &str,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&diagnostic_prefix(value, 96))
}

#[cfg(test)]
mod diagnostic_bounds_tests {
    use super::*;
    use crate::ipc::{self, Response};

    #[test]
    fn maximum_offline_outcomes_and_receipt_pages_fit_control_frames() {
        let outcomes: [fn() -> QueueOutcome; 3] = [
            || QueueOutcome::Error("\u{0}\\😀".repeat(100)),
            || QueueOutcome::Offline([255; 16]),
            || QueueOutcome::Queued(u64::MAX),
        ];
        for outcome in outcomes {
            let response = Response::Network(Reply::BulkQueued(
                (0..MAX_RECIPIENTS).map(|_| outcome()).collect(),
            ));
            let encoded = ipc::encode(&response).unwrap();
            assert!(encoded.len() <= ipc::MAX_FRAME_BYTES);
            let Response::Network(Reply::BulkQueued(decoded)) =
                ipc::decode::<Response>(&encoded).unwrap()
            else {
                panic!("wrong response");
            };
            assert_eq!(decoded.len(), MAX_RECIPIENTS);
        }
        let page = Response::Network(Reply::Outbox {
            entries: (0..DEVICES_PER_PAGE)
                .map(|_| OutboxRow {
                    id: [255; 16],
                    peer: [255; 32],
                    media: Media::Webp,
                    size: u32::MAX,
                    created: u64::MAX,
                    state: OutboxState::Uncertain,
                })
                .collect(),
            more: true,
        });
        let encoded = ipc::encode(&page).unwrap();
        assert!(encoded.len() <= ipc::MAX_FRAME_BYTES);
        assert_eq!(ipc::decode::<Response>(&encoded).unwrap(), page);
    }

    #[test]
    fn maximum_preferences_fit_with_escaped_and_unicode_diagnostics() {
        for text in ["a", "\\", "\"", "\u{0}", "\n", "שלום", "😀"] {
            let response = Response::Network(Reply::ClipboardPreferences(ClipboardPreferences {
                notification_previews: false,
                paused: false,
                send: true,
                apply: false,
                peers: vec!["ff".repeat(32); MAX_RECIPIENTS],
                send_active: false,
                apply_active: false,
                send_error: Some(text.repeat(4096)),
                apply_error: Some(text.repeat(4096)),
            }));
            let encoded = ipc::encode(&response).unwrap();
            assert!(encoded.len() <= ipc::MAX_FRAME_BYTES);
            let Response::Network(Reply::ClipboardPreferences(decoded)) =
                ipc::decode::<Response>(&encoded).unwrap()
            else {
                panic!("wrong response");
            };
            assert_eq!(decoded.peers.len(), MAX_RECIPIENTS);
            for error in [decoded.send_error.unwrap(), decoded.apply_error.unwrap()] {
                assert!(error.ends_with("..."));
                assert!(serde_json::to_vec(&error).unwrap().len() <= MAX_DIAGNOSTIC_JSON_BYTES);
            }
        }
    }
    #[test]
    fn maximum_preference_fields_have_room_for_both_full_diagnostics() {
        let response = Response::Network(Reply::ClipboardPreferences(ClipboardPreferences {
            notification_previews: false,
            paused: false,
            send: false,
            apply: false,
            peers: vec!["ff".repeat(32); MAX_RECIPIENTS],
            send_active: false,
            apply_active: false,
            send_error: Some("a".repeat(MAX_DIAGNOSTIC_JSON_BYTES - 2)),
            apply_error: Some("b".repeat(MAX_DIAGNOSTIC_JSON_BYTES - 2)),
        }));
        let bytes = ipc::encode(&response).unwrap();
        assert_eq!(bytes.len(), 3394); // envelope and worst-width booleans included
        assert!(bytes.len() <= ipc::MAX_FRAME_BYTES);
    }
    #[test]
    fn exact_serialized_boundary_is_preserved_and_overflow_is_marked() {
        for (ch, count) in [("a", 510), ("\\", 255), ("\u{0}", 85), ("😀", 127)] {
            let exact = ch.repeat(count);
            assert!(serde_json::to_vec(&exact).unwrap().len() <= MAX_DIAGNOSTIC_JSON_BYTES);
            assert_eq!(diagnostic_prefix(&exact, MAX_DIAGNOSTIC_JSON_BYTES), exact);
            let oversized = format!("{exact}{}", ch.repeat(8));
            let bounded = diagnostic_prefix(&oversized, MAX_DIAGNOSTIC_JSON_BYTES);
            assert!(bounded.ends_with("..."));
            assert!(serde_json::to_vec(&bounded).unwrap().len() <= MAX_DIAGNOSTIC_JSON_BYTES);
        }
        assert_eq!(diagnostic_prefix("", MAX_DIAGNOSTIC_JSON_BYTES), "");
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutboxState {
    Queued,
    Sending,
    Delivered,
    Failed,
    Uncertain,
    Expired,
    Cancelled,
}
impl OutboxState {
    pub fn is_live(self) -> bool {
        matches!(self, Self::Queued | Self::Sending)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Sending => "Sending",
            Self::Delivered => "Delivered",
            Self::Failed => "Failed",
            Self::Uncertain => "Uncertain",
            Self::Expired => "Expired",
            Self::Cancelled => "Cancelled",
        }
    }
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutboxRow {
    pub id: TransferId,
    pub peer: NoiseKey,
    pub media: Media,
    pub size: u32,
    pub created: u64,
    pub state: OutboxState,
}
