//! What the interface of a server needs to run a library sync with its peers (ADR-019, ADR-020):
//! check and pair servers, look at the preview and decide conflicts, run the sync and follow it.

use serde::{Deserialize, Serialize};

/// `POST` (`PreviewRequestDto`; without a body: the only peer) reads both libraries and keeps what
/// a sync would do (answer: `PreviewDto`); `GET` shows the kept preview.
pub const SYNC_PREVIEW_PATH: &str = "/api/v1/sync/preview";
/// `GET`: the servers this one syncs with (`PeerListDto`).
pub const SYNC_PEERS_PATH: &str = "/api/v1/sync/peers";
/// `DELETE` removes a peer and the state kept for it; `{id}` is `PeerEntryDto::id`.
pub const SYNC_PEER_ITEM_PATH: &str = "/api/v1/sync/peers/{id}";
/// `POST`: how the peer can be used now (`PeerCheckDto`); asks the peer.
pub const SYNC_PEER_CHECK_PATH: &str = "/api/v1/sync/peers/{id}/check";
/// `POST` (`TrustRequestDto`) accepts the certificate authority the peer offers now, after the
/// person compared its fingerprint; the token stays (answer: `PeerEntryDto`).
pub const SYNC_PEER_TRUST_PATH: &str = "/api/v1/sync/peers/{id}/trust";
/// `POST` looks for servers on the local network for a few seconds (`FoundServerListDto`);
/// this one and those already paired are left out.
pub const SYNC_SEARCH_PATH: &str = "/api/v1/sync/search";
/// `GET` and `PUT` (`VisibilitySetDto`) the setting "visible on the network" (`VisibilityDto`).
pub const SYNC_VISIBILITY_PATH: &str = "/api/v1/sync/visibility";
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
/// Public `GET`: who this server is, for a server that wants to pair with it (`ServerIdentityDto`).
pub const SYNC_IDENTITY_PATH: &str = "/api/v1/sync/identity";
/// `POST` (`ProbeRequestDto`): checks a server before pairing with it (answer: `ProbeDto`).
pub const SYNC_PROBE_PATH: &str = "/api/v1/sync/probe";
/// `POST` (`PairRequestDto`): pairs with a server by an admin sign-in there and keeps it as the
/// peer (answer: `PeerEntryDto`).
pub const SYNC_PAIR_PATH: &str = "/api/v1/sync/pair";
/// Public `GET`: the certificate authority of a server that runs one of its own
/// (`TlsAuthorityDto`); not found on a server without one (ADR-020).
pub const TLS_CA_PATH: &str = "/api/v1/tls/ca";

/// A certificate authority and its SHA-256 fingerprint (upper-case hex pairs separated by `:`).
/// A server that checks another computes the fingerprint itself and never trusts this field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TlsAuthorityDto {
    pub certificate_pem: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerIdentityDto {
    /// The identity of the server, made once (as in the manifest).
    pub instance_id: String,
    pub name: String,
    /// The version of the sync messages (`SYNC_FORMAT_VERSION`).
    pub format_version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeRequestDto {
    /// `https://host:port`, `http://host:port` or `host:port` (then HTTPS).
    pub url: String,
}

/// How a connection to the server is secured, as the probing server found it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TransportDto {
    /// Plain HTTP: everything travels readable.
    Plain,
    /// HTTPS with a certificate the system trusts.
    SystemTrusted,
    /// HTTPS with a certificate of the server's own authority, to be compared and accepted.
    Untrusted {
        authority_name: String,
        fingerprint: String,
    },
}

/// The pairing with a server the probe found. The password is used for one sign-in at that
/// server and is never kept.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairRequestDto {
    pub url: String,
    /// The fingerprint the person compared and accepted, for a server with its own authority.
    #[serde(default)]
    pub fingerprint: Option<String>,
    /// The person confirmed that a plain HTTP connection carries everything readable.
    #[serde(default)]
    pub allow_plain: bool,
    pub user_name: String,
    pub password: String,
}

impl std::fmt::Debug for PairRequestDto {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PairRequestDto")
            .field("url", &self.url)
            .field("fingerprint", &self.fingerprint)
            .field("allow_plain", &self.allow_plain)
            .field("user_name", &self.user_name)
            .field("password", &"…")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeDto {
    /// The address as it will be used.
    pub url: String,
    pub identity: ServerIdentityDto,
    pub transport: TransportDto,
}

/// A server this one syncs with. Its token is never shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerEntryDto {
    pub id: u64,
    pub name: String,
    pub url: String,
    /// Connections are checked against an authority accepted for it.
    pub has_certificate: bool,
    /// Paired over plain HTTP after the confirmation.
    pub allow_plain: bool,
    /// Server time of this server at the last complete sync; absent before one.
    #[serde(default)]
    pub last_sync_ms: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerListDto {
    pub peers: Vec<PeerEntryDto>,
}

/// A server found on the local network: an address and a name, no trust.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundServerDto {
    pub instance_id: String,
    pub name: String,
    /// With `https://` or `http://`; for `SYNC_PROBE_PATH`.
    pub url: String,
    /// The version of the sync messages it announces.
    pub format_version: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundServerListDto {
    pub servers: Vec<FoundServerDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisibilityDto {
    /// The setting; on unless switched off.
    pub visible: bool,
    /// Whether the server announces itself now: visible and its network endpoint on.
    pub announced: bool,
    /// The SHA-256 fingerprint of the certificate authority of the network endpoint, for a
    /// person who compares it while pairing; absent without an authority of its own.
    #[serde(default)]
    pub fingerprint: Option<String>,
}

/// How a peer can be used now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeerStateDto {
    Ready,
    Unreachable,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerCheckDto {
    pub state: PeerStateDto,
    /// Why it cannot be reached, in English, for `Unreachable`.
    #[serde(default)]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustRequestDto {
    /// The fingerprint the person compared, as `ProbeDto` showed it.
    pub fingerprint: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisibilitySetDto {
    pub visible: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewRequestDto {
    pub peer_id: u64,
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
    #[serde(default)]
    pub peer_id: u64,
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
    /// The peer the preview, the run or the last run is about.
    #[serde(default)]
    pub peer_id: Option<u64>,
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
