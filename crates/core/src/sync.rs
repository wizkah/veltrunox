//! Merging two libraries (ADR-019): what a sync has to change on which side.
//!
//! Everything here is pure. A recording is known by the hash of its audio. Its state has a title,
//! playback settings (with the selected stem set and the mix), labels and regions by `uid`, and
//! a fingerprint per stem set. The merge compares the state of the local server, the state of
//! the peer and the state both had after the last sync (the base) and says per item what to
//! add, update or remove on a side, and where both sides changed the same item differently.
//!
//! Times come from each server's own clock; the offset between the clocks is measured by the
//! caller (`ClockOffset`). A time only ever chooses between two changed values.

use crate::bookmark::{BookmarkName, Uid};
use crate::playback::PlaybackSettings;
use crate::recording::RecordingTitle;
use crate::stems::StemSource;
use crate::units::{Millis, TimeRange};
use std::collections::{BTreeMap, BTreeSet};

/// One of the two servers of a sync: the one that runs it or the one it talks to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Local,
    Remote,
}

impl Side {
    pub fn other(self) -> Self {
        match self {
            Self::Local => Self::Remote,
            Self::Remote => Self::Local,
        }
    }
}

/// The difference between the clocks of the two servers, measured during a sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockOffset {
    remote_minus_local_ms: i64,
    uncertainty_ms: u64,
}

impl ClockOffset {
    /// Two changes closer in time than this are never told apart by their times.
    pub const MIN_UNCERTAINTY_MS: u64 = 2_000;
    /// An offset above this is reported as a warning.
    pub const LARGE_OFFSET_MS: u64 = 60_000;

    /// No difference known; used where both sides share a clock, as in tests.
    pub const SAME: Self = Self {
        remote_minus_local_ms: 0,
        uncertainty_ms: Self::MIN_UNCERTAINTY_MS,
    };

    /// From a request sent at `sent_ms` and answered at `received_ms` (local clock) with the
    /// peer's time `peer_ms`: the peer is taken to have read its clock in the middle of the
    /// round trip, and half of the round trip is the uncertainty.
    pub fn measure(sent_ms: u64, received_ms: u64, peer_ms: u64) -> Self {
        let round_trip = received_ms.saturating_sub(sent_ms);
        let midpoint = sent_ms.saturating_add(round_trip / 2);
        let difference = i128::from(peer_ms) - i128::from(midpoint);
        Self {
            remote_minus_local_ms: i64::try_from(difference).unwrap_or(if difference < 0 {
                i64::MIN
            } else {
                i64::MAX
            }),
            uncertainty_ms: (round_trip / 2).max(Self::MIN_UNCERTAINTY_MS),
        }
    }

    /// The peer's clock minus the local clock.
    pub fn offset_ms(&self) -> i64 {
        self.remote_minus_local_ms
    }

    pub fn uncertainty_ms(&self) -> u64 {
        self.uncertainty_ms
    }

    pub fn is_large(&self) -> bool {
        self.remote_minus_local_ms.unsigned_abs() > Self::LARGE_OFFSET_MS
    }

    /// A time of `side` on the local clock.
    fn in_local_time(&self, side: Side, ms: u64) -> i128 {
        match side {
            Side::Local => i128::from(ms),
            Side::Remote => i128::from(ms) - i128::from(self.remote_minus_local_ms),
        }
    }

    /// The side with the clearly later change; `None` if a time is unknown or the two lie
    /// within the uncertainty.
    fn newer(&self, local: Option<u64>, remote: Option<u64>) -> Option<Side> {
        let local = self.in_local_time(Side::Local, local?);
        let remote = self.in_local_time(Side::Remote, remote?);
        let gap = local - remote;
        if gap.unsigned_abs() <= u128::from(self.uncertainty_ms) {
            None
        } else if gap > 0 {
            Some(Side::Local)
        } else {
            Some(Side::Remote)
        }
    }
}

/// How a merge is to treat what it finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeContext {
    pub clock: ClockOffset,
    /// No sync with this peer has been completed before; nothing is removed then, unless the
    /// state after the last sync says so (it cannot).
    pub first_sync: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncLabel {
    pub name: BookmarkName,
    pub position: Millis,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncRegion {
    pub name: BookmarkName,
    pub range: TimeRange,
}

/// The settings that move with a recording: speed, tuning, key and the mix, and which stem set
/// is selected.
#[derive(Debug, Clone, PartialEq)]
pub struct SyncSettings {
    pub playback: PlaybackSettings,
    pub selected_stems: Option<StemSource>,
}

/// What a sync compares of one recording, without times.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordingState {
    pub title: RecordingTitle,
    pub settings: SyncSettings,
    pub labels: BTreeMap<Uid, SyncLabel>,
    pub regions: BTreeMap<Uid, SyncRegion>,
    /// The fingerprint of each stem set; sets of one source with different fingerprints differ.
    pub stem_sets: BTreeMap<StemSource, String>,
}

/// Server times (milliseconds since 1970) of changes and deletions of one recording. What is
/// missing is unknown: an item that never changed since the server began to track it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangeTimes {
    pub settings: Option<u64>,
    pub labels: BTreeMap<Uid, u64>,
    pub regions: BTreeMap<Uid, u64>,
    pub deleted_labels: BTreeMap<Uid, u64>,
    pub deleted_regions: BTreeMap<Uid, u64>,
    pub deleted_stem_sets: BTreeMap<StemSource, u64>,
}

/// One server's view of one recording: its state if it has the recording, else the time it
/// deleted it, if it did.
#[derive(Debug, Clone, PartialEq)]
pub struct SideRecording {
    pub state: Option<RecordingState>,
    pub times: ChangeTimes,
    pub deleted_ms: Option<u64>,
}

impl SideRecording {
    pub fn present(state: RecordingState, times: ChangeTimes) -> Self {
        Self {
            state: Some(state),
            times,
            deleted_ms: None,
        }
    }

    pub fn absent(deleted_ms: Option<u64>) -> Self {
        Self {
            state: None,
            times: ChangeTimes::default(),
            deleted_ms,
        }
    }
}

/// Both sides changed the same item to different values. The side with the clearly later change
/// is preselected; where the times cannot decide, nothing is, and a person has to choose.
#[derive(Debug, Clone, PartialEq)]
pub struct Conflict<T> {
    pub local: T,
    pub remote: T,
    pub preselected: Option<Side>,
    /// The side whose value wins; starts as the preselection.
    pub chosen: Option<Side>,
}

impl<T> Conflict<T> {
    fn new(local: T, remote: T, preselected: Option<Side>) -> Self {
        Self {
            local,
            remote,
            preselected,
            chosen: preselected,
        }
    }

    /// The value of `side` is to win.
    pub fn choose(&mut self, side: Side) {
        self.chosen = Some(side);
    }

    pub fn is_decided(&self) -> bool {
        self.chosen.is_some()
    }
}

/// A change to make on one side.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect<T> {
    /// The item is new to `to`.
    Add { to: Side, value: T },
    /// The item changed on the other side and `to` takes the value over.
    Update { to: Side, value: T },
    /// The other side deleted the item; `from` deletes it too.
    Remove { from: Side },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ItemAction<T> {
    Do(Effect<T>),
    Conflict(Conflict<T>),
}

impl<T: Clone> ItemAction<T> {
    /// What is to be done, now that conflicts may have been decided; `None` for a conflict
    /// that nobody decided.
    pub fn effect(&self) -> Option<Effect<T>> {
        match self {
            Self::Do(effect) => Some(effect.clone()),
            Self::Conflict(conflict) => match conflict.chosen? {
                Side::Local => Some(Effect::Update {
                    to: Side::Remote,
                    value: conflict.local.clone(),
                }),
                Side::Remote => Some(Effect::Update {
                    to: Side::Local,
                    value: conflict.remote.clone(),
                }),
            },
        }
    }

    fn conflict(&self) -> Option<&Conflict<T>> {
        match self {
            Self::Conflict(conflict) => Some(conflict),
            Self::Do(_) => None,
        }
    }
}

/// What to do with a stem set known to both sides: sets of one source that differ are left as
/// they are and reported.
#[derive(Debug, Clone, PartialEq)]
pub enum StemSetAction {
    Do(Effect<String>),
    Differs { local: String, remote: String },
}

/// The changes to a recording both sides have.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MergePlan {
    pub title: Option<ItemAction<RecordingTitle>>,
    pub settings: Option<ItemAction<SyncSettings>>,
    pub labels: Vec<(Uid, ItemAction<SyncLabel>)>,
    pub regions: Vec<(Uid, ItemAction<SyncRegion>)>,
    pub stem_sets: Vec<(StemSource, StemSetAction)>,
}

/// One change of a recording, as `MergePlan::changes` lists them.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Title(Effect<RecordingTitle>),
    Settings(Effect<SyncSettings>),
    Label(Uid, Effect<SyncLabel>),
    Region(Uid, Effect<SyncRegion>),
    StemSet(StemSource, Effect<String>),
}

impl MergePlan {
    pub fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.settings.is_none()
            && self.labels.is_empty()
            && self.regions.is_empty()
            && self.stem_sets.is_empty()
    }

    fn conflicts(&self) -> impl Iterator<Item = bool> + '_ {
        let title = self
            .title
            .iter()
            .filter_map(|a| a.conflict().map(Conflict::is_decided));
        let settings = self
            .settings
            .iter()
            .filter_map(|a| a.conflict().map(Conflict::is_decided));
        let labels = self
            .labels
            .iter()
            .filter_map(|(_, a)| a.conflict().map(Conflict::is_decided));
        let regions = self
            .regions
            .iter()
            .filter_map(|(_, a)| a.conflict().map(Conflict::is_decided));
        title.chain(settings).chain(labels).chain(regions)
    }

    pub fn conflict_count(&self) -> usize {
        self.conflicts().count()
    }

    /// Conflicts nobody has chosen a side for.
    pub fn undecided_count(&self) -> usize {
        self.conflicts().filter(|decided| !decided).count()
    }

    /// Every conflict, to choose a side for it.
    pub fn for_each_conflict(&mut self, mut visit: impl FnMut(ConflictRef<'_>)) {
        if let Some(ItemAction::Conflict(conflict)) = &mut self.title {
            visit(ConflictRef::Title(conflict));
        }
        if let Some(ItemAction::Conflict(conflict)) = &mut self.settings {
            visit(ConflictRef::Settings(conflict));
        }
        for (uid, action) in &mut self.labels {
            if let ItemAction::Conflict(conflict) = action {
                visit(ConflictRef::Label(uid, conflict));
            }
        }
        for (uid, action) in &mut self.regions {
            if let ItemAction::Conflict(conflict) = action {
                visit(ConflictRef::Region(uid, conflict));
            }
        }
    }

    /// The changes to make; conflicts nobody decided are left out.
    pub fn changes(&self) -> Vec<Change> {
        let mut changes = Vec::new();
        changes.extend(
            self.title
                .iter()
                .filter_map(|a| a.effect())
                .map(Change::Title),
        );
        changes.extend(
            self.settings
                .iter()
                .filter_map(|a| a.effect())
                .map(Change::Settings),
        );
        for (uid, action) in &self.labels {
            changes.extend(action.effect().map(|e| Change::Label(uid.clone(), e)));
        }
        for (uid, action) in &self.regions {
            changes.extend(action.effect().map(|e| Change::Region(uid.clone(), e)));
        }
        for (source, action) in &self.stem_sets {
            if let StemSetAction::Do(effect) = action {
                changes.push(Change::StemSet(source.clone(), effect.clone()));
            }
        }
        changes
    }
}

/// A conflict of a `MergePlan` with what it is about.
pub enum ConflictRef<'a> {
    Title(&'a mut Conflict<RecordingTitle>),
    Settings(&'a mut Conflict<SyncSettings>),
    Label(&'a Uid, &'a mut Conflict<SyncLabel>),
    Region(&'a Uid, &'a mut Conflict<SyncRegion>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum RecordingAction {
    /// The recording is missing on `on`; it is copied there from the other side.
    Create {
        on: Side,
    },
    /// The other side deleted the recording and it did not change here since.
    Remove {
        from: Side,
    },
    Merge(Box<MergePlan>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordingPlan {
    /// The hash of the audio.
    pub hash: String,
    pub action: RecordingAction,
}

/// What the plan of a library removes, to show before anything is written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Removals {
    /// Recordings that are removed from the local server.
    pub local: usize,
    pub remote: usize,
}

pub fn removals(plans: &[RecordingPlan]) -> Removals {
    let mut found = Removals::default();
    for plan in plans {
        match plan.action {
            RecordingAction::Remove { from: Side::Local } => found.local += 1,
            RecordingAction::Remove { from: Side::Remote } => found.remote += 1,
            _ => {}
        }
    }
    found
}

/// One side of an item in a merge: its value if it has it, the time of its last change, the time
/// of its deletion if it deleted it.
struct View<'a, T> {
    value: Option<&'a T>,
    changed: Option<u64>,
    deleted: Option<u64>,
}

fn merge_item<T: PartialEq + Clone>(
    base: Option<&T>,
    local: &View<'_, T>,
    remote: &View<'_, T>,
    context: &MergeContext,
) -> Option<ItemAction<T>> {
    let update = |to: Side, value: &T| {
        ItemAction::Do(Effect::Update {
            to,
            value: value.clone(),
        })
    };
    match (local.value, remote.value) {
        (None, None) => None,
        (Some(l), Some(r)) if l == r => None,
        (Some(l), Some(r)) => Some(match base {
            Some(b) if b == l => update(Side::Local, r),
            Some(b) if b == r => update(Side::Remote, l),
            _ => ItemAction::Conflict(Conflict::new(
                l.clone(),
                r.clone(),
                context.clock.newer(local.changed, remote.changed),
            )),
        }),
        (Some(value), None) => Some(one_sided(Side::Local, value, base, local, remote, context)),
        (None, Some(value)) => Some(one_sided(Side::Remote, value, base, remote, local, context)),
    }
}

/// An item that only `present` has. With a base it is a deletion of the other side if it did
/// not change here, and a change that cancels the deletion if it did. Without a base the item is
/// new, unless the other side has a tombstone for it, this is not the first sync and the item
/// has not changed here since the deletion.
fn one_sided<T: PartialEq + Clone>(
    present: Side,
    value: &T,
    base: Option<&T>,
    here: &View<'_, T>,
    there: &View<'_, T>,
    context: &MergeContext,
) -> ItemAction<T> {
    let removed_there = match base {
        Some(base) => base == value,
        None => {
            !context.first_sync
                && there
                    .deleted
                    .is_some_and(|deleted| untouched_since(here.changed, present, deleted, context))
        }
    };
    if removed_there {
        ItemAction::Do(Effect::Remove { from: present })
    } else {
        ItemAction::Do(Effect::Add {
            to: present.other(),
            value: value.clone(),
        })
    }
}

/// Whether a change at `changed` on `side` is not later than a deletion at `deleted` on the
/// other side. A change of unknown time counts as old.
fn untouched_since(changed: Option<u64>, side: Side, deleted: u64, context: &MergeContext) -> bool {
    changed.is_none_or(|changed| {
        context.clock.in_local_time(side, changed)
            <= context.clock.in_local_time(side.other(), deleted)
    })
}

/// The values, change times and deletion times of one kind of item on one side.
struct Items<'a, K, T> {
    values: &'a BTreeMap<K, T>,
    changed: &'a BTreeMap<K, u64>,
    deleted: &'a BTreeMap<K, u64>,
}

impl<'a, K: Ord, T> Items<'a, K, T> {
    fn view(&self, key: &K) -> View<'a, T> {
        View {
            value: self.values.get(key),
            changed: self.changed.get(key).copied(),
            deleted: self.deleted.get(key).copied(),
        }
    }
}

fn merge_items<K: Ord + Clone, T: PartialEq + Clone>(
    base: Option<&BTreeMap<K, T>>,
    local: &Items<'_, K, T>,
    remote: &Items<'_, K, T>,
    context: &MergeContext,
) -> Vec<(K, ItemAction<T>)> {
    let keys: BTreeSet<&K> = local
        .values
        .keys()
        .chain(remote.values.keys())
        .chain(base.into_iter().flat_map(BTreeMap::keys))
        .collect();
    keys.into_iter()
        .filter_map(|key| {
            let action = merge_item(
                base.and_then(|base| base.get(key)),
                &local.view(key),
                &remote.view(key),
                context,
            )?;
            Some((key.clone(), action))
        })
        .collect()
}

/// A value one side has, with the time it last changed.
fn present<T>(value: &T, changed: Option<u64>) -> View<'_, T> {
    View {
        value: Some(value),
        changed,
        deleted: None,
    }
}

fn merge_states(
    base: Option<&RecordingState>,
    local: (&RecordingState, &ChangeTimes),
    remote: (&RecordingState, &ChangeTimes),
    context: &MergeContext,
) -> MergePlan {
    let (local_state, local_times) = local;
    let (remote_state, remote_times) = remote;
    let none = BTreeMap::new();
    MergePlan {
        // A title has no change time, so two different titles are never decided by time.
        title: merge_item(
            base.map(|b| &b.title),
            &present(&local_state.title, None),
            &present(&remote_state.title, None),
            context,
        ),
        settings: merge_item(
            base.map(|b| &b.settings),
            &present(&local_state.settings, local_times.settings),
            &present(&remote_state.settings, remote_times.settings),
            context,
        ),
        labels: merge_items(
            base.map(|b| &b.labels),
            &Items {
                values: &local_state.labels,
                changed: &local_times.labels,
                deleted: &local_times.deleted_labels,
            },
            &Items {
                values: &remote_state.labels,
                changed: &remote_times.labels,
                deleted: &remote_times.deleted_labels,
            },
            context,
        ),
        regions: merge_items(
            base.map(|b| &b.regions),
            &Items {
                values: &local_state.regions,
                changed: &local_times.regions,
                deleted: &local_times.deleted_regions,
            },
            &Items {
                values: &remote_state.regions,
                changed: &remote_times.regions,
                deleted: &remote_times.deleted_regions,
            },
            context,
        ),
        stem_sets: merge_items(
            base.map(|b| &b.stem_sets),
            &Items {
                values: &local_state.stem_sets,
                changed: &none,
                deleted: &local_times.deleted_stem_sets,
            },
            &Items {
                values: &remote_state.stem_sets,
                changed: &none,
                deleted: &remote_times.deleted_stem_sets,
            },
            context,
        )
        .into_iter()
        .map(|(source, action)| {
            let action = match action {
                ItemAction::Do(effect) => StemSetAction::Do(effect),
                ItemAction::Conflict(conflict) => StemSetAction::Differs {
                    local: conflict.local,
                    remote: conflict.remote,
                },
            };
            (source, action)
        })
        .collect(),
    }
}

/// Whether nothing of a recording changed on its side after a deletion at `deleted` on the
/// other side. What has no time counts as old.
fn recording_untouched_since(
    times: &ChangeTimes,
    side: Side,
    deleted: u64,
    context: &MergeContext,
) -> bool {
    let all = times
        .settings
        .iter()
        .chain(times.labels.values())
        .chain(times.regions.values());
    all.into_iter()
        .all(|&changed| untouched_since(Some(changed), side, deleted, context))
}

/// A recording only `present` has: the other side deleted it, or never had it.
fn merge_one_sided_recording(
    present: Side,
    here: &SideRecording,
    there: &SideRecording,
    base: Option<&RecordingState>,
    context: &MergeContext,
) -> Option<RecordingAction> {
    let state = here.state.as_ref()?;
    let removed_there = match base {
        Some(base) => base == state,
        None => {
            !context.first_sync
                && there.deleted_ms.is_some_and(|deleted| {
                    recording_untouched_since(&here.times, present, deleted, context)
                })
        }
    };
    Some(if removed_there {
        RecordingAction::Remove { from: present }
    } else {
        RecordingAction::Create {
            on: present.other(),
        }
    })
}

/// What to do with one recording; `None` if both sides agree.
pub fn plan_recording(
    base: Option<&RecordingState>,
    local: &SideRecording,
    remote: &SideRecording,
    context: &MergeContext,
) -> Option<RecordingAction> {
    match (&local.state, &remote.state) {
        (None, None) => None,
        (Some(l), Some(r)) => {
            let plan = merge_states(base, (l, &local.times), (r, &remote.times), context);
            (!plan.is_empty()).then(|| RecordingAction::Merge(Box::new(plan)))
        }
        (Some(_), None) => merge_one_sided_recording(Side::Local, local, remote, base, context),
        (None, Some(_)) => merge_one_sided_recording(Side::Remote, remote, local, base, context),
    }
}

/// The states of the two sides once the decided changes of `plan` are made. A stem set that is
/// added or replaced counts with the fingerprint it will have; the packages themselves are
/// transferred by the caller. A side whose selected stem set is gone selects another, or none.
pub fn resulting_states(
    local: &RecordingState,
    remote: &RecordingState,
    plan: &MergePlan,
) -> (RecordingState, RecordingState) {
    let mut local_after = local.clone();
    let mut remote_after = remote.clone();
    fn state_of<'a>(
        to: Side,
        local: &'a mut RecordingState,
        remote: &'a mut RecordingState,
    ) -> &'a mut RecordingState {
        match to {
            Side::Local => local,
            Side::Remote => remote,
        }
    }
    fn set<K: Ord, T>(map: &mut BTreeMap<K, T>, key: K, effect: Effect<T>) {
        match effect {
            Effect::Add { value, .. } | Effect::Update { value, .. } => {
                map.insert(key, value);
            }
            Effect::Remove { .. } => {
                map.remove(&key);
            }
        }
    }
    for change in plan.changes() {
        match change {
            Change::Title(effect) => {
                if let Effect::Add { to, value } | Effect::Update { to, value } = effect {
                    state_of(to, &mut local_after, &mut remote_after).title = value;
                }
            }
            Change::Settings(effect) => {
                if let Effect::Add { to, value } | Effect::Update { to, value } = effect {
                    state_of(to, &mut local_after, &mut remote_after).settings = value;
                }
            }
            Change::Label(uid, effect) => {
                let side = effect_side(&effect);
                set(
                    &mut state_of(side, &mut local_after, &mut remote_after).labels,
                    uid,
                    effect,
                );
            }
            Change::Region(uid, effect) => {
                let side = effect_side(&effect);
                set(
                    &mut state_of(side, &mut local_after, &mut remote_after).regions,
                    uid,
                    effect,
                );
            }
            Change::StemSet(source, effect) => {
                let side = effect_side(&effect);
                set(
                    &mut state_of(side, &mut local_after, &mut remote_after).stem_sets,
                    source,
                    effect,
                );
            }
        }
    }
    fix_selection(&mut local_after, local);
    fix_selection(&mut remote_after, remote);
    (local_after, remote_after)
}

/// The state both sides agree on after a sync, to be kept as its base. What the two sides have
/// in common is taken as it is. What still differs (a conflict nobody decided, a stem set that
/// differs, a change that could not be made) keeps what the earlier base said, or is left out,
/// so that the next merge finds it again. Without an earlier base and with a difference in the
/// title or the settings, there is no base to keep.
pub fn agreed_state(
    before: Option<&RecordingState>,
    local: &RecordingState,
    remote: &RecordingState,
) -> Option<RecordingState> {
    if local == remote {
        return Some(local.clone());
    }
    fn items<K: Ord + Clone, T: PartialEq + Clone>(
        before: Option<&BTreeMap<K, T>>,
        local: &BTreeMap<K, T>,
        remote: &BTreeMap<K, T>,
    ) -> BTreeMap<K, T> {
        let keys: BTreeSet<&K> = local
            .keys()
            .chain(remote.keys())
            .chain(before.into_iter().flat_map(BTreeMap::keys))
            .collect();
        keys.into_iter()
            .filter_map(|key| {
                let agreed = match (local.get(key), remote.get(key)) {
                    (Some(l), Some(r)) if l == r => Some(l),
                    _ => before.and_then(|before| before.get(key)),
                };
                agreed.map(|value| (key.clone(), value.clone()))
            })
            .collect()
    }
    let title = if local.title == remote.title {
        local.title.clone()
    } else {
        before?.title.clone()
    };
    let settings = if local.settings == remote.settings {
        local.settings.clone()
    } else {
        before?.settings.clone()
    };
    Some(RecordingState {
        title,
        settings,
        labels: items(before.map(|b| &b.labels), &local.labels, &remote.labels),
        regions: items(before.map(|b| &b.regions), &local.regions, &remote.regions),
        stem_sets: items(
            before.map(|b| &b.stem_sets),
            &local.stem_sets,
            &remote.stem_sets,
        ),
    })
}

/// The side an effect changes.
fn effect_side<T>(effect: &Effect<T>) -> Side {
    match effect {
        Effect::Add { to, .. } | Effect::Update { to, .. } => *to,
        Effect::Remove { from } => *from,
    }
}

/// With stem sets, one of them is selected: the one the state names, else the one the side had,
/// else the first. Without any, none is.
pub fn fix_selection(state: &mut RecordingState, before: &RecordingState) {
    let valid = |source: &Option<StemSource>| {
        source
            .as_ref()
            .is_some_and(|source| state.stem_sets.contains_key(source))
    };
    if state.stem_sets.is_empty() {
        state.settings.selected_stems = None;
    } else if !valid(&state.settings.selected_stems) {
        state.settings.selected_stems = if valid(&before.settings.selected_stems) {
            before.settings.selected_stems.clone()
        } else {
            state.stem_sets.keys().next().cloned()
        };
    }
}

/// The plan for every recording either side has or had, in the order of their hashes;
/// recordings that need nothing are left out.
pub fn plan_library(
    base: &BTreeMap<String, RecordingState>,
    local: &BTreeMap<String, SideRecording>,
    remote: &BTreeMap<String, SideRecording>,
    context: &MergeContext,
) -> Vec<RecordingPlan> {
    let absent = SideRecording::absent(None);
    let hashes: BTreeSet<&String> = base
        .keys()
        .chain(local.keys())
        .chain(remote.keys())
        .collect();
    hashes
        .into_iter()
        .filter_map(|hash| {
            let action = plan_recording(
                base.get(hash),
                local.get(hash).unwrap_or(&absent),
                remote.get(hash).unwrap_or(&absent),
                context,
            )?;
            Some(RecordingPlan {
                hash: hash.clone(),
                action,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::{Speed, TuningHz};

    fn uid(text: &str) -> Uid {
        Uid::new(text).unwrap()
    }

    fn label(name: &str, at: u64) -> SyncLabel {
        SyncLabel {
            name: BookmarkName::new(name).unwrap(),
            position: Millis::new(at),
        }
    }

    fn region(name: &str, start: u64, end: u64) -> SyncRegion {
        SyncRegion {
            name: BookmarkName::new(name).unwrap(),
            range: TimeRange::new(Millis::new(start), Millis::new(end)).unwrap(),
        }
    }

    fn state() -> RecordingState {
        RecordingState {
            title: RecordingTitle::new("Song").unwrap(),
            settings: SyncSettings {
                playback: PlaybackSettings::default(),
                selected_stems: None,
            },
            labels: BTreeMap::new(),
            regions: BTreeMap::new(),
            stem_sets: BTreeMap::new(),
        }
    }

    fn with_label(mut state: RecordingState, key: &str, value: SyncLabel) -> RecordingState {
        state.labels.insert(uid(key), value);
        state
    }

    fn slower(mut state: RecordingState, speed: f64) -> RecordingState {
        state.settings.playback.speed = Speed::new(speed).unwrap();
        state
    }

    fn side(state: RecordingState) -> SideRecording {
        SideRecording::present(state, ChangeTimes::default())
    }

    fn side_at(state: RecordingState, times: ChangeTimes) -> SideRecording {
        SideRecording::present(state, times)
    }

    fn context() -> MergeContext {
        MergeContext {
            clock: ClockOffset::SAME,
            first_sync: false,
        }
    }

    fn merge(
        base: Option<&RecordingState>,
        local: &SideRecording,
        remote: &SideRecording,
    ) -> Option<RecordingAction> {
        plan_recording(base, local, remote, &context())
    }

    fn plan(action: Option<RecordingAction>) -> MergePlan {
        match action {
            Some(RecordingAction::Merge(plan)) => *plan,
            other => panic!("a merge was expected, got {other:?}"),
        }
    }

    #[test]
    fn equal_sides_need_nothing() {
        let s = with_label(state(), "a", label("A", 1));
        assert_eq!(merge(Some(&s), &side(s.clone()), &side(s.clone())), None);
        assert_eq!(merge(None, &side(s.clone()), &side(s)), None);
        let gone = SideRecording::absent(None);
        assert_eq!(merge(None, &gone, &gone), None);
    }

    #[test]
    fn a_label_new_on_one_side_goes_to_the_other() {
        let base = state();
        let local = with_label(base.clone(), "a", label("A", 1));
        let found = plan(merge(Some(&base), &side(local), &side(base.clone())));
        assert_eq!(
            found.labels,
            vec![(
                uid("a"),
                ItemAction::Do(Effect::Add {
                    to: Side::Remote,
                    value: label("A", 1)
                })
            )]
        );
        let remote = with_label(base.clone(), "b", label("B", 2));
        let found = plan(merge(Some(&base), &side(base.clone()), &side(remote)));
        assert!(matches!(
            found.labels[0].1,
            ItemAction::Do(Effect::Add {
                to: Side::Local,
                ..
            })
        ));
    }

    #[test]
    fn a_change_on_one_side_is_taken_over_by_the_other() {
        let base = with_label(state(), "a", label("A", 1));
        let local = with_label(base.clone(), "a", label("A", 5));
        let found = plan(merge(Some(&base), &side(local), &side(base.clone())));
        assert_eq!(
            found.labels[0].1,
            ItemAction::Do(Effect::Update {
                to: Side::Remote,
                value: label("A", 5)
            })
        );
        let remote = with_label(base.clone(), "a", label("A", 9));
        let found = plan(merge(Some(&base), &side(base.clone()), &side(remote)));
        assert_eq!(
            found.labels[0].1,
            ItemAction::Do(Effect::Update {
                to: Side::Local,
                value: label("A", 9)
            })
        );
    }

    #[test]
    fn the_same_change_on_both_sides_needs_nothing() {
        let base = with_label(state(), "a", label("A", 1));
        let both = with_label(base.clone(), "a", label("A", 5));
        assert_eq!(merge(Some(&base), &side(both.clone()), &side(both)), None);
    }

    #[test]
    fn a_label_the_other_side_deleted_is_removed_when_it_did_not_change() {
        let base = with_label(state(), "a", label("A", 1));
        let found = plan(merge(Some(&base), &side(base.clone()), &side(state())));
        assert_eq!(
            found.labels[0].1,
            ItemAction::Do(Effect::Remove { from: Side::Local })
        );
        let found = plan(merge(Some(&base), &side(state()), &side(base.clone())));
        assert_eq!(
            found.labels[0].1,
            ItemAction::Do(Effect::Remove { from: Side::Remote })
        );
    }

    #[test]
    fn a_change_cancels_a_deletion_on_the_other_side() {
        let base = with_label(state(), "a", label("A", 1));
        let changed = with_label(base.clone(), "a", label("A", 7));
        let found = plan(merge(Some(&base), &side(changed), &side(state())));
        assert_eq!(
            found.labels[0].1,
            ItemAction::Do(Effect::Add {
                to: Side::Remote,
                value: label("A", 7)
            })
        );
    }

    #[test]
    fn both_sides_deleting_a_label_needs_nothing() {
        let base = with_label(state(), "a", label("A", 1));
        assert_eq!(merge(Some(&base), &side(state()), &side(state())), None);
    }

    #[test]
    fn two_different_changes_are_a_conflict_that_the_later_time_preselects() {
        let base = with_label(state(), "a", label("A", 1));
        let local = with_label(base.clone(), "a", label("A", 5));
        let remote = with_label(base.clone(), "a", label("A", 9));
        let times = |ms| ChangeTimes {
            labels: BTreeMap::from([(uid("a"), ms)]),
            ..ChangeTimes::default()
        };
        let found = plan(merge(
            Some(&base),
            &side_at(local.clone(), times(100_000)),
            &side_at(remote.clone(), times(200_000)),
        ));
        let ItemAction::Conflict(conflict) = &found.labels[0].1 else {
            panic!("a conflict was expected");
        };
        assert_eq!(conflict.preselected, Some(Side::Remote));
        assert_eq!(conflict.chosen, Some(Side::Remote));
        assert_eq!(found.undecided_count(), 0);
        assert_eq!(
            found.changes(),
            vec![Change::Label(
                uid("a"),
                Effect::Update {
                    to: Side::Local,
                    value: label("A", 9)
                }
            )]
        );

        let found = plan(merge(
            Some(&base),
            &side_at(local, times(300_000)),
            &side_at(remote, times(200_000)),
        ));
        let ItemAction::Conflict(conflict) = &found.labels[0].1 else {
            panic!("a conflict was expected");
        };
        assert_eq!(conflict.preselected, Some(Side::Local));
    }

    #[test]
    fn a_conflict_the_times_cannot_decide_has_no_preselection_until_it_is_chosen() {
        let base = with_label(state(), "a", label("A", 1));
        let local = with_label(base.clone(), "a", label("A", 5));
        let remote = with_label(base.clone(), "a", label("A", 9));
        let times = |ms| ChangeTimes {
            labels: BTreeMap::from([(uid("a"), ms)]),
            ..ChangeTimes::default()
        };
        // Within the uncertainty of the clocks.
        let mut found = plan(merge(
            Some(&base),
            &side_at(local.clone(), times(100_000)),
            &side_at(remote.clone(), times(101_500)),
        ));
        assert_eq!(found.conflict_count(), 1);
        assert_eq!(found.undecided_count(), 1);
        assert!(found.changes().is_empty());
        // Without a time on one side.
        let unknown = plan(merge(
            Some(&base),
            &side_at(local, times(100_000)),
            &side(remote),
        ));
        assert_eq!(unknown.undecided_count(), 1);

        found.for_each_conflict(|conflict| match conflict {
            ConflictRef::Label(key, conflict) => {
                assert_eq!(key, &uid("a"));
                conflict.choose(Side::Local);
            }
            _ => panic!("a label conflict was expected"),
        });
        assert_eq!(found.undecided_count(), 0);
        assert_eq!(
            found.changes(),
            vec![Change::Label(
                uid("a"),
                Effect::Update {
                    to: Side::Remote,
                    value: label("A", 5)
                }
            )]
        );
    }

    #[test]
    fn the_clock_offset_moves_the_times_of_the_peer() {
        // The peer's clock is one hour ahead: its 3 700 000 is our 100 000.
        let clock = ClockOffset::measure(1_000, 1_000, 1_000 + 3_600_000);
        assert_eq!(clock.offset_ms(), 3_600_000);
        assert!(clock.is_large());
        let context = MergeContext {
            clock,
            first_sync: false,
        };
        let base = with_label(state(), "a", label("A", 1));
        let local = with_label(base.clone(), "a", label("A", 5));
        let remote = with_label(base.clone(), "a", label("A", 9));
        let times = |ms| ChangeTimes {
            labels: BTreeMap::from([(uid("a"), ms)]),
            ..ChangeTimes::default()
        };
        let found = plan(plan_recording(
            Some(&base),
            &side_at(local, times(500_000)),
            &side_at(remote, times(3_700_000)),
            &context,
        ));
        let ItemAction::Conflict(conflict) = &found.labels[0].1 else {
            panic!("a conflict was expected");
        };
        // Taken raw, the peer's change looks far later; corrected, ours is later.
        assert_eq!(conflict.preselected, Some(Side::Local));
    }

    #[test]
    fn a_measured_offset_comes_from_the_middle_of_the_round_trip() {
        let clock = ClockOffset::measure(10_000, 10_400, 25_200);
        assert_eq!(clock.offset_ms(), 15_000);
        assert_eq!(clock.uncertainty_ms(), ClockOffset::MIN_UNCERTAINTY_MS);
        let slow = ClockOffset::measure(0, 10_000, 5_000);
        assert_eq!(slow.uncertainty_ms(), 5_000);
        assert!(!slow.is_large());
        assert_eq!(ClockOffset::measure(0, 0, 0), ClockOffset::SAME);
    }

    #[test]
    fn two_different_titles_are_a_conflict_without_a_preselection() {
        let base = state();
        let mut local = base.clone();
        local.title = RecordingTitle::new("Local name").unwrap();
        let mut remote = base.clone();
        remote.title = RecordingTitle::new("Remote name").unwrap();
        let found = plan(merge(Some(&base), &side(local), &side(remote)));
        assert_eq!(found.undecided_count(), 1);
        assert!(matches!(found.title, Some(ItemAction::Conflict(_))));
    }

    #[test]
    fn settings_merge_as_a_whole_and_follow_the_later_change() {
        let base = state();
        let local = slower(base.clone(), 0.8);
        let remote = slower(base.clone(), 0.6);
        let found = plan(merge(
            Some(&base),
            &side(local.clone()),
            &side(base.clone()),
        ));
        assert_eq!(
            found.settings,
            Some(ItemAction::Do(Effect::Update {
                to: Side::Remote,
                value: local.settings.clone()
            }))
        );
        let times = |ms| ChangeTimes {
            settings: Some(ms),
            ..ChangeTimes::default()
        };
        let found = plan(merge(
            Some(&base),
            &side_at(local, times(50_000)),
            &side_at(remote, times(90_000)),
        ));
        let Some(ItemAction::Conflict(conflict)) = found.settings else {
            panic!("a conflict was expected");
        };
        assert_eq!(conflict.preselected, Some(Side::Remote));
    }

    #[test]
    fn the_selected_stem_set_and_the_mix_are_settings() {
        let base = state();
        let mut local = base.clone();
        local.settings.selected_stems = Some(StemSource::new("demucs").unwrap());
        let found = plan(merge(
            Some(&base),
            &side(local.clone()),
            &side(base.clone()),
        ));
        assert_eq!(
            found.settings,
            Some(ItemAction::Do(Effect::Update {
                to: Side::Remote,
                value: local.settings
            }))
        );
    }

    #[test]
    fn stem_sets_are_added_removed_and_left_alone_when_they_differ() {
        let demucs = StemSource::new("demucs").unwrap();
        let roformer = StemSource::new("bs4").unwrap();
        let mut base = state();
        base.stem_sets.insert(demucs.clone(), "d1".into());
        let mut local = base.clone();
        local.stem_sets.insert(roformer.clone(), "r1".into());
        local.stem_sets.remove(&demucs);
        let found = plan(merge(Some(&base), &side(local), &side(base.clone())));
        let by_source: BTreeMap<_, _> = found.stem_sets.into_iter().collect();
        assert_eq!(
            by_source[&roformer],
            StemSetAction::Do(Effect::Add {
                to: Side::Remote,
                value: "r1".into()
            })
        );
        assert_eq!(
            by_source[&demucs],
            StemSetAction::Do(Effect::Remove { from: Side::Remote })
        );

        let mut left = base.clone();
        left.stem_sets.insert(demucs.clone(), "d-local".into());
        let mut right = base.clone();
        right.stem_sets.insert(demucs.clone(), "d-remote".into());
        let found = plan(merge(Some(&base), &side(left), &side(right)));
        assert_eq!(
            found.stem_sets,
            vec![(
                demucs,
                StemSetAction::Differs {
                    local: "d-local".into(),
                    remote: "d-remote".into()
                }
            )]
        );
        assert_eq!(found.conflict_count(), 0, "differing sets are no conflicts");
        assert!(found.changes().is_empty());
    }

    #[test]
    fn the_first_sync_adds_and_conflicts_but_removes_nothing() {
        let context = MergeContext {
            clock: ClockOffset::SAME,
            first_sync: true,
        };
        let local = with_label(state(), "a", label("A", 1));
        let mut remote = with_label(state(), "b", label("B", 2));
        // The peer even has a tombstone for the label of the local side.
        remote.title = RecordingTitle::new("Song").unwrap();
        let mut times = ChangeTimes::default();
        times.deleted_labels.insert(uid("a"), 5_000);
        let found = plan(plan_recording(
            None,
            &side(local),
            &side_at(remote, times),
            &context,
        ));
        assert_eq!(found.labels.len(), 2);
        assert!(
            found
                .labels
                .iter()
                .all(|(_, action)| matches!(action, ItemAction::Do(Effect::Add { .. })))
        );
    }

    #[test]
    fn without_a_base_a_tombstone_removes_what_did_not_change_after_it() {
        let local = with_label(state(), "a", label("A", 1));
        let mut deleted = ChangeTimes::default();
        deleted.deleted_labels.insert(uid("a"), 50_000);

        // Never changed (no time): older than the deletion.
        let found = plan(merge(
            None,
            &side(local.clone()),
            &side_at(state(), deleted.clone()),
        ));
        assert_eq!(
            found.labels[0].1,
            ItemAction::Do(Effect::Remove { from: Side::Local })
        );

        // Changed before the deletion: removed. Changed after it: kept, and added back.
        let changed_at = |ms| ChangeTimes {
            labels: BTreeMap::from([(uid("a"), ms)]),
            ..ChangeTimes::default()
        };
        let before = plan(merge(
            None,
            &side_at(local.clone(), changed_at(40_000)),
            &side_at(state(), deleted.clone()),
        ));
        assert!(matches!(
            before.labels[0].1,
            ItemAction::Do(Effect::Remove { from: Side::Local })
        ));
        let after = plan(merge(
            None,
            &side_at(local, changed_at(60_000)),
            &side_at(state(), deleted),
        ));
        assert!(matches!(
            after.labels[0].1,
            ItemAction::Do(Effect::Add {
                to: Side::Remote,
                ..
            })
        ));
    }

    #[test]
    fn a_recording_new_on_one_side_is_created_on_the_other() {
        let local = side(state());
        let none = SideRecording::absent(None);
        assert_eq!(
            merge(None, &local, &none),
            Some(RecordingAction::Create { on: Side::Remote })
        );
        assert_eq!(
            merge(None, &none, &local),
            Some(RecordingAction::Create { on: Side::Local })
        );
    }

    #[test]
    fn a_recording_the_other_side_deleted_is_removed_if_it_did_not_change() {
        let base = with_label(state(), "a", label("A", 1));
        let none = SideRecording::absent(Some(9_000));
        assert_eq!(
            merge(Some(&base), &side(base.clone()), &none),
            Some(RecordingAction::Remove { from: Side::Local })
        );
        assert_eq!(
            merge(Some(&base), &none, &side(base.clone())),
            Some(RecordingAction::Remove { from: Side::Remote })
        );
    }

    #[test]
    fn a_recording_that_changed_after_its_deletion_comes_back() {
        let base = state();
        let edited = with_label(base.clone(), "a", label("A", 1));
        let none = SideRecording::absent(Some(9_000));
        assert_eq!(
            merge(Some(&base), &side(edited), &none),
            Some(RecordingAction::Create { on: Side::Remote })
        );
    }

    #[test]
    fn a_recording_deleted_everywhere_needs_nothing() {
        let gone = SideRecording::absent(Some(1));
        assert_eq!(merge(Some(&state()), &gone, &gone), None);
    }

    #[test]
    fn without_a_base_a_recording_tombstone_decides_like_a_label_tombstone() {
        let local = side(state());
        let deleted_later = SideRecording::absent(Some(70_000));
        assert_eq!(
            merge(None, &local, &deleted_later),
            Some(RecordingAction::Remove { from: Side::Local })
        );
        // Settings changed after the deletion: the recording stays.
        let touched = side_at(
            slower(state(), 0.7),
            ChangeTimes {
                settings: Some(80_000),
                ..ChangeTimes::default()
            },
        );
        assert_eq!(
            merge(None, &touched, &deleted_later),
            Some(RecordingAction::Create { on: Side::Remote })
        );
        // The first sync never removes.
        let first = MergeContext {
            clock: ClockOffset::SAME,
            first_sync: true,
        };
        assert_eq!(
            plan_recording(None, &local, &deleted_later, &first),
            Some(RecordingAction::Create { on: Side::Remote })
        );
    }

    #[test]
    fn a_library_plan_lists_only_what_needs_work_and_counts_removals() {
        let base_state = with_label(state(), "a", label("A", 1));
        let base = BTreeMap::from([
            ("gone-remote".to_owned(), base_state.clone()),
            ("gone-local".to_owned(), base_state.clone()),
            ("same".to_owned(), base_state.clone()),
        ]);
        let local = BTreeMap::from([
            ("gone-remote".to_owned(), side(base_state.clone())),
            ("same".to_owned(), side(base_state.clone())),
            ("only-local".to_owned(), side(state())),
        ]);
        let remote = BTreeMap::from([
            ("gone-local".to_owned(), side(base_state.clone())),
            ("same".to_owned(), side(base_state)),
            ("only-remote".to_owned(), side(state())),
        ]);
        let plans = plan_library(&base, &local, &remote, &context());
        let hashes: Vec<_> = plans.iter().map(|plan| plan.hash.as_str()).collect();
        assert_eq!(
            hashes,
            ["gone-local", "gone-remote", "only-local", "only-remote"]
        );
        assert_eq!(
            removals(&plans),
            Removals {
                local: 1,
                remote: 1
            }
        );
    }

    #[test]
    fn removals_are_counted_per_side() {
        let plans = vec![
            RecordingPlan {
                hash: "a".into(),
                action: RecordingAction::Remove { from: Side::Local },
            },
            RecordingPlan {
                hash: "b".into(),
                action: RecordingAction::Remove { from: Side::Remote },
            },
            RecordingPlan {
                hash: "c".into(),
                action: RecordingAction::Remove { from: Side::Remote },
            },
            RecordingPlan {
                hash: "d".into(),
                action: RecordingAction::Create { on: Side::Local },
            },
        ];
        assert_eq!(
            removals(&plans),
            Removals {
                local: 1,
                remote: 2
            }
        );
    }

    #[test]
    fn regions_merge_like_labels() {
        let mut base = state();
        base.regions.insert(uid("r"), region("Chorus", 10, 20));
        let mut local = base.clone();
        local.regions.insert(uid("r"), region("Chorus", 10, 25));
        local.regions.insert(uid("s"), region("Bridge", 30, 40));
        let mut remote = base.clone();
        remote.regions.remove(&uid("r"));
        let found = plan(merge(Some(&base), &side(local), &side(remote)));
        let by_uid: BTreeMap<_, _> = found.regions.into_iter().collect();
        // Changed here and deleted there: the change cancels the deletion.
        assert_eq!(
            by_uid[&uid("r")],
            ItemAction::Do(Effect::Add {
                to: Side::Remote,
                value: region("Chorus", 10, 25)
            })
        );
        assert_eq!(
            by_uid[&uid("s")],
            ItemAction::Do(Effect::Add {
                to: Side::Remote,
                value: region("Bridge", 30, 40)
            })
        );
    }

    #[test]
    fn a_tuning_change_is_a_settings_change_too() {
        let base = state();
        let mut local = base.clone();
        local.settings.playback.tuning = TuningHz::new(432.0).unwrap();
        let found = plan(merge(Some(&base), &side(local), &side(base.clone())));
        assert!(matches!(
            found.settings,
            Some(ItemAction::Do(Effect::Update {
                to: Side::Remote,
                ..
            }))
        ));
    }
}

#[cfg(test)]
mod resulting_tests {
    use super::*;
    use crate::units::Speed;

    fn uid(text: &str) -> Uid {
        Uid::new(text).unwrap()
    }

    fn state() -> RecordingState {
        RecordingState {
            title: RecordingTitle::new("Song").unwrap(),
            settings: SyncSettings {
                playback: PlaybackSettings::default(),
                selected_stems: None,
            },
            labels: BTreeMap::new(),
            regions: BTreeMap::new(),
            stem_sets: BTreeMap::new(),
        }
    }

    fn label(name: &str, at: u64) -> SyncLabel {
        SyncLabel {
            name: BookmarkName::new(name).unwrap(),
            position: Millis::new(at),
        }
    }

    fn side(state: &RecordingState) -> SideRecording {
        SideRecording::present(state.clone(), ChangeTimes::default())
    }

    fn plan_of(
        base: Option<&RecordingState>,
        local: &RecordingState,
        remote: &RecordingState,
    ) -> MergePlan {
        let context = MergeContext {
            clock: ClockOffset::SAME,
            first_sync: false,
        };
        match plan_recording(base, &side(local), &side(remote), &context) {
            Some(RecordingAction::Merge(plan)) => *plan,
            other => panic!("a merge was expected, got {other:?}"),
        }
    }

    #[test]
    fn both_sides_end_up_the_same_after_a_merge() {
        let mut base = state();
        base.labels.insert(uid("old"), label("Old", 1));
        base.labels.insert(uid("gone"), label("Gone", 2));

        let mut local = base.clone();
        local.labels.insert(uid("new-local"), label("Mine", 5));
        local.labels.remove(&uid("gone"));
        local.title = RecordingTitle::new("Renamed").unwrap();

        let mut remote = base.clone();
        remote.labels.insert(uid("new-remote"), label("Yours", 6));
        remote.settings.playback.speed = Speed::new(0.7).unwrap();

        let plan = plan_of(Some(&base), &local, &remote);
        let (local_after, remote_after) = resulting_states(&local, &remote, &plan);
        assert_eq!(local_after, remote_after);
        assert_eq!(local_after.title.as_str(), "Renamed");
        assert_eq!(
            local_after
                .labels
                .keys()
                .map(Uid::as_str)
                .collect::<Vec<_>>(),
            ["new-local", "new-remote", "old"]
        );
        assert_eq!(
            local_after.settings.playback.speed,
            Speed::new(0.7).unwrap()
        );
    }

    #[test]
    fn a_conflict_counts_only_once_it_is_decided() {
        let mut base = state();
        base.labels.insert(uid("a"), label("A", 1));
        let mut local = base.clone();
        local.labels.insert(uid("a"), label("A", 5));
        let mut remote = base.clone();
        remote.labels.insert(uid("a"), label("A", 9));

        let mut plan = plan_of(Some(&base), &local, &remote);
        assert_eq!(plan.undecided_count(), 1);
        let (local_after, remote_after) = resulting_states(&local, &remote, &plan);
        assert_eq!((&local_after, &remote_after), (&local, &remote));

        plan.for_each_conflict(|conflict| {
            if let ConflictRef::Label(_, conflict) = conflict {
                conflict.choose(Side::Remote);
            }
        });
        let (local_after, remote_after) = resulting_states(&local, &remote, &plan);
        assert_eq!(local_after, remote_after);
        assert_eq!(local_after.labels[&uid("a")], label("A", 9));
    }

    #[test]
    fn stem_sets_that_differ_stay_and_a_missing_selection_is_made_good() {
        let demucs = StemSource::new("demucs").unwrap();
        let bs4 = StemSource::new("bs4").unwrap();
        let mut base = state();
        base.stem_sets.insert(demucs.clone(), "d".into());
        base.settings.selected_stems = Some(demucs.clone());

        // Local replaced its set by another model; remote has the old one selected.
        let mut local = base.clone();
        local.stem_sets.remove(&demucs);
        local.stem_sets.insert(bs4.clone(), "b".into());
        local.settings.selected_stems = Some(bs4.clone());
        let remote = base.clone();

        let plan = plan_of(Some(&base), &local, &remote);
        let (local_after, remote_after) = resulting_states(&local, &remote, &plan);
        assert_eq!(local_after.stem_sets, remote_after.stem_sets);
        assert_eq!(remote_after.stem_sets.keys().collect::<Vec<_>>(), [&bs4]);
        // The settings follow the side that changed them; here that is the selection.
        assert_eq!(remote_after.settings.selected_stems, Some(bs4));

        // A selection that names a set no side has falls back.
        let mut broken = state();
        broken.settings.selected_stems = Some(demucs);
        let mut other = state();
        other.title = RecordingTitle::new("Other").unwrap();
        let plan = plan_of(None, &broken, &other);
        let (after, _) = resulting_states(&broken, &other, &plan);
        assert_eq!(after.settings.selected_stems, None);
    }
}

#[cfg(test)]
mod agreed_tests {
    use super::*;

    fn uid(text: &str) -> Uid {
        Uid::new(text).unwrap()
    }

    fn state(title: &str) -> RecordingState {
        RecordingState {
            title: RecordingTitle::new(title).unwrap(),
            settings: SyncSettings {
                playback: PlaybackSettings::default(),
                selected_stems: None,
            },
            labels: BTreeMap::new(),
            regions: BTreeMap::new(),
            stem_sets: BTreeMap::new(),
        }
    }

    fn label(at: u64) -> SyncLabel {
        SyncLabel {
            name: BookmarkName::new("L").unwrap(),
            position: Millis::new(at),
        }
    }

    #[test]
    fn equal_sides_are_the_new_base() {
        let both = state("Song");
        assert_eq!(agreed_state(None, &both, &both), Some(both));
    }

    #[test]
    fn what_still_differs_keeps_the_old_base_or_stays_out() {
        let mut before = state("Song");
        before.labels.insert(uid("a"), label(1));
        before.labels.insert(uid("gone"), label(2));

        let mut local = before.clone();
        local.labels.insert(uid("a"), label(5)); // undecided conflict
        local.labels.insert(uid("mine"), label(7)); // agreed below
        local.labels.remove(&uid("gone")); // not removed on the other side yet
        let mut remote = before.clone();
        remote.labels.insert(uid("a"), label(9));
        remote.labels.insert(uid("mine"), label(7));

        let agreed = agreed_state(Some(&before), &local, &remote).unwrap();
        assert_eq!(
            agreed.labels[&uid("a")],
            label(1),
            "the conflict stays open"
        );
        assert_eq!(agreed.labels[&uid("mine")], label(7));
        assert_eq!(
            agreed.labels[&uid("gone")],
            label(2),
            "the removal is still to do"
        );
    }

    #[test]
    fn an_item_only_one_side_has_and_no_base_knows_stays_out() {
        let before = state("Song");
        let mut local = before.clone();
        local.labels.insert(uid("new"), label(3));
        let agreed = agreed_state(Some(&before), &local, &before).unwrap();
        assert!(agreed.labels.is_empty());
    }

    #[test]
    fn different_titles_without_a_base_leave_no_base() {
        assert_eq!(agreed_state(None, &state("A"), &state("B")), None);
        let before = state("Old");
        let agreed = agreed_state(Some(&before), &state("A"), &state("B")).unwrap();
        assert_eq!(agreed.title.as_str(), "Old");
    }
}
