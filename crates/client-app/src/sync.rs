//! The library sync with another server (ADR-019): the port to what the server that runs it
//! offers, and the words the interface needs for it.

use crate::LinkError;
use std::future::Future;

/// A server this one syncs with (ADR-020). Its token is never shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerEntry {
    pub id: u64,
    pub name: String,
    pub url: String,
    /// Connections are checked against an authority accepted for it.
    pub has_certificate: bool,
    /// Paired over plain HTTP after the confirmation.
    pub allow_plain: bool,
    /// Server time at the last complete sync with it; none before one.
    pub last_sync_ms: Option<u64>,
}

/// How a peer can be used now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeerState {
    Ready,
    /// Why, in English, where the server said.
    Unreachable(Option<String>),
    /// Its token was revoked or refused.
    PairAgain,
    /// It takes no part in a sync, or speaks another version of it.
    TooOld,
    /// Its authority changed; it has to be compared and accepted again.
    CertificateChanged,
    /// The address does not match the names in its certificate.
    NameMismatch,
    /// Another server than the paired one answers at the address.
    OtherServer,
}

/// A server found on the local network: an address and a name, no trust.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundServer {
    pub instance_id: String,
    pub name: String,
    pub url: String,
}

/// How a connection to a server is secured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Transport {
    /// Plain HTTP: everything travels readable.
    Plain,
    /// HTTPS with a certificate the system trusts.
    SystemTrusted,
    /// HTTPS with the server's own authority, to be compared and accepted.
    Untrusted {
        authority_name: String,
        fingerprint: String,
    },
}

/// What a check of a server before pairing found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbedServer {
    /// The address as it will be used.
    pub url: String,
    pub instance_id: String,
    pub name: String,
    pub transport: Transport,
}

/// A pairing with a server the check found. The password is used once there and never kept.
#[derive(Clone, PartialEq, Eq)]
pub struct PairRequest {
    pub url: String,
    /// The fingerprint the person compared and accepted.
    pub fingerprint: Option<String>,
    /// The person confirmed that plain HTTP carries everything readable.
    pub allow_plain: bool,
    pub user_name: String,
    pub password: String,
}

impl std::fmt::Debug for PairRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PairRequest")
            .field("url", &self.url)
            .field("fingerprint", &self.fingerprint)
            .field("allow_plain", &self.allow_plain)
            .field("user_name", &self.user_name)
            .finish_non_exhaustive()
    }
}

/// Whether the server announces itself on the local network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkVisibility {
    pub visible: bool,
    /// Announced now: visible and its network endpoint on.
    pub announced: bool,
    /// The fingerprint of its own certificate authority, for comparing while pairing.
    pub fingerprint: Option<String>,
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
    fn fetch_peers(&self) -> impl Future<Output = Result<Vec<PeerEntry>, LinkError>>;
    /// Forgets the peer and the state kept for it.
    fn remove_peer(&self, id: u64) -> impl Future<Output = Result<(), LinkError>>;
    /// Asks the peer how it can be used now.
    fn check_peer(&self, id: u64) -> impl Future<Output = Result<PeerState, LinkError>>;
    /// Accepts the authority the peer offers now, after the person compared `fingerprint`.
    fn trust_peer(
        &self,
        id: u64,
        fingerprint: &str,
    ) -> impl Future<Output = Result<PeerEntry, LinkError>>;
    /// Looks for servers on the local network, without this one and paired peers.
    fn search_servers(&self) -> impl Future<Output = Result<Vec<FoundServer>, LinkError>>;
    /// Checks a server before pairing: who it is and how it can be trusted.
    fn probe_server(&self, url: &str) -> impl Future<Output = Result<ProbedServer, LinkError>>;
    fn pair(&self, request: &PairRequest) -> impl Future<Output = Result<PeerEntry, LinkError>>;
    fn fetch_visibility(&self) -> impl Future<Output = Result<NetworkVisibility, LinkError>>;
    fn set_visibility(
        &self,
        visible: bool,
    ) -> impl Future<Output = Result<NetworkVisibility, LinkError>>;
    /// Reads both libraries and keeps what a sync with the peer would do.
    fn make_sync_preview(
        &self,
        peer_id: u64,
    ) -> impl Future<Output = Result<SyncPreview, LinkError>>;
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
