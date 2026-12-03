//! The library sync with other servers (ADR-019, ADR-020), as the Flutter interface calls it.

use crate::api::{RecordingActionError, action_failure, link};
use veltrunox_client_app::{
    ConflictKind, ItemOutcome, NetworkVisibility, PairRequest, PeerEntry, PeerState, PreviewKind,
    SyncChoice, SyncLink, SyncPreview, SyncSide, Transport,
};

/// A server this server syncs with. Its token is never shown.
pub struct SyncPeerItem {
    pub id: u64,
    pub name: String,
    pub url: String,
    pub has_certificate: bool,
    /// Paired over plain HTTP after the confirmation.
    pub allow_plain: bool,
    pub last_sync_ms: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SyncPeerState {
    Ready,
    Unreachable,
    PairAgain,
    TooOld,
    CertificateChanged,
    NameMismatch,
    OtherServer,
}

/// How a peer can be used now.
pub struct SyncPeerCheck {
    pub state: SyncPeerState,
    /// Why it cannot be reached, in English.
    pub detail: Option<String>,
}

/// A server found on the local network.
pub struct SyncFoundServer {
    pub instance_id: String,
    pub name: String,
    pub url: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SyncTransport {
    Plain,
    SystemTrusted,
    Untrusted,
}

/// What a check of a server before pairing found.
pub struct SyncProbeItem {
    /// The address as it will be used.
    pub url: String,
    pub instance_id: String,
    pub name: String,
    pub transport: SyncTransport,
    /// For an untrusted authority: its name and fingerprint, to be compared.
    pub authority_name: Option<String>,
    pub fingerprint: Option<String>,
}

/// A pairing; the password is used once at the other server and never kept.
pub struct SyncPairRequest {
    pub url: String,
    pub fingerprint: Option<String>,
    pub allow_plain: bool,
    pub user_name: String,
    pub password: String,
}

pub struct SyncVisibilityItem {
    pub visible: bool,
    pub announced: bool,
    pub fingerprint: Option<String>,
}

fn peer_item(peer: PeerEntry) -> SyncPeerItem {
    SyncPeerItem {
        id: peer.id,
        name: peer.name,
        url: peer.url,
        has_certificate: peer.has_certificate,
        allow_plain: peer.allow_plain,
        last_sync_ms: peer.last_sync_ms,
    }
}

fn visibility_item(visibility: NetworkVisibility) -> SyncVisibilityItem {
    SyncVisibilityItem {
        visible: visibility.visible,
        announced: visibility.announced,
        fingerprint: visibility.fingerprint,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SyncSideChoice {
    /// This server.
    Local,
    /// The other server.
    Remote,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SyncConflictKind {
    Title,
    Settings,
    Label,
    Region,
}

/// Both servers changed the same thing differently.
pub struct SyncConflictItem {
    pub kind: SyncConflictKind,
    pub uid: Option<String>,
    pub local: String,
    pub remote: String,
    pub local_changed_ms: Option<u64>,
    pub remote_changed_ms: Option<u64>,
    /// The side with the clearly later change; none where the times cannot tell.
    pub preselected: Option<SyncSideChoice>,
    /// The side whose value wins; none while it is undecided.
    pub chosen: Option<SyncSideChoice>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SyncPreviewKind {
    ToPeer,
    FromPeer,
    RemovedHere,
    RemovedOnPeer,
    Changes,
}

pub struct SyncPreviewEntry {
    pub hash: String,
    pub title: String,
    pub kind: SyncPreviewKind,
    pub to_peer: u32,
    pub from_peer: u32,
    pub conflicts: Vec<SyncConflictItem>,
    pub stem_sets_differ: Vec<String>,
}

/// What a sync would do; nothing has been written.
pub struct SyncPreviewItem {
    pub peer_name: String,
    pub first_sync: bool,
    pub clock_offset_ms: i64,
    pub clock_large: bool,
    pub unchanged: u32,
    pub removals_here: u32,
    pub removals_on_peer: u32,
    pub undecided: u32,
    pub entries: Vec<SyncPreviewEntry>,
}

pub struct SyncChoiceItem {
    pub hash: String,
    pub kind: SyncConflictKind,
    pub uid: Option<String>,
    pub side: SyncSideChoice,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SyncItemOutcome {
    Done,
    Skipped,
    Failed,
}

pub struct SyncReportEntry {
    pub hash: String,
    pub title: String,
    pub outcome: SyncItemOutcome,
    pub reason: Option<String>,
}

pub struct SyncReportItem {
    pub entries: Vec<SyncReportEntry>,
    pub cancelled: bool,
    pub completed: bool,
    pub closing_error: Option<String>,
}

pub struct SyncStatusItem {
    pub running: bool,
    pub total: u32,
    pub done: u32,
    pub current: Option<String>,
    pub has_preview: bool,
    /// Whether a run has ended since the last preview.
    pub has_last_run: bool,
    pub report: Option<SyncReportItem>,
    /// Why the last run ended without a report.
    pub error: Option<String>,
}

pub struct SyncCounterpartItem {
    pub instance_id: String,
    pub name: String,
    /// Zero until a sync with it was completed.
    pub synced_until_ms: u64,
}

fn side_choice(side: SyncSide) -> SyncSideChoice {
    match side {
        SyncSide::Local => SyncSideChoice::Local,
        SyncSide::Remote => SyncSideChoice::Remote,
    }
}

fn conflict_kind(kind: ConflictKind) -> SyncConflictKind {
    match kind {
        ConflictKind::Title => SyncConflictKind::Title,
        ConflictKind::Settings => SyncConflictKind::Settings,
        ConflictKind::Label => SyncConflictKind::Label,
        ConflictKind::Region => SyncConflictKind::Region,
    }
}

fn preview_item(preview: SyncPreview) -> SyncPreviewItem {
    SyncPreviewItem {
        peer_name: preview.peer_name,
        first_sync: preview.first_sync,
        clock_offset_ms: preview.clock_offset_ms,
        clock_large: preview.clock_large,
        unchanged: preview.unchanged,
        removals_here: preview.removals_here,
        removals_on_peer: preview.removals_on_peer,
        undecided: preview.undecided,
        entries: preview
            .items
            .into_iter()
            .map(|item| SyncPreviewEntry {
                hash: item.hash,
                title: item.title,
                kind: match item.kind {
                    PreviewKind::ToPeer => SyncPreviewKind::ToPeer,
                    PreviewKind::FromPeer => SyncPreviewKind::FromPeer,
                    PreviewKind::RemovedHere => SyncPreviewKind::RemovedHere,
                    PreviewKind::RemovedOnPeer => SyncPreviewKind::RemovedOnPeer,
                    PreviewKind::Changes => SyncPreviewKind::Changes,
                },
                to_peer: item.to_peer,
                from_peer: item.from_peer,
                conflicts: item
                    .conflicts
                    .into_iter()
                    .map(|conflict| SyncConflictItem {
                        kind: conflict_kind(conflict.kind),
                        uid: conflict.uid,
                        local: conflict.local,
                        remote: conflict.remote,
                        local_changed_ms: conflict.local_changed_ms,
                        remote_changed_ms: conflict.remote_changed_ms,
                        preselected: conflict.preselected.map(side_choice),
                        chosen: conflict.chosen.map(side_choice),
                    })
                    .collect(),
                stem_sets_differ: item.stem_sets_differ,
            })
            .collect(),
    }
}

/// The servers this server syncs with.
pub async fn sync_peers(server_url: String) -> Result<Vec<SyncPeerItem>, RecordingActionError> {
    let peers = link(&server_url)
        .fetch_peers()
        .await
        .map_err(action_failure)?;
    Ok(peers.into_iter().map(peer_item).collect())
}

/// Forgets the peer and the state kept for it.
pub async fn sync_remove_peer(server_url: String, id: u64) -> Result<(), RecordingActionError> {
    link(&server_url)
        .remove_peer(id)
        .await
        .map_err(action_failure)
}

/// Asks the peer how it can be used now.
pub async fn sync_check_peer(
    server_url: String,
    id: u64,
) -> Result<SyncPeerCheck, RecordingActionError> {
    let state = link(&server_url)
        .check_peer(id)
        .await
        .map_err(action_failure)?;
    let (state, detail) = match state {
        PeerState::Ready => (SyncPeerState::Ready, None),
        PeerState::Unreachable(detail) => (SyncPeerState::Unreachable, detail),
        PeerState::PairAgain => (SyncPeerState::PairAgain, None),
        PeerState::TooOld => (SyncPeerState::TooOld, None),
        PeerState::CertificateChanged => (SyncPeerState::CertificateChanged, None),
        PeerState::NameMismatch => (SyncPeerState::NameMismatch, None),
        PeerState::OtherServer => (SyncPeerState::OtherServer, None),
    };
    Ok(SyncPeerCheck { state, detail })
}

/// Accepts the authority the peer offers now, after the person compared `fingerprint`.
pub async fn sync_trust_peer(
    server_url: String,
    id: u64,
    fingerprint: String,
) -> Result<SyncPeerItem, RecordingActionError> {
    link(&server_url)
        .trust_peer(id, &fingerprint)
        .await
        .map(peer_item)
        .map_err(action_failure)
}

/// Looks for servers on the local network; takes a few seconds.
pub async fn sync_search(server_url: String) -> Result<Vec<SyncFoundServer>, RecordingActionError> {
    let found = link(&server_url)
        .search_servers()
        .await
        .map_err(action_failure)?;
    Ok(found
        .into_iter()
        .map(|server| SyncFoundServer {
            instance_id: server.instance_id,
            name: server.name,
            url: server.url,
        })
        .collect())
}

/// Checks a server before pairing: who it is and how it can be trusted.
pub async fn sync_probe(
    server_url: String,
    url: String,
) -> Result<SyncProbeItem, RecordingActionError> {
    let probed = link(&server_url)
        .probe_server(&url)
        .await
        .map_err(action_failure)?;
    let (transport, authority_name, fingerprint) = match probed.transport {
        Transport::Plain => (SyncTransport::Plain, None, None),
        Transport::SystemTrusted => (SyncTransport::SystemTrusted, None, None),
        Transport::Untrusted {
            authority_name,
            fingerprint,
        } => (
            SyncTransport::Untrusted,
            Some(authority_name),
            Some(fingerprint),
        ),
    };
    Ok(SyncProbeItem {
        url: probed.url,
        instance_id: probed.instance_id,
        name: probed.name,
        transport,
        authority_name,
        fingerprint,
    })
}

/// Pairs with a server by a sign-in of one of its admins and keeps it as a peer.
pub async fn sync_pair(
    server_url: String,
    request: SyncPairRequest,
) -> Result<SyncPeerItem, RecordingActionError> {
    link(&server_url)
        .pair(&PairRequest {
            url: request.url,
            fingerprint: request.fingerprint,
            allow_plain: request.allow_plain,
            user_name: request.user_name,
            password: request.password,
        })
        .await
        .map(peer_item)
        .map_err(action_failure)
}

pub async fn sync_visibility(
    server_url: String,
) -> Result<SyncVisibilityItem, RecordingActionError> {
    link(&server_url)
        .fetch_visibility()
        .await
        .map(visibility_item)
        .map_err(action_failure)
}

pub async fn sync_set_visibility(
    server_url: String,
    visible: bool,
) -> Result<SyncVisibilityItem, RecordingActionError> {
    link(&server_url)
        .set_visibility(visible)
        .await
        .map(visibility_item)
        .map_err(action_failure)
}

/// Reads both libraries and keeps what a sync with the peer would do.
pub async fn sync_make_preview(
    server_url: String,
    peer_id: u64,
) -> Result<SyncPreviewItem, RecordingActionError> {
    link(&server_url)
        .make_sync_preview(peer_id)
        .await
        .map(preview_item)
        .map_err(action_failure)
}

/// Decides conflicts of the kept preview; answers the preview as it is then.
pub async fn sync_decide(
    server_url: String,
    choices: Vec<SyncChoiceItem>,
) -> Result<SyncPreviewItem, RecordingActionError> {
    let choices: Vec<SyncChoice> = choices
        .into_iter()
        .map(|choice| SyncChoice {
            hash: choice.hash,
            kind: match choice.kind {
                SyncConflictKind::Title => ConflictKind::Title,
                SyncConflictKind::Settings => ConflictKind::Settings,
                SyncConflictKind::Label => ConflictKind::Label,
                SyncConflictKind::Region => ConflictKind::Region,
            },
            uid: choice.uid,
            side: match choice.side {
                SyncSideChoice::Local => SyncSide::Local,
                SyncSideChoice::Remote => SyncSide::Remote,
            },
        })
        .collect();
    link(&server_url)
        .decide_conflicts(&choices)
        .await
        .map(preview_item)
        .map_err(action_failure)
}

/// Runs the kept preview.
pub async fn sync_start(server_url: String) -> Result<(), RecordingActionError> {
    link(&server_url).start_sync().await.map_err(action_failure)
}

pub async fn sync_status(server_url: String) -> Result<SyncStatusItem, RecordingActionError> {
    let status = link(&server_url)
        .fetch_sync_status()
        .await
        .map_err(action_failure)?;
    let (has_last_run, report, error) = match status.last {
        None => (false, None, None),
        Some(last) => (
            true,
            last.report.map(|report| SyncReportItem {
                entries: report
                    .items
                    .into_iter()
                    .map(|item| SyncReportEntry {
                        hash: item.hash,
                        title: item.title,
                        outcome: match item.outcome {
                            ItemOutcome::Done => SyncItemOutcome::Done,
                            ItemOutcome::Skipped => SyncItemOutcome::Skipped,
                            ItemOutcome::Failed => SyncItemOutcome::Failed,
                        },
                        reason: item.reason,
                    })
                    .collect(),
                cancelled: report.cancelled,
                completed: report.completed,
                closing_error: report.closing_error,
            }),
            last.error,
        ),
    };
    Ok(SyncStatusItem {
        running: status.running,
        total: status.progress.total,
        done: status.progress.done,
        current: status.progress.current,
        has_preview: status.has_preview,
        has_last_run,
        report,
        error,
    })
}

/// Stops the running sync after the recording it is at.
pub async fn sync_cancel(server_url: String) -> Result<(), RecordingActionError> {
    link(&server_url)
        .cancel_sync()
        .await
        .map_err(action_failure)
}

/// The servers that have synced with this one.
pub async fn sync_counterparts(
    server_url: String,
) -> Result<Vec<SyncCounterpartItem>, RecordingActionError> {
    let found = link(&server_url)
        .fetch_counterparts()
        .await
        .map_err(action_failure)?;
    Ok(found
        .into_iter()
        .map(|counterpart| SyncCounterpartItem {
            instance_id: counterpart.instance_id,
            name: counterpart.name,
            synced_until_ms: counterpart.synced_until_ms,
        })
        .collect())
}

pub async fn sync_forget_counterpart(
    server_url: String,
    instance_id: String,
) -> Result<(), RecordingActionError> {
    link(&server_url)
        .forget_counterpart(&instance_id)
        .await
        .map_err(action_failure)
}
