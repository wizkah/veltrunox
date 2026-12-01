//! The library sync with another server (ADR-019), as the Flutter interface calls it.

use crate::api::{RecordingActionError, action_failure, link};
use veltrunox_client_app::{
    ConflictKind, ItemOutcome, PeerSetup, PreviewKind, SyncChoice, SyncLink, SyncPreview, SyncSide,
};

/// The other server this server syncs with. Its token is never shown.
pub struct SyncPeerItem {
    pub name: String,
    pub url: String,
    pub has_certificate: bool,
}

/// What it takes to set the other server up.
pub struct SyncPeerSetup {
    pub name: String,
    pub url: String,
    pub token: String,
    /// The certificate authority of the other server as PEM text.
    pub ca_pem: Option<String>,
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

/// The peer this server syncs with; `None` before one is set up.
pub async fn sync_peer(server_url: String) -> Result<Option<SyncPeerItem>, RecordingActionError> {
    let peer = link(&server_url)
        .fetch_peer()
        .await
        .map_err(action_failure)?;
    Ok(peer.map(|peer| SyncPeerItem {
        name: peer.name,
        url: peer.url,
        has_certificate: peer.has_certificate,
    }))
}

/// Sets the peer up once it answers with the token; nothing is kept before.
pub async fn sync_set_peer(
    server_url: String,
    setup: SyncPeerSetup,
) -> Result<(), RecordingActionError> {
    link(&server_url)
        .set_peer(&PeerSetup {
            name: setup.name,
            url: setup.url,
            token: setup.token,
            ca_pem: setup.ca_pem,
        })
        .await
        .map_err(action_failure)
}

pub async fn sync_clear_peer(server_url: String) -> Result<(), RecordingActionError> {
    link(&server_url).clear_peer().await.map_err(action_failure)
}

/// Reads both libraries and keeps what a sync would do.
pub async fn sync_make_preview(
    server_url: String,
) -> Result<SyncPreviewItem, RecordingActionError> {
    link(&server_url)
        .make_sync_preview()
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
