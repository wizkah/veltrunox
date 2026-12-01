//! The library sync with another server (ADR-019): the port to what the server that runs it
//! offers, and the words the interface needs for it.

use crate::LinkError;
use std::future::Future;

/// The other server, as the admin set it up. Its token is never shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerInfo {
    pub name: String,
    pub url: String,
    pub has_certificate: bool,
}

/// What it takes to set the other server up.
#[derive(Clone, PartialEq, Eq)]
pub struct PeerSetup {
    pub name: String,
    pub url: String,
    pub token: String,
    /// The certificate authority of the other server as PEM text.
    pub ca_pem: Option<String>,
}

impl std::fmt::Debug for PeerSetup {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PeerSetup")
            .field("name", &self.name)
            .field("url", &self.url)
            .field("token", &"…")
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncSide {
    /// The server whose interface it is.
    Local,
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    Title,
    Settings,
    Label,
    Region,
}

/// Both servers changed the same thing differently.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncConflict {
    pub kind: ConflictKind,
    pub uid: Option<String>,
    pub local: String,
    pub remote: String,
    pub local_changed_ms: Option<u64>,
    pub remote_changed_ms: Option<u64>,
    /// The side with the clearly later change; none where the times cannot tell.
    pub preselected: Option<SyncSide>,
    /// The side whose value wins; none while it is undecided.
    pub chosen: Option<SyncSide>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewKind {
    ToPeer,
    FromPeer,
    RemovedHere,
    RemovedOnPeer,
    Changes,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewItem {
    pub hash: String,
    pub title: String,
    pub kind: PreviewKind,
    pub to_peer: u32,
    pub from_peer: u32,
    pub conflicts: Vec<SyncConflict>,
    /// Stem sets of one model that differ and are left alone.
    pub stem_sets_differ: Vec<String>,
}

/// What a sync would do; nothing has been written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncPreview {
    pub peer_name: String,
    pub first_sync: bool,
    pub clock_offset_ms: i64,
    pub clock_large: bool,
    pub unchanged: u32,
    pub removals_here: u32,
    pub removals_on_peer: u32,
    pub undecided: u32,
    pub items: Vec<PreviewItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncChoice {
    pub hash: String,
    pub kind: ConflictKind,
    pub uid: Option<String>,
    pub side: SyncSide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemOutcome {
    Done,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemReport {
    pub hash: String,
    pub title: String,
    pub outcome: ItemOutcome,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncReport {
    pub items: Vec<ItemReport>,
    pub cancelled: bool,
    pub completed: bool,
    pub closing_error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncProgress {
    pub total: u32,
    pub done: u32,
    pub current: Option<String>,
}

/// How the last run ended: with a report, or without one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastRun {
    pub report: Option<SyncReport>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncStatus {
    pub running: bool,
    pub progress: SyncProgress,
    pub has_preview: bool,
    pub last: Option<LastRun>,
}

/// A server that has synced with this one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncCounterpart {
    pub instance_id: String,
    pub name: String,
    /// Zero until a sync with it was completed.
    pub synced_until_ms: u64,
}

/// Port: what an admin asks the server about the sync with its peer.
pub trait SyncLink {
    fn fetch_peer(&self) -> impl Future<Output = Result<Option<PeerInfo>, LinkError>>;
    /// Sets the peer up once it answers with the token.
    fn set_peer(&self, setup: &PeerSetup) -> impl Future<Output = Result<(), LinkError>>;
    fn clear_peer(&self) -> impl Future<Output = Result<(), LinkError>>;
    /// Reads both libraries and keeps what a sync would do.
    fn make_sync_preview(&self) -> impl Future<Output = Result<SyncPreview, LinkError>>;
    fn decide_conflicts(
        &self,
        choices: &[SyncChoice],
    ) -> impl Future<Output = Result<SyncPreview, LinkError>>;
    fn start_sync(&self) -> impl Future<Output = Result<(), LinkError>>;
    fn fetch_sync_status(&self) -> impl Future<Output = Result<SyncStatus, LinkError>>;
    fn cancel_sync(&self) -> impl Future<Output = Result<(), LinkError>>;
    fn fetch_counterparts(&self) -> impl Future<Output = Result<Vec<SyncCounterpart>, LinkError>>;
    fn forget_counterpart(&self, instance_id: &str) -> impl Future<Output = Result<(), LinkError>>;
}
