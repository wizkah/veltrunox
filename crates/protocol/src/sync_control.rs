//! What the interface of a server needs to run a library sync with its peer (ADR-019): set the
//! peer up, look at the preview and decide conflicts, run the sync and follow it.

use serde::{Deserialize, Serialize};

/// The peer of this server: `GET` shows it, `PUT` (`PeerSetupDto`) sets it up after checking that
/// it can be reached with the token, `DELETE` forgets it.
pub const SYNC_PEER_PATH: &str = "/api/v1/sync/peer";
/// `POST` reads both libraries and keeps what a sync would do (answer: `PreviewDto`); `GET` shows
/// the kept preview.
pub const SYNC_PREVIEW_PATH: &str = "/api/v1/sync/preview";
/// `PUT` decides conflicts of the kept preview (`ChoicesDto`; answer: `PreviewDto`).
pub const SYNC_CHOICES_PATH: &str = "/api/v1/sync/preview/choices";
/// `POST` runs the kept preview.
pub const SYNC_RUN_PATH: &str = "/api/v1/sync/run";
/// `GET`: how the sync is going, or how it ended (`SyncStatusDto`).
pub const SYNC_STATUS_PATH: &str = "/api/v1/sync/status";
/// `POST` stops the running sync after the recording it is at.
pub const SYNC_CANCEL_PATH: &str = "/api/v1/sync/cancel";
/// `GET`: the servers that have synced with this one (`CounterpartListDto`).
pub const SYNC_COUNTERPARTS_PATH: &str = "/api/v1/sync/counterparts";
/// `DELETE` forgets a counterpart.
pub const SYNC_COUNTERPART_PATH: &str = "/api/v1/sync/counterparts/{id}";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerDto {
    pub name: String,
    pub url: String,
    /// Whether a certificate authority was given for it.
    pub has_certificate: bool,
}

/// The peer, if one is set up. Its token is never shown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerStatusDto {
    pub peer: Option<PeerDto>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerSetupDto {
    pub name: String,
    pub url: String,
    pub token: String,
    /// The certificate authority of the peer as PEM text.
    #[serde(default)]
    pub ca_pem: Option<String>,
}

impl std::fmt::Debug for PeerSetupDto {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PeerSetupDto")
            .field("name", &self.name)
            .field("url", &self.url)
            .field("token", &"…")
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SideDto {
    /// The server whose interface it is.
    Local,
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKindDto {
    Title,
    Settings,
    Label,
    Region,
}

/// Both servers changed the same thing differently. The values are described in words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncConflictDto {
    pub kind: ConflictKindDto,
    /// The `uid` of the label or region.
    #[serde(default)]
    pub uid: Option<String>,
    pub local: String,
    pub remote: String,
    pub local_changed_ms: Option<u64>,
    pub remote_changed_ms: Option<u64>,
    /// The side with the clearly later change; none if the times cannot tell.
    pub preselected: Option<SideDto>,
    /// The side whose value wins; none while it is undecided.
    pub chosen: Option<SideDto>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewKindDto {
    /// The recording is new to the peer.
    ToPeer,
    /// The recording is new to this server.
    FromPeer,
    /// The peer deleted it; this server does too.
    RemovedHere,
    /// This server deleted it; the peer does too.
    RemovedOnPeer,
    /// Both have it and differ.
    Changes,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewItemDto {
    pub hash: String,
    pub title: String,
    pub kind: PreviewKindDto,
    /// How many changes go to the peer, and how many come from it (for `Changes`).
    pub to_peer: u32,
    pub from_peer: u32,
    pub conflicts: Vec<SyncConflictDto>,
    /// Stem sets of one model that differ on the two servers and are left alone.
    pub stem_sets_differ: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewDto {
    pub peer_name: String,
    pub first_sync: bool,
    /// The clock of the peer minus this server's, in milliseconds.
    pub clock_offset_ms: i64,
    /// The clocks differ by more than a minute.
    pub clock_large: bool,
    /// Recordings that need nothing.
    pub unchanged: u32,
    pub removals_here: u32,
    pub removals_on_peer: u32,
    pub undecided: u32,
    pub items: Vec<PreviewItemDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceDto {
    pub hash: String,
    pub kind: ConflictKindDto,
    #[serde(default)]
    pub uid: Option<String>,
    pub side: SideDto,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoicesDto {
    pub choices: Vec<ChoiceDto>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutcomeDto {
    Done,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemReportDto {
    pub hash: String,
    pub title: String,
    pub outcome: OutcomeDto,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportDto {
    pub items: Vec<ItemReportDto>,
    pub cancelled: bool,
    pub completed: bool,
    #[serde(default)]
    pub closing_error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgressDto {
    pub total: u32,
    pub done: u32,
    pub current: Option<String>,
}

/// How the last run ended: with a report, or without one (`error`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastRunDto {
    pub report: Option<ReportDto>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncStatusDto {
    pub running: bool,
    pub progress: ProgressDto,
    pub has_preview: bool,
    pub last: Option<LastRunDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CounterpartDto {
    pub instance_id: String,
    pub name: String,
    /// Zero until a sync with it was completed.
    pub synced_until_ms: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CounterpartListDto {
    pub counterparts: Vec<CounterpartDto>,
}
