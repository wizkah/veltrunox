//! Use cases of the library sync (ADR-019): what this server's library looks like to a sync.

use crate::ports::{
    BookmarkRepository, MediaCatalog, RecordingRepository, StemRepository, StorageError,
    SyncStateRepository, TombstoneKind,
};
use std::collections::BTreeMap;
use std::sync::Arc;
use veltrunox_core::{
    ChangeTimes, RecordingState, SideRecording, StemSource, SyncLabel, SyncRegion, SyncSettings,
};

/// The library of this server as a sync compares it, with the server's identity and time.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalLibrary {
    pub instance_id: String,
    /// The time the library was read, on the clock that stamps its changes.
    pub server_time_ms: u64,
    /// The recordings that have audio, by the hash of it.
    pub recordings: BTreeMap<String, SideRecording>,
    /// The recordings deleted here, by the hash of their audio, with the time of the deletion.
    pub deleted: BTreeMap<String, u64>,
}

pub struct SyncService {
    recordings: Arc<dyn RecordingRepository>,
    media: Arc<dyn MediaCatalog>,
    bookmarks: Arc<dyn BookmarkRepository>,
    stems: Arc<dyn StemRepository>,
    state: Arc<dyn SyncStateRepository>,
}

impl SyncService {
    pub fn new(
        recordings: Arc<dyn RecordingRepository>,
        media: Arc<dyn MediaCatalog>,
        bookmarks: Arc<dyn BookmarkRepository>,
        stems: Arc<dyn StemRepository>,
        state: Arc<dyn SyncStateRepository>,
    ) -> Self {
        Self {
            recordings,
            media,
            bookmarks,
            stems,
            state,
        }
    }

    /// Reads the whole library. Recordings without audio cannot be matched with another
    /// server and are left out. Blocking.
    pub fn library(&self) -> Result<LocalLibrary, StorageError> {
        let server_time_ms = self.state.server_time_ms()?;
        let tombstones = self.state.tombstones()?;
        let mut recordings = BTreeMap::new();
        for recording in self.recordings.list()? {
            let Some(hash) = self.media.content_hash(recording.id)? else {
                continue;
            };
            let Some(settings) = self.recordings.settings(recording.id)? else {
                continue;
            };
            let bookmarks = self.bookmarks.list(recording.id).map_err(|error| {
                StorageError(format!("cannot read the bookmarks of a recording: {error}"))
            })?;
            let sources = self.stems.stem_sources(recording.id)?;
            let bookmark_times = self.state.bookmark_change_times(recording.id)?;
            let mut times = ChangeTimes {
                settings: self.state.settings_changed_ms(recording.id)?,
                labels: bookmark_times.labels,
                regions: bookmark_times.regions,
                ..ChangeTimes::default()
            };
            for tombstone in tombstones.iter().filter(|t| t.recording_hash == hash) {
                match tombstone.kind {
                    TombstoneKind::Label => {
                        if let Ok(uid) = veltrunox_core::Uid::new(&tombstone.item) {
                            times.deleted_labels.insert(uid, tombstone.deleted_ms);
                        }
                    }
                    TombstoneKind::Region => {
                        if let Ok(uid) = veltrunox_core::Uid::new(&tombstone.item) {
                            times.deleted_regions.insert(uid, tombstone.deleted_ms);
                        }
                    }
                    TombstoneKind::StemSet => {
                        if let Ok(source) = StemSource::new(&tombstone.item) {
                            times.deleted_stem_sets.insert(source, tombstone.deleted_ms);
                        }
                    }
                    TombstoneKind::Recording => {}
                }
            }
            let state = RecordingState {
                title: recording.title,
                settings: SyncSettings {
                    playback: settings,
                    selected_stems: sources.selected,
                },
                labels: bookmarks
                    .labels
                    .into_iter()
                    .map(|label| {
                        (
                            label.uid,
                            SyncLabel {
                                name: label.name,
                                position: label.position,
                            },
                        )
                    })
                    .collect(),
                regions: bookmarks
                    .regions
                    .into_iter()
                    .map(|region| {
                        (
                            region.uid,
                            SyncRegion {
                                name: region.name,
                                range: region.range,
                            },
                        )
                    })
                    .collect(),
                stem_sets: self.stems.stem_fingerprints(recording.id)?,
            };
            recordings.insert(hash, SideRecording::present(state, times));
        }
        let deleted = tombstones
            .iter()
            .filter(|tombstone| tombstone.kind == TombstoneKind::Recording)
            .map(|tombstone| (tombstone.recording_hash.clone(), tombstone.deleted_ms))
            .collect();
        Ok(LocalLibrary {
            instance_id: self.state.instance_id()?,
            server_time_ms,
            recordings,
            deleted,
        })
    }

    /// The identity of this server.
    pub fn instance_id(&self) -> Result<String, StorageError> {
        self.state.instance_id()
    }

    /// Notes that a sync with the counterpart is complete; see `SyncStateRepository`.
    pub fn record_sync(&self, counterpart: &crate::ports::Counterpart) -> Result<(), StorageError> {
        self.state.record_sync(counterpart)
    }
}
