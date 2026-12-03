//! Running a library sync with the peer (ADR-019): read both libraries, work out what to change,
//! and change it one recording after the other. Blocking; a run has a thread of its own.

use crate::http::remove_recording;
use crate::peer_link::{PeerError, PeerLink};
use crate::state::AppState;
use crate::stems_http::install_package;
use crate::sync_http::{apply_state, current, describe};
use crate::upload::{TemporaryFile, add_audio_file};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use veltrunox_core::{
    Change, ClockOffset, Effect, MergeContext, MergePlan, RecordingAction, RecordingPlan,
    RecordingState, RecordingTitle, Removals, Side, SideRecording, StemSource, agreed_state,
    fix_selection, plan_library, removals, resulting_states,
};
use veltrunox_protocol::{
    PackageRecordingDto, RecordingStateDto, SyncApplyDto, SyncDeleteDto, SyncDoneDto,
    recording_state_from_dto, recording_state_to_dto, sync_recording_from_dto,
};
use veltrunox_server_app::{Counterpart, PeerConfig, PlaybackBroadcast, StorageError};

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("no other server is set up")]
    NotConfigured,
    #[error("this server does not know that peer")]
    UnknownPeer,
    /// The address of the peer now leads to another server than the one paired.
    #[error("the server at the address of the peer is another one")]
    OtherServer,
    #[error("a server cannot sync with itself")]
    Itself,
    #[error(transparent)]
    Peer(#[from] PeerError),
    #[error("the library cannot be read: {0}")]
    Storage(String),
    #[error("a sync is running")]
    Busy,
    #[error("there is no preview to run")]
    NoPreview,
}

impl From<StorageError> for SyncError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error.to_string())
    }
}

/// What the sync would do with one recording.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanItem {
    pub hash: String,
    pub title: String,
    pub action: RecordingAction,
    pub local: SideRecording,
    pub remote: SideRecording,
}

/// What a sync with the peer would change; nothing has been written. The conflicts in it can
/// be decided before the sync is run.
#[derive(Debug, Clone)]
pub struct Preview {
    pub peer_id: u64,
    pub peer: PeerConfig,
    pub peer_instance: String,
    /// No sync with this peer has been completed before.
    pub first_sync: bool,
    pub clock: ClockOffset,
    /// The time on this server before its library was read.
    pub local_read_ms: u64,
    /// The time on the peer when it read its library.
    pub peer_read_ms: u64,
    pub items: Vec<PlanItem>,
    /// Recordings both sides have in the same state.
    pub unchanged: usize,
    bases: BTreeMap<String, RecordingState>,
}

impl Preview {
    /// The recordings that would be removed, per side.
    pub fn removals(&self) -> Removals {
        let plans: Vec<RecordingPlan> = self
            .items
            .iter()
            .map(|item| RecordingPlan {
                hash: item.hash.clone(),
                action: item.action.clone(),
            })
            .collect();
        removals(&plans)
    }

    /// Conflicts nobody has chosen a side for.
    pub fn undecided_count(&self) -> usize {
        self.items
            .iter()
            .map(|item| match &item.action {
                RecordingAction::Merge(plan) => plan.undecided_count(),
                _ => 0,
            })
            .sum()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Done,
    Skipped(String),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemReport {
    pub hash: String,
    pub title: String,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub items: Vec<ItemReport>,
    pub cancelled: bool,
    /// Every recording is done and the peer knows it: the sync counts as complete.
    pub completed: bool,
    /// Why the end of the sync could not be told, if it could not.
    pub closing_error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    pub total: usize,
    pub done: usize,
    pub current: Option<String>,
}

/// What a running sync reports and is told: how far it is, and to stop.
#[derive(Debug, Default)]
pub struct RunControl {
    cancel: AtomicBool,
    progress: Mutex<Progress>,
}

impl RunControl {
    /// Stops after the recording in progress.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn progress(&self) -> Progress {
        self.progress
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn set(&self, progress: Progress) {
        *self
            .progress
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = progress;
    }
}

fn sides(
    recordings: BTreeMap<String, SideRecording>,
    deleted: BTreeMap<String, u64>,
) -> BTreeMap<String, SideRecording> {
    let mut sides = recordings;
    for (hash, deleted_ms) in deleted {
        sides
            .entry(hash)
            .or_insert_with(|| SideRecording::absent(Some(deleted_ms)));
    }
    sides
}

/// Reads both libraries and works out what a sync would do. Nothing is written. Blocking.
pub fn preview(app: &AppState, peer_id: u64) -> Result<Preview, SyncError> {
    let known = app.peers.peer(peer_id)?.ok_or(SyncError::UnknownPeer)?;
    let peer = known.config;
    let link = PeerLink::new(&peer)?;
    // Asked without the token, so the token never reaches a server other than the paired one.
    if let Some(paired) = &known.instance_id
        && link.identity()?.instance_id != *paired
    {
        return Err(SyncError::OtherServer);
    }
    let sent = app.sync.server_time_ms()?;
    let manifest = link.manifest()?;
    let received = app.sync.server_time_ms()?;
    let clock = ClockOffset::measure(sent, received, manifest.server_time_ms);

    let local_read_ms = app.sync.server_time_ms()?;
    let library = app.sync.library()?;
    if library.instance_id == manifest.instance_id {
        return Err(SyncError::Itself);
    }
    match &known.instance_id {
        Some(paired) if *paired != manifest.instance_id => return Err(SyncError::OtherServer),
        Some(_) => {}
        None => app
            .peers
            .set_peer_instance(peer_id, &manifest.instance_id)?,
    }
    let first_sync = !app.sync_state.counterparts()?.iter().any(|counterpart| {
        counterpart.instance_id == manifest.instance_id && counterpart.synced_until_ms > 0
    });

    let local = sides(library.recordings, library.deleted);
    let mut remote_recordings = BTreeMap::new();
    for dto in &manifest.recordings {
        let (hash, side) = sync_recording_from_dto(dto)
            .map_err(|error| PeerError::BadAnswer(error.to_string()))?;
        remote_recordings.insert(hash, side);
    }
    let remote = sides(
        remote_recordings,
        manifest
            .deleted
            .iter()
            .map(|deleted| (deleted.hash.clone(), deleted.deleted_ms))
            .collect(),
    );

    let hashes: BTreeSet<&String> = local.keys().chain(remote.keys()).collect();
    let mut bases = BTreeMap::new();
    for hash in &hashes {
        let stored = app.sync_state.sync_base(&manifest.instance_id, hash)?;
        // A base that cannot be read counts as none.
        if let Some(state) = stored
            .and_then(|text| serde_json::from_str::<RecordingStateDto>(&text).ok())
            .and_then(|dto| recording_state_from_dto(&dto).ok())
        {
            bases.insert((*hash).clone(), state);
        }
    }

    let context = MergeContext { clock, first_sync };
    let plans = plan_library(&bases, &local, &remote, &context);
    let absent = SideRecording::absent(None);
    let items: Vec<PlanItem> = plans
        .into_iter()
        .map(|plan| {
            let local_side = local.get(&plan.hash).unwrap_or(&absent).clone();
            let remote_side = remote.get(&plan.hash).unwrap_or(&absent).clone();
            let title = [&local_side, &remote_side]
                .iter()
                .find_map(|side| side.state.as_ref().map(|state| state.title.as_str()))
                .unwrap_or(&plan.hash)
                .to_owned();
            PlanItem {
                hash: plan.hash,
                title,
                action: plan.action,
                local: local_side,
                remote: remote_side,
            }
        })
        .collect();
    let unchanged = hashes
        .iter()
        .filter(|hash| {
            let present = local.get(**hash).is_some_and(|side| side.state.is_some())
                || remote.get(**hash).is_some_and(|side| side.state.is_some());
            present && !items.iter().any(|item| &&item.hash == *hash)
        })
        .count();
    Ok(Preview {
        peer_id,
        peer: peer.clone(),
        peer_instance: manifest.instance_id,
        first_sync,
        clock,
        local_read_ms,
        peer_read_ms: manifest.server_time_ms,
        items,
        unchanged,
        bases,
    })
}

/// Carries out the preview, recording by recording. One that fails is reported and the others
/// go on. The sync counts as complete, and the peer is told so, only if every recording is done.
/// Blocking.
pub fn run(app: &AppState, preview: &Preview, control: &RunControl) -> Result<Report, SyncError> {
    let link = PeerLink::new(&preview.peer)?;
    app.sync
        .ensure_counterpart(&preview.peer_instance, &preview.peer.name)?;
    let mut report = Report::default();
    let mut progress = Progress {
        total: preview.items.len(),
        ..Progress::default()
    };
    control.set(progress.clone());
    for item in &preview.items {
        if control.cancel.load(Ordering::SeqCst) {
            report.cancelled = true;
            report.items.push(ItemReport {
                hash: item.hash.clone(),
                title: item.title.clone(),
                outcome: Outcome::Skipped("the sync was stopped".to_owned()),
            });
            continue;
        }
        progress.current = Some(item.title.clone());
        control.set(progress.clone());
        let outcome = match carry_out(app, &link, preview, item) {
            Ok(()) => Outcome::Done,
            Err(reason) => Outcome::Failed(reason),
        };
        report.items.push(ItemReport {
            hash: item.hash.clone(),
            title: item.title.clone(),
            outcome,
        });
        progress.done += 1;
        control.set(progress.clone());
    }
    progress.current = None;
    control.set(progress);

    let everything_done = !report.cancelled
        && report
            .items
            .iter()
            .all(|item| item.outcome == Outcome::Done);
    if everything_done {
        match finish(app, &link, preview) {
            Ok(()) => report.completed = true,
            Err(reason) => report.closing_error = Some(reason),
        }
    }
    Ok(report)
}

/// Tells the peer and notes that the sync is complete.
fn finish(app: &AppState, link: &PeerLink, preview: &Preview) -> Result<(), String> {
    let own = app.sync.instance_id().map_err(text)?;
    link.done(&SyncDoneDto {
        instance_id: own,
        name: own_name(),
        synced_until_ms: preview.peer_read_ms,
    })
    .map_err(text)?;
    app.sync
        .record_sync(&Counterpart {
            instance_id: preview.peer_instance.clone(),
            name: preview.peer.name.clone(),
            synced_until_ms: preview.local_read_ms,
        })
        .map_err(text)
}

/// What this server is called to the peer.
pub(crate) fn own_name() -> String {
    ["COMPUTERNAME", "HOSTNAME"]
        .iter()
        .find_map(|name| {
            std::env::var(name)
                .ok()
                .filter(|value| !value.trim().is_empty())
        })
        // A service under systemd has neither variable; the system knows the name anyway.
        .or_else(|| {
            Some(
                gethostname::gethostname()
                    .to_string_lossy()
                    .trim()
                    .to_owned(),
            )
            .filter(|name| !name.is_empty())
        })
        .unwrap_or_else(|| "a Veltrunox server".to_owned())
}

fn text(error: impl Display) -> String {
    error.to_string()
}

fn carry_out(
    app: &AppState,
    link: &PeerLink,
    preview: &Preview,
    item: &PlanItem,
) -> Result<(), String> {
    match &item.action {
        RecordingAction::Create { on: Side::Remote } => create_on_peer(app, link, item)?,
        RecordingAction::Create { on: Side::Local } => create_here(app, link, item)?,
        RecordingAction::Remove { from: Side::Local } => remove_here(app, item)?,
        RecordingAction::Remove { from: Side::Remote } => remove_on_peer(link, item)?,
        RecordingAction::Merge(plan) => merge(app, link, item, plan)?,
    }
    remember(app, link, preview, item)
}

/// Keeps what both sides now agree on as the base of the next sync.
fn remember(
    app: &AppState,
    link: &PeerLink,
    preview: &Preview,
    item: &PlanItem,
) -> Result<(), String> {
    let instance = &preview.peer_instance;
    let here = current(app, &item.hash).ok().map(|(_, state)| state);
    let there = peer_state(link, &item.hash)?;
    let base = match (&here, &there) {
        (Some(here), Some(there)) => agreed_state(preview.bases.get(&item.hash), here, there),
        _ => None,
    };
    let result = match base {
        Some(state) => {
            let text = serde_json::to_string(&recording_state_to_dto(&state)).map_err(text)?;
            app.sync_state.save_sync_base(instance, &item.hash, &text)
        }
        None => app.sync_state.delete_sync_base(instance, &item.hash),
    };
    result.map_err(text)
}

fn peer_state(link: &PeerLink, hash: &str) -> Result<Option<RecordingState>, String> {
    link.recording(hash)
        .map_err(text)?
        .map(|dto| recording_state_from_dto(&dto.state).map_err(text))
        .transpose()
}

fn state_of(side: &SideRecording) -> Result<&RecordingState, String> {
    side.state
        .as_ref()
        .ok_or_else(|| "the recording is gone".to_owned())
}

/// The name the audio file gets on the peer: the title and the extension of the stored file.
fn file_name(title: &RecordingTitle, path: &Path) -> String {
    let title: String = title
        .as_str()
        .chars()
        .map(|letter| {
            if matches!(letter, '/' | '\\') {
                '_'
            } else {
                letter
            }
        })
        .collect();
    match path.extension().and_then(|extension| extension.to_str()) {
        Some(extension) => format!("{title}.{extension}"),
        None => title,
    }
}

/// Title and extension of a file name, as an upload reads them.
fn split_name(name: &str, fallback: &RecordingTitle) -> (RecordingTitle, Option<String>) {
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, Some(extension)),
        _ => (name, None),
    };
    let extension = extension
        .filter(|extension| {
            (1..=8).contains(&extension.len())
                && extension
                    .chars()
                    .all(|letter| letter.is_ascii_alphanumeric())
        })
        .map(str::to_ascii_lowercase);
    (
        RecordingTitle::new(stem).unwrap_or_else(|_| fallback.clone()),
        extension,
    )
}

fn sha256_of(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(text)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 1 << 16];
    loop {
        let read = std::io::Read::read(&mut file, &mut buffer).map_err(text)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// Brings `wanted` in line with what the side has now: stem sets it does not have are left
/// out, and those it has are as they are there; the selection follows.
fn aligned(mut wanted: RecordingState, now: &RecordingState) -> RecordingState {
    wanted.stem_sets = wanted
        .stem_sets
        .keys()
        .filter_map(|source| {
            now.stem_sets
                .get(source)
                .map(|fingerprint| (source.clone(), fingerprint.clone()))
        })
        .collect();
    fix_selection(&mut wanted, now);
    wanted
}

/// Sends the stem sets of the local recording to the peer, as packages.
fn send_stem_sets(
    app: &AppState,
    link: &PeerLink,
    hash: &str,
    sources: impl IntoIterator<Item = StemSource>,
) -> Result<(), String> {
    let Some(store) = app.stem_store.as_ref() else {
        return Ok(());
    };
    let found = app
        .media
        .recording_by_hash(hash)
        .map_err(text)?
        .ok_or("the recording is gone")?;
    for source in sources {
        let written = {
            // Held so that no replaced file is swept away while the package is written.
            let _guard = store.lock();
            let Some(set) = app
                .stem_repository
                .stem_set_of(found.id, &source)
                .map_err(text)?
                .filter(|set| !set.stems.is_empty())
            else {
                continue;
            };
            store
                .write(
                    PackageRecordingDto {
                        content_hash: hash.to_owned(),
                        title: found.title.as_str().to_owned(),
                    },
                    &set,
                )
                .map_err(text)?
        };
        link.upload_stems(written.path()).map_err(text)?;
    }
    Ok(())
}

/// Reads stem sets of the peer's recording and installs them here.
fn fetch_stem_sets(
    app: &AppState,
    link: &PeerLink,
    hash: &str,
    sources: impl IntoIterator<Item = StemSource>,
) -> Result<(), String> {
    let Some(store) = app.stem_store.as_ref() else {
        return Ok(());
    };
    for source in sources {
        let received = store.temporary_file("zip");
        link.download_stems(hash, source.as_str(), received.path())
            .map_err(text)?;
        install_package(app, store, received.path()).map_err(|error| describe(&error))?;
    }
    Ok(())
}

fn create_on_peer(app: &AppState, link: &PeerLink, item: &PlanItem) -> Result<(), String> {
    let wanted = state_of(&item.local)?;
    let (id, _) = current(app, &item.hash).map_err(|error| describe(&error))?;
    let path = app
        .media
        .media_path(id)
        .map_err(text)?
        .ok_or("the recording has no audio file")?;
    link.upload_audio(&path, &file_name(&wanted.title, &path), &item.hash)
        .map_err(text)?;
    send_stem_sets(app, link, &item.hash, wanted.stem_sets.keys().cloned())?;
    let now = peer_state(link, &item.hash)?.ok_or("the peer did not keep the recording")?;
    let desired = aligned(wanted.clone(), &now);
    if desired != now {
        link.apply(
            &item.hash,
            &SyncApplyDto {
                expected: recording_state_to_dto(&now),
                desired: recording_state_to_dto(&desired),
            },
        )
        .map_err(text)?;
    }
    Ok(())
}

fn create_here(app: &AppState, link: &PeerLink, item: &PlanItem) -> Result<(), String> {
    let wanted = state_of(&item.remote)?;
    let uploads = app
        .uploads
        .as_ref()
        .ok_or("this server takes no new audio")?;
    let mut received = TemporaryFile(Some(uploads.temporary_path(None)));
    let name = link
        .download_audio(&item.hash, received.path())
        .map_err(text)?;
    if sha256_of(received.path())? != item.hash {
        return Err("the audio that arrived is not the audio that was meant".to_owned());
    }
    let (title, extension) = split_name(&name, &wanted.title);
    let named = uploads.temporary_path(extension.as_deref());
    std::fs::rename(received.path(), &named).map_err(text)?;
    received.keep();
    add_audio_file(
        app,
        uploads,
        TemporaryFile(Some(named)),
        title,
        extension.as_deref(),
        &item.hash,
    )
    .map_err(|error| describe(&error))?;
    fetch_stem_sets(app, link, &item.hash, wanted.stem_sets.keys().cloned())?;
    let (_, now) = current(app, &item.hash).map_err(|error| describe(&error))?;
    let desired = aligned(wanted.clone(), &now);
    if desired != now {
        apply_state(app, &item.hash, &now, &desired).map_err(|error| describe(&error))?;
    }
    Ok(())
}

fn remove_here(app: &AppState, item: &PlanItem) -> Result<(), String> {
    let (id, now) = current(app, &item.hash).map_err(|error| describe(&error))?;
    if Some(&now) != item.local.state.as_ref() {
        return Err("the recording changed meanwhile".to_owned());
    }
    remove_recording(app, id).map_err(|error| describe(&error))?;
    app.hub.library_changed();
    Ok(())
}

fn remove_on_peer(link: &PeerLink, item: &PlanItem) -> Result<(), String> {
    link.delete(
        &item.hash,
        &SyncDeleteDto {
            expected: recording_state_to_dto(state_of(&item.remote)?),
        },
    )
    .map_err(text)
}

fn merge(app: &AppState, link: &PeerLink, item: &PlanItem, plan: &MergePlan) -> Result<(), String> {
    let local = state_of(&item.local)?;
    let remote = state_of(&item.remote)?;
    let (local_wanted, remote_wanted) = resulting_states(local, remote, plan);

    // Stem sets that are new or replaced travel first, as packages.
    let (mut to_peer, mut to_here) = (Vec::new(), Vec::new());
    for change in plan.changes() {
        if let Change::StemSet(source, Effect::Add { to, .. } | Effect::Update { to, .. }) = change
        {
            match to {
                Side::Remote => to_peer.push(source),
                Side::Local => to_here.push(source),
            }
        }
    }
    send_stem_sets(app, link, &item.hash, to_peer)?;
    fetch_stem_sets(app, link, &item.hash, to_here)?;

    let (_, local_now) = current(app, &item.hash).map_err(|error| describe(&error))?;
    let remote_now = peer_state(link, &item.hash)?.ok_or("the recording is gone from the peer")?;
    let local_desired = aligned(local_wanted, &local_now);
    let remote_desired = aligned(remote_wanted, &remote_now);
    if local_desired != local_now {
        apply_state(app, &item.hash, &local_now, &local_desired)
            .map_err(|error| describe(&error))?;
    }
    if remote_desired != remote_now {
        link.apply(
            &item.hash,
            &SyncApplyDto {
                expected: recording_state_to_dto(&remote_now),
                desired: recording_state_to_dto(&remote_desired),
            },
        )
        .map_err(text)?;
    }
    Ok(())
}

/// A sync that is being looked at or is running on this server: one at a time. The preview is
/// kept until it is run, so that conflicts can be decided in between.
#[derive(Default)]
pub struct SyncSession {
    inner: Mutex<SessionState>,
}

#[derive(Default)]
struct SessionState {
    preview: Option<Preview>,
    running: Option<Arc<RunControl>>,
    /// The peer of the kept preview, of the running sync, or of the last run.
    peer_id: Option<u64>,
    /// How the last run ended.
    last: Option<Result<Report, String>>,
}

/// What the interface shows of the session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionStatus {
    pub running: bool,
    pub progress: Progress,
    pub has_preview: bool,
    /// The peer the preview, the run or the last run is about.
    pub peer_id: Option<u64>,
    pub last: Option<Result<Report, String>>,
}

impl SyncSession {
    fn lock(&self) -> std::sync::MutexGuard<'_, SessionState> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Reads both libraries and keeps what a sync with the peer would do, replacing an earlier
    /// preview. Blocking.
    pub fn preview(&self, app: &AppState, peer_id: u64) -> Result<(), SyncError> {
        if self.lock().running.is_some() {
            return Err(SyncError::Busy);
        }
        let found = preview(app, peer_id)?;
        let mut state = self.lock();
        if state.running.is_some() {
            return Err(SyncError::Busy);
        }
        state.preview = Some(found);
        state.peer_id = Some(peer_id);
        state.last = None;
        Ok(())
    }

    /// Looks at the kept preview, or changes it (to decide conflicts).
    pub fn with_preview<R>(&self, work: impl FnOnce(&mut Preview) -> R) -> Option<R> {
        self.lock().preview.as_mut().map(work)
    }

    /// Runs the kept preview on a thread of its own.
    pub fn start(&self, app: &AppState) -> Result<(), SyncError> {
        let mut state = self.lock();
        if state.running.is_some() {
            return Err(SyncError::Busy);
        }
        let found = state.preview.take().ok_or(SyncError::NoPreview)?;
        let control = Arc::new(RunControl::default());
        state.running = Some(control.clone());
        state.peer_id = Some(found.peer_id);
        state.last = None;
        drop(state);
        let app = app.clone();
        let session = app.sync_session.clone();
        std::thread::spawn(move || {
            let outcome = run(&app, &found, &control).map_err(|error| error.to_string());
            let mut state = session.lock();
            state.running = None;
            state.last = Some(outcome);
        });
        Ok(())
    }

    /// Stops the running sync after the recording it is at.
    pub fn cancel(&self) {
        if let Some(control) = &self.lock().running {
            control.cancel();
        }
    }

    /// Lets go of everything about a peer that is removed; refused while it syncs.
    pub fn forget_peer(&self, peer_id: u64) -> Result<(), SyncError> {
        let mut state = self.lock();
        if state.peer_id != Some(peer_id) {
            return Ok(());
        }
        if state.running.is_some() {
            return Err(SyncError::Busy);
        }
        state.preview = None;
        state.peer_id = None;
        state.last = None;
        Ok(())
    }

    pub fn status(&self) -> SessionStatus {
        let state = self.lock();
        SessionStatus {
            running: state.running.is_some(),
            progress: state
                .running
                .as_ref()
                .map(|control| control.progress())
                .unwrap_or_default(),
            has_preview: state.preview.is_some(),
            peer_id: state.peer_id,
            last: state.last.clone(),
        }
    }
}
