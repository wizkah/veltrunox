//! The state of a recording as a library sync compares it (ADR-019), in the form in which it is
//! kept after a sync and sent between servers.

use crate::{RangeDto, StemChannelDto, range_from_dto, range_to_dto};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use veltrunox_core::{
    BookmarkName, ChangeTimes, InvalidRecording, InvalidValue, KeyShift, Millis, PlaybackSettings,
    RecordingState, RecordingTitle, SideRecording, Speed, StemChannel, StemMix, StemSource,
    SyncLabel, SyncRegion, SyncSettings, TuningHz, Uid, Volume,
};

/// Version of `RecordingStateDto`; a state of another version is not read.
pub const SYNC_STATE_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncLabelDto {
    pub name: String,
    pub position_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncRegionDto {
    pub name: String,
    pub range: RangeDto,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncSettingsDto {
    pub speed: f64,
    pub tuning_hz: f64,
    pub key_shift_semitones: i8,
    pub stems_enabled: bool,
    pub stem_channels: Vec<StemChannelDto>,
    /// The source of the selected stem set.
    pub selected_stems: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordingStateDto {
    pub format_version: u32,
    pub title: String,
    pub settings: SyncSettingsDto,
    /// By `uid`.
    pub labels: BTreeMap<String, SyncLabelDto>,
    pub regions: BTreeMap<String, SyncRegionDto>,
    /// The fingerprint of each stem set, by source.
    pub stem_sets: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SyncStateError {
    #[error("the state has version {0}, which is not supported")]
    UnsupportedVersion(u32),
    #[error(transparent)]
    Invalid(#[from] InvalidValue),
    #[error(transparent)]
    InvalidTitle(#[from] InvalidRecording),
}

pub fn recording_state_to_dto(state: &RecordingState) -> RecordingStateDto {
    let playback = &state.settings.playback;
    RecordingStateDto {
        format_version: SYNC_STATE_VERSION,
        title: state.title.as_str().to_owned(),
        settings: SyncSettingsDto {
            speed: playback.speed.factor(),
            tuning_hz: playback.tuning.hertz(),
            key_shift_semitones: playback.key.semitones(),
            stems_enabled: playback.mix.enabled,
            stem_channels: playback
                .mix
                .channels
                .iter()
                .map(|channel| StemChannelDto {
                    volume_percent: channel.volume.percent(),
                    muted: channel.muted,
                    solo: channel.solo,
                })
                .collect(),
            selected_stems: state
                .settings
                .selected_stems
                .as_ref()
                .map(|source| source.as_str().to_owned()),
        },
        labels: state
            .labels
            .iter()
            .map(|(uid, label)| {
                (
                    uid.as_str().to_owned(),
                    SyncLabelDto {
                        name: label.name.as_str().to_owned(),
                        position_ms: label.position.value(),
                    },
                )
            })
            .collect(),
        regions: state
            .regions
            .iter()
            .map(|(uid, region)| {
                (
                    uid.as_str().to_owned(),
                    SyncRegionDto {
                        name: region.name.as_str().to_owned(),
                        range: range_to_dto(region.range),
                    },
                )
            })
            .collect(),
        stem_sets: state
            .stem_sets
            .iter()
            .map(|(source, fingerprint)| (source.as_str().to_owned(), fingerprint.clone()))
            .collect(),
    }
}

pub fn recording_state_from_dto(dto: &RecordingStateDto) -> Result<RecordingState, SyncStateError> {
    if dto.format_version != SYNC_STATE_VERSION {
        return Err(SyncStateError::UnsupportedVersion(dto.format_version));
    }
    let mut mix = StemMix {
        enabled: dto.settings.stems_enabled,
        ..StemMix::default()
    };
    for (channel, sent) in mix.channels.iter_mut().zip(&dto.settings.stem_channels) {
        *channel = StemChannel {
            volume: Volume::new(sent.volume_percent)?,
            muted: sent.muted,
            solo: sent.solo,
        };
    }
    Ok(RecordingState {
        title: RecordingTitle::new(&dto.title)?,
        settings: SyncSettings {
            playback: PlaybackSettings {
                speed: Speed::new(dto.settings.speed)?,
                tuning: TuningHz::new(dto.settings.tuning_hz)?,
                key: KeyShift::new(dto.settings.key_shift_semitones)?,
                mix,
            },
            selected_stems: dto
                .settings
                .selected_stems
                .as_deref()
                .map(StemSource::new)
                .transpose()?,
        },
        labels: dto
            .labels
            .iter()
            .map(|(uid, label)| {
                Ok((
                    Uid::new(uid)?,
                    SyncLabel {
                        name: BookmarkName::new(&label.name)?,
                        position: Millis::position(label.position_ms)?,
                    },
                ))
            })
            .collect::<Result<_, InvalidValue>>()?,
        regions: dto
            .regions
            .iter()
            .map(|(uid, region)| {
                Ok((
                    Uid::new(uid)?,
                    SyncRegion {
                        name: BookmarkName::new(&region.name)?,
                        range: range_from_dto(region.range)?,
                    },
                ))
            })
            .collect::<Result<_, InvalidValue>>()?,
        stem_sets: dto
            .stem_sets
            .iter()
            .map(|(source, fingerprint)| Ok((StemSource::new(source)?, fingerprint.clone())))
            .collect::<Result<_, InvalidValue>>()?,
    })
}

/// Version of the messages of a sync between two servers.
pub const SYNC_FORMAT_VERSION: u32 = 1;
/// The library of the server as a sync compares it (`GET`, `SyncManifestDto`).
pub const SYNC_MANIFEST_PATH: &str = "/api/v1/sync/manifest";
/// The initiator tells that a sync is complete (`POST`, `SyncDoneDto`).
/// The audio file of a recording by the hash of its content (`GET`; the file name, percent-encoded,
/// comes back in `FILE_NAME_HEADER`). To add a recording to a server, a sync sends the file to
/// `RECORDINGS_PATH` with `FILE_NAME_HEADER` and `CONTENT_HASH_HEADER`.
pub const SYNC_AUDIO_PATH: &str = "/api/v1/sync/audio/{hash}";
/// One recording of the manifest by the hash of its audio (`GET`, `SyncRecordingDto`); `PUT` takes
/// a `SyncApplyDto` and sets the recording to the state it names, if it is still as expected.
pub const SYNC_RECORDING_PATH: &str = "/api/v1/sync/recordings/{hash}";
/// One stem set of a recording as a package (`GET`, a ZIP file); `{source}` names the set. A
/// package is added to a server by `STEM_PACKAGES_PATH`, which finds the recording by its hash.
pub const SYNC_STEMS_PATH: &str = "/api/v1/sync/stems/{hash}/{source}";
/// Deletes the recording whose state is as expected (`POST`, `SyncDeleteDto`).
pub const SYNC_DELETE_PATH: &str = "/api/v1/sync/recordings/{hash}/delete";
pub const SYNC_DONE_PATH: &str = "/api/v1/sync/done";

/// Server times (milliseconds since 1970) of the changes and deletions of one recording.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeTimesDto {
    #[serde(default)]
    pub settings: Option<u64>,
    #[serde(default)]
    pub labels: BTreeMap<String, u64>,
    #[serde(default)]
    pub regions: BTreeMap<String, u64>,
    #[serde(default)]
    pub deleted_labels: BTreeMap<String, u64>,
    #[serde(default)]
    pub deleted_regions: BTreeMap<String, u64>,
    #[serde(default)]
    pub deleted_stem_sets: BTreeMap<String, u64>,
}

/// A recording the server has, by the hash of its audio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncRecordingDto {
    pub hash: String,
    pub state: RecordingStateDto,
    pub times: ChangeTimesDto,
}

/// A recording the server deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeletedRecordingDto {
    pub hash: String,
    pub deleted_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncManifestDto {
    pub format_version: u32,
    /// The identity of the server, made once.
    pub instance_id: String,
    /// The time of the server when it read its library.
    pub server_time_ms: u64,
    pub recordings: Vec<SyncRecordingDto>,
    pub deleted: Vec<DeletedRecordingDto>,
}

/// Tells the server that the sync with the sender is complete: the server knows now what the
/// sender knows of its changes up to `synced_until_ms`, a time of the server itself (the
/// `server_time_ms` of the manifest the sync was based on).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncDoneDto {
    pub instance_id: String,
    pub name: String,
    pub synced_until_ms: u64,
}

/// Sets a recording to `desired`, on condition that it is `expected` now: if the server changed
/// it meanwhile, nothing is written (409). The stem sets of `desired` must be those of the
/// recording now, less the ones to remove.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncApplyDto {
    pub expected: RecordingStateDto,
    pub desired: RecordingStateDto,
}

/// Deletes a recording, on condition that it is `expected` now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncDeleteDto {
    pub expected: RecordingStateDto,
}

fn uid_times(times: &BTreeMap<Uid, u64>) -> BTreeMap<String, u64> {
    times
        .iter()
        .map(|(uid, time)| (uid.as_str().to_owned(), *time))
        .collect()
}

fn read_uid_times(times: &BTreeMap<String, u64>) -> Result<BTreeMap<Uid, u64>, InvalidValue> {
    times
        .iter()
        .map(|(uid, time)| Ok((Uid::new(uid)?, *time)))
        .collect()
}

pub fn change_times_to_dto(times: &ChangeTimes) -> ChangeTimesDto {
    ChangeTimesDto {
        settings: times.settings,
        labels: uid_times(&times.labels),
        regions: uid_times(&times.regions),
        deleted_labels: uid_times(&times.deleted_labels),
        deleted_regions: uid_times(&times.deleted_regions),
        deleted_stem_sets: times
            .deleted_stem_sets
            .iter()
            .map(|(source, time)| (source.as_str().to_owned(), *time))
            .collect(),
    }
}

pub fn change_times_from_dto(dto: &ChangeTimesDto) -> Result<ChangeTimes, InvalidValue> {
    Ok(ChangeTimes {
        settings: dto.settings,
        labels: read_uid_times(&dto.labels)?,
        regions: read_uid_times(&dto.regions)?,
        deleted_labels: read_uid_times(&dto.deleted_labels)?,
        deleted_regions: read_uid_times(&dto.deleted_regions)?,
        deleted_stem_sets: dto
            .deleted_stem_sets
            .iter()
            .map(|(source, time)| Ok((StemSource::new(source)?, *time)))
            .collect::<Result<_, InvalidValue>>()?,
    })
}

/// A recording a server has, as the manifest lists it.
pub fn sync_recording_to_dto(hash: &str, side: &SideRecording) -> Option<SyncRecordingDto> {
    Some(SyncRecordingDto {
        hash: hash.to_owned(),
        state: recording_state_to_dto(side.state.as_ref()?),
        times: change_times_to_dto(&side.times),
    })
}

pub fn sync_recording_from_dto(
    dto: &SyncRecordingDto,
) -> Result<(String, SideRecording), SyncStateError> {
    Ok((
        dto.hash.clone(),
        SideRecording::present(
            recording_state_from_dto(&dto.state)?,
            change_times_from_dto(&dto.times)?,
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use veltrunox_core::TimeRange;

    fn state() -> RecordingState {
        let mix = StemMix::default().with_channel(1, |channel| {
            channel.muted = true;
            channel.volume = Volume::new(40).unwrap();
        });
        RecordingState {
            title: RecordingTitle::new("Song").unwrap(),
            settings: SyncSettings {
                playback: PlaybackSettings {
                    speed: Speed::new(0.8).unwrap(),
                    tuning: TuningHz::new(432.0).unwrap(),
                    key: KeyShift::new(-2).unwrap(),
                    mix,
                },
                selected_stems: Some(StemSource::new("demucs").unwrap()),
            },
            labels: BTreeMap::from([(
                Uid::new("l1").unwrap(),
                SyncLabel {
                    name: BookmarkName::new("Verse").unwrap(),
                    position: Millis::new(500),
                },
            )]),
            regions: BTreeMap::from([(
                Uid::new("r1").unwrap(),
                SyncRegion {
                    name: BookmarkName::new("Chorus").unwrap(),
                    range: TimeRange::new(Millis::new(1_000), Millis::new(2_000)).unwrap(),
                },
            )]),
            stem_sets: BTreeMap::from([(StemSource::new("demucs").unwrap(), "abc".to_owned())]),
        }
    }

    #[test]
    fn a_state_survives_the_round_trip_through_json() {
        let original = state();
        let text = serde_json::to_string(&recording_state_to_dto(&original)).unwrap();
        let dto: RecordingStateDto = serde_json::from_str(&text).unwrap();
        assert_eq!(recording_state_from_dto(&dto), Ok(original));
    }

    #[test]
    fn a_state_of_another_version_or_with_invalid_values_is_refused() {
        let mut dto = recording_state_to_dto(&state());
        dto.format_version = 9;
        assert_eq!(
            recording_state_from_dto(&dto),
            Err(SyncStateError::UnsupportedVersion(9))
        );
        let mut dto = recording_state_to_dto(&state());
        dto.settings.speed = 5.0;
        assert_eq!(
            recording_state_from_dto(&dto),
            Err(SyncStateError::Invalid(InvalidValue::SpeedOutOfRange))
        );
        let mut dto = recording_state_to_dto(&state());
        dto.labels
            .insert("bad uid".into(), dto.labels["l1"].clone());
        assert_eq!(
            recording_state_from_dto(&dto),
            Err(SyncStateError::Invalid(InvalidValue::InvalidUid))
        );
    }
}
