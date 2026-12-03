//! Versioned wire messages for HTTP and the real-time channel. No system access.

mod accounts;
mod convert;
mod models;
mod region_colors;
mod stems;
mod sync_control;
mod sync_state;

pub use sync_control::{
    ChoiceDto, ChoicesDto, ConflictKindDto, CounterpartDto, CounterpartListDto, FoundServerDto,
    FoundServerListDto, ItemReportDto, LastRunDto, OutcomeDto, PairRequestDto, PeerCheckDto,
    PeerEntryDto, PeerListDto, PeerStateDto, PreviewDto, PreviewItemDto, PreviewKindDto,
    PreviewRequestDto, ProbeDto, ProbeRequestDto, ProgressDto, ReportDto, SYNC_CANCEL_PATH,
    SYNC_CHOICES_PATH, SYNC_COUNTERPART_PATH, SYNC_COUNTERPARTS_PATH, SYNC_IDENTITY_PATH,
    SYNC_PAIR_PATH, SYNC_PEER_CHECK_PATH, SYNC_PEER_ITEM_PATH, SYNC_PEER_TRUST_PATH,
    SYNC_PEERS_PATH, SYNC_PREVIEW_PATH, SYNC_PROBE_PATH, SYNC_RUN_PATH, SYNC_SEARCH_PATH,
    SYNC_STATUS_PATH, SYNC_VISIBILITY_PATH, ServerIdentityDto, SideDto, SyncConflictDto,
    SyncStatusDto, TLS_CA_PATH, TlsAuthorityDto, TransportDto, TrustRequestDto, VisibilityDto,
    VisibilitySetDto,
};
pub use sync_state::{
    ChangeTimesDto, DeletedRecordingDto, RecordingStateDto, SYNC_AUDIO_PATH, SYNC_DELETE_PATH,
    SYNC_DONE_PATH, SYNC_FORMAT_VERSION, SYNC_MANIFEST_PATH, SYNC_RECORDING_PATH,
    SYNC_STATE_VERSION, SYNC_STEMS_PATH, SyncApplyDto, SyncDeleteDto, SyncDoneDto, SyncLabelDto,
    SyncManifestDto, SyncRecordingDto, SyncRegionDto, SyncSettingsDto, SyncStateError,
    change_times_from_dto, change_times_to_dto, recording_state_from_dto, recording_state_to_dto,
    sync_recording_from_dto, sync_recording_to_dto,
};

pub use models::{
    GRAPHICS_CARD_PATH, GraphicsCardDto, MODEL_DOWNLOAD_PATH, MODEL_PATH, MODELS_PATH, ModelDto,
    ModelListDto, ModelStateDto, UseGraphicsCardDto,
};

pub use region_colors::{
    REGION_COLORS_PATH, RegionColorDto, RegionColorsDto, region_colors_from_dto,
    region_colors_to_dto,
};

pub use stems::{
    ImportedStemsDto, MANIFEST_FILE, PACKAGE_FORMAT, PackageAnalysisDto, PackageManifestDto,
    PackageRecordingDto, PackageSectionDto, PackageStemDto, STEM_ANALYSIS_PATH, STEM_PACKAGE_PATH,
    STEM_PACKAGES_PATH, STEM_REGIONS_PATH, STEM_SELECTION_PATH, STEM_WAVEFORM_LEVEL_PATH,
    STEM_WAVEFORM_PATH, STEMS_PATH, SelectStemsDto, StemAnalysisDto, StemDto, StemListDto,
};

pub use accounts::{
    ApiTokenDto, ApiTokenListDto, CapabilityDto, ChangePasswordDto, CreatedApiTokenDto,
    CredentialsDto, GUEST_ACCESS_PATH, GuestAccessDto, IdentityDto, LOGIN_PATH, LOGOUT_PATH,
    ME_PASSWORD_PATH, ME_PATH, NewApiTokenDto, NewUserDto, PASSWORD_POLICY_PATH, PasswordPolicyDto,
    RoleDto, SETUP_PATH, STATUS_PATH, SessionDto, SetPasswordPolicyDto, StatusDto, TOKEN_PATH,
    TOKENS_PATH, TokenScopeDto, USER_PATH, USERS_PATH, UpdateUserDto, UserDto, capability_from_dto,
    capability_to_dto, password_policy_from_dto, password_policy_to_dto, role_from_dto,
    role_to_dto, token_scope_from_dto, token_scope_to_dto,
};

pub use convert::{
    EntryIssue, InvalidEntry, analysis_from_dto, analysis_to_dto, bookmarks_from_dto,
    bookmarks_to_dto, entry_from_path, entry_path, imported_bookmarks_from_dto,
    intent_from_message, intent_to_message, label_from_dto, label_to_dto, library_entry_from_dto,
    library_entry_to_dto, new_bookmarks_from_dto, peaks_from_bytes, peaks_to_bytes,
    play_mode_from_dto, play_mode_to_dto, range_from_dto, range_to_dto, region_from_dto,
    region_to_dto, state_from_dto, state_to_dto, waveform_info_to_dto,
};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Why a request or an intent was refused. The `code` is stable and meant for
/// the interface to translate; `args` are the numbers its text needs, in a
/// fixed order per code; `message` is English, for logs and for codes the
/// interface does not know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReasonDto {
    pub code: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<u64>,
    pub message: String,
}

impl From<&veltrunox_core::Reason> for ReasonDto {
    fn from(reason: &veltrunox_core::Reason) -> Self {
        Self {
            code: reason.code.clone(),
            args: reason.args.clone(),
            message: reason.message.clone(),
        }
    }
}

impl From<ReasonDto> for veltrunox_core::Reason {
    fn from(dto: ReasonDto) -> Self {
        Self {
            code: dto.code,
            args: dto.args,
            message: dto.message,
        }
    }
}

/// Path of the recording list endpoint.
pub const RECORDINGS_PATH: &str = "/api/v1/recordings";

/// Path of one recording (`PUT` renames it, `DELETE` removes it); `{id}` is the recording id.
pub const RECORDING_PATH: &str = "/api/v1/recordings/{id}";

/// Header of an upload (`POST` to `RECORDINGS_PATH`, the audio file as the raw body) with the
/// original file name, percent-encoded UTF-8.
pub const FILE_NAME_HEADER: &str = "x-file-name";

/// Optional header of an upload: an id the client made up (1 to 64 letters, digits, `-` or `_`).
/// The server reports the bytes it has received under this id as `upload_progress` events.
pub const UPLOAD_ID_HEADER: &str = "x-upload-id";

/// Longest accepted upload id.
pub const UPLOAD_ID_MAX_LENGTH: usize = 64;

/// Optional header of an upload: the SHA-256 of the file, hex encoded. An upload whose audio has
/// another hash is refused (`hash_mismatch`); a sync sends it to be sure what arrived is what
/// it meant to send.
pub const CONTENT_HASH_HEADER: &str = "x-content-sha256";

/// Path to start the analysis of one recording again; `{id}` is the recording id.
pub const ANALYSIS_PATH: &str = "/api/v1/recordings/{id}/analysis";

/// Path of the waveform description of one recording (`WaveformInfoDto`); `{id}` is the recording id.
pub const WAVEFORM_PATH: &str = "/api/v1/recordings/{id}/waveform";

/// Path of the peaks of one waveform level as bytes (`peaks_from_bytes`); `{level}` counts from
/// the coarsest level (0).
pub const WAVEFORM_LEVEL_PATH: &str = "/api/v1/recordings/{id}/waveform/{level}";

/// Path of the real-time channel (WebSocket).
pub const EVENTS_PATH: &str = "/api/v1/events";

/// Version of the message format of the real-time channel.
pub const PROTOCOL_VERSION: u32 = 1;

/// Path of the bookmark collection of one recording; `{id}` is the recording id.
pub const BOOKMARKS_PATH: &str = "/api/v1/recordings/{id}/bookmarks";
pub const LABELS_PATH: &str = "/api/v1/recordings/{id}/labels";
pub const REGIONS_PATH: &str = "/api/v1/recordings/{id}/regions";
/// Path of the export of the whole library: every recording with details and bookmarks.
pub const EXPORT_PATH: &str = "/api/v1/export";
/// Path of the export of one recording; `{id}` is the recording id.
pub const RECORDING_EXPORT_PATH: &str = "/api/v1/recordings/{id}/export";
/// Path of one label or region; `{id}` is the bookmark id.
pub const LABEL_PATH: &str = "/api/v1/labels/{id}";
pub const REGION_PATH: &str = "/api/v1/regions/{id}";
/// Replaces the listed regions of recording `{id}` by one new region (body:
/// `MergeRegionsDto`, answer: `RegionDto`); all or nothing.
pub const MERGE_REGIONS_PATH: &str = "/api/v1/recordings/{id}/regions/merge";
/// Replaces the region `{id}` by two that meet at a position (body: `SplitRegionDto`,
/// answer: both as `RegionDto`); all or nothing.
pub const SPLIT_REGION_PATH: &str = "/api/v1/regions/{id}/split";
/// Replaces the label `{id}` by a region (body: `UpdateRegionDto`, answer: `RegionDto`).
pub const LABEL_TO_REGION_PATH: &str = "/api/v1/labels/{id}/to-region";
/// Replaces the region `{id}` by a label (body: `UpdateLabelDto`, answer: `LabelDto`).
pub const REGION_TO_LABEL_PATH: &str = "/api/v1/regions/{id}/to-label";

/// The shared playback state, complete, as published to every client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaybackStateDto {
    pub revision: u64,
    pub recording_id: Option<u64>,
    pub position_ms: u64,
    /// Server time at which `position_ms` is valid.
    pub position_server_time_ms: u64,
    pub running: bool,
    pub speed: f64,
    pub tuning_hz: f64,
    pub key_shift_semitones: i8,
    /// The region being played, if any.
    pub play_range: Option<RangeDto>,
    pub play_mode: PlayModeDto,
    pub scrubbing: bool,
    /// Output volume of the server in percent.
    pub volume_percent: u8,
    /// Whether the stems play instead of the original recording.
    #[serde(default)]
    pub stems_enabled: bool,
    /// The mix, one entry per possible stem; stem `n` of the recording uses entry `n`.
    #[serde(default)]
    pub stem_channels: Vec<StemChannelDto>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StemChannelDto {
    pub volume_percent: u8,
    pub muted: bool,
    pub solo: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayModeDto {
    ToEnd,
    ToRegionEnd,
    Loop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RangeDto {
    pub start_ms: u64,
    pub end_ms: u64,
}

/// Messages the server pushes over the real-time channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerEventDto {
    /// First message after the connection is established.
    Hello { protocol_version: u32 },
    /// Answer to a valid `auth`: who the client is and what it may do.
    Authenticated(IdentityDto),
    /// The current state; sent first to a joining client and after every change.
    State(PlaybackStateDto),
    /// Answer to `ping`, for the client's clock estimate.
    Pong {
        client_time_ms: u64,
        server_time_ms: u64,
    },
    /// The intent of this client was refused; sent to the sender only.
    Rejected { reason: ReasonDto },
    /// Bookmarks of this recording changed; reload them.
    BookmarksChanged { recording_id: u64 },
    /// The analysis status or result of this recording changed; reload the library.
    AnalysisChanged { recording_id: u64 },
    /// Recordings were added, renamed or removed; reload the library.
    LibraryChanged,
    /// The colours of regions by their name changed; reload them.
    RegionColorsChanged,
    /// How many bytes of the upload with this id the server has received. Sent to every
    /// client (the id is the sender's secret), at most a few times per second.
    UploadProgress {
        upload_id: String,
        received_bytes: u64,
    },
    /// Whether the server can play sound; sent to a joining client and on change.
    /// Without an output device the shared state still runs, silently.
    AudioOutput { available: bool },
    /// The server is making the audio of a recording ready for playback: `percent` while it
    /// runs, `failure` (a reason code) if it could not, neither once it is done. Sent to a
    /// joining client and on change.
    AudioPreparation {
        recording_id: u64,
        percent: Option<u8>,
        failure: Option<String>,
    },
}

/// Messages a client sends over the real-time channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessageDto {
    Ping {
        client_time_ms: u64,
    },
    /// Must be the first message once the server asks for sign-in: a token from
    /// `login`, or `guest: true` while guest access is on.
    Auth {
        token: Option<String>,
        guest: bool,
    },
    SelectRecording {
        recording_id: u64,
    },
    Play,
    Pause,
    Seek {
        position_ms: u64,
        scrubbing: bool,
    },
    SetSpeed {
        speed: f64,
    },
    SetTuning {
        tuning_hz: f64,
    },
    SetKey {
        key_shift_semitones: i8,
    },
    PlayRegion {
        range: RangeDto,
    },
    SetPlayMode {
        play_mode: PlayModeDto,
    },
    SetVolume {
        volume_percent: u8,
    },
    SetStemsEnabled {
        enabled: bool,
    },
    SetStemVolume {
        stem: u8,
        volume_percent: u8,
    },
    SetStemMuted {
        stem: u8,
        muted: bool,
    },
    SetStemSolo {
        stem: u8,
        solo: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LabelDto {
    pub id: u64,
    /// The identity of the label across servers (ADR-019).
    pub uid: String,
    pub version: u64,
    pub name: String,
    pub position_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RegionDto {
    pub id: u64,
    /// The identity of the region across servers (ADR-019).
    pub uid: String,
    pub version: u64,
    pub name: String,
    pub range: RangeDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BookmarksDto {
    pub labels: Vec<LabelDto>,
    pub regions: Vec<RegionDto>,
}

/// Body that replaces all bookmarks of a recording (`PUT` to `BOOKMARKS_PATH`; answer:
/// `BookmarksDto` with the new ids).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplaceBookmarksDto {
    #[serde(default)]
    pub labels: Vec<ReplaceLabelDto>,
    #[serde(default)]
    pub regions: Vec<ReplaceRegionDto>,
}

/// A label of a replacement set. With a `uid` it is the label that has it elsewhere, without
/// one a new label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplaceLabelDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    pub name: String,
    pub position_ms: u64,
}

/// A region of a replacement set; see `ReplaceLabelDto`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplaceRegionDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    pub name: String,
    pub range: RangeDto,
}

/// One recording with its details and bookmarks, as exchanged by export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ExportedRecordingDto {
    pub recording: RecordingSummaryDto,
    pub bookmarks: BookmarksDto,
}

/// Version of the export format; it rises when the format changes incompatibly.
pub const EXPORT_FORMAT_VERSION: u32 = 1;

/// Recordings with details and bookmarks (`GET` of `EXPORT_PATH` or `RECORDING_EXPORT_PATH`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ExportDto {
    pub format_version: u32,
    pub recordings: Vec<ExportedRecordingDto>,
}

/// Path of the import of bookmarks (`POST`; JSON as `ImportDto` or CSV with the content type
/// `text/csv`; query `dry_run` and `overwrite`; answer `ImportResultDto`).
pub const IMPORT_PATH: &str = "/api/v1/import";
/// Path of the JSON schema of `ImportDto`.
pub const IMPORT_SCHEMA_PATH: &str = "/api/v1/import/schema";

/// Reference to a recording in an import; an export file carries more fields, which are ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RecordingRefDto {
    pub id: u64,
}

/// A label of an import. `id` and `version` as exported tie it to a stored label; without
/// them the label is new.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportLabelDto {
    #[serde(default)]
    pub id: Option<u64>,
    #[serde(default)]
    pub version: Option<u64>,
    /// The `uid` of the label as exported; the label keeps it. Without one the label gets the
    /// `uid` of the stored label its `id` names, or a new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    pub name: String,
    pub position_ms: u64,
}

/// A region of an import; see `ImportLabelDto`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportRegionDto {
    #[serde(default)]
    pub id: Option<u64>,
    #[serde(default)]
    pub version: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    pub name: String,
    pub range: RangeDto,
}

/// The bookmarks a recording is to have after the import.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportBookmarksDto {
    #[serde(default)]
    pub labels: Vec<ImportLabelDto>,
    #[serde(default)]
    pub regions: Vec<ImportRegionDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportRecordingDto {
    pub recording: RecordingRefDto,
    pub bookmarks: ImportBookmarksDto,
}

/// What an import contains: per recording the complete set of bookmarks it is to have. An
/// export file is a valid import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportDto {
    #[serde(default = "export_format_version")]
    pub format_version: u32,
    pub recordings: Vec<ImportRecordingDto>,
}

/// The JSON schema of `ImportDto`, for people and programs that prepare an import.
pub fn import_schema() -> schemars::Schema {
    schemars::schema_for!(ImportDto)
}

fn export_format_version() -> u32 {
    EXPORT_FORMAT_VERSION
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportStatusDto {
    /// Applied, or, for a dry run, would be applied.
    Ok,
    /// An entry's stored original changed or is gone.
    Conflict,
    /// Entries are invalid; see `issues`.
    Invalid,
    UnknownRecording,
}

/// A problem with one entry of an import; `entry` reads like `labels[2]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportIssueDto {
    pub entry: String,
    pub reason: ReasonDto,
}

/// The outcome for one recording; the counts are as in `ImportDiff` and zero unless the status is `ok`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportOutcomeDto {
    pub recording_id: u64,
    pub status: ImportStatusDto,
    pub added: u32,
    pub changed: u32,
    pub unchanged: u32,
    pub removed: u32,
    pub issues: Vec<ImportIssueDto>,
}

/// Answer to an import: one outcome per recording, in the order of the import. A recording that
/// is not `ok` is left as it was; the others are applied unless `dry_run`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportResultDto {
    pub dry_run: bool,
    pub recordings: Vec<ImportOutcomeDto>,
}

/// Body to create a label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewLabelDto {
    pub name: String,
    pub position_ms: u64,
}

/// Body to change a label; `expected_version` is the version the client saw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateLabelDto {
    pub expected_version: u64,
    pub name: String,
    pub position_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewRegionDto {
    pub name: String,
    pub range: RangeDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateRegionDto {
    pub expected_version: u64,
    pub name: String,
    pub range: RangeDto,
}

/// A region with the version the client saw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionRefDto {
    pub id: u64,
    pub expected_version: u64,
}

/// Body that replaces `regions` by one new region.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeRegionsDto {
    pub regions: Vec<RegionRefDto>,
    pub name: String,
    pub range: RangeDto,
}

/// Body that splits a region at `position_ms`, which must lie inside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitRegionDto {
    pub expected_version: u64,
    pub position_ms: u64,
    pub first_name: String,
    pub second_name: String,
}

/// Query of a delete: the version the client saw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpectedVersionQuery {
    pub expected_version: u64,
}

/// Body of an HTTP conflict response (status 409).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictDto {
    pub current_version: u64,
}

/// Estimated values of a recording; the confidences are ratios of the best to the second-best score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AnalysisResultDto {
    pub tuning_hz: f64,
    pub tuning_confidence: f64,
    /// Pitch class of the key's tonic, 0 = C … 11 = B.
    pub key_tonic: u8,
    pub key_minor: bool,
    pub key_confidence: f64,
    pub tempo_bpm: f64,
    pub tempo_confidence: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AnalysisProgressDto {
    #[default]
    None,
    Queued,
    Running {
        /// How far the analysis has come, 0 to 100.
        #[serde(default)]
        percent: u8,
    },
    Failed {
        /// Code of the reason (see `ReasonDto`); the interface words it.
        code: String,
    },
    Done,
}

/// One resolution of a waveform: block `n` covers source frames starting at
/// `n * frames_per_block`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaveformLevelInfoDto {
    pub frames_per_block: u32,
    pub blocks: u32,
}

/// What a client needs to fetch and place the peaks; levels run from coarse to fine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaveformInfoDto {
    pub length_ms: u64,
    pub sample_rate: u32,
    pub levels: Vec<WaveformLevelInfoDto>,
}

/// Answer to an upload; `existing` is true when the same audio was in the library already.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadedRecordingDto {
    pub id: u64,
    pub title: String,
    pub existing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenameRecordingDto {
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RecordingSummaryDto {
    pub id: u64,
    pub title: String,
    /// Length of the audio; absent until the recording has been scanned.
    #[serde(default)]
    pub length_ms: Option<u64>,
    pub analysis_progress: AnalysisProgressDto,
    pub analysis: Option<AnalysisResultDto>,
    #[serde(default)]
    pub has_stems: bool,
    /// Where splitting it into stems stands; left out while nothing is planned.
    #[serde(default, skip_serializing_if = "AnalysisProgressDto::is_none")]
    pub split_progress: AnalysisProgressDto,
    /// Where finding regions in its stems stands; left out while nothing is planned.
    #[serde(default, skip_serializing_if = "AnalysisProgressDto::is_none")]
    pub regions_progress: AnalysisProgressDto,
    /// How many labels and regions it has; left out while it has none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub marker_count: u32,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes the field by reference"
)]
fn is_zero(count: &u32) -> bool {
    *count == 0
}

impl AnalysisProgressDto {
    pub fn is_none(&self) -> bool {
        *self == Self::None
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordingListDto {
    pub recordings: Vec<RecordingSummaryDto>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_event_has_a_stable_wire_format() {
        let json = serde_json::to_string(&ServerEventDto::Hello {
            protocol_version: 1,
        })
        .unwrap();
        assert_eq!(json, r#"{"type":"hello","protocol_version":1}"#);
    }

    #[test]
    fn list_round_trips_through_json() {
        let list = RecordingListDto {
            recordings: vec![RecordingSummaryDto {
                has_stems: false,
                split_progress: AnalysisProgressDto::None,
                regions_progress: AnalysisProgressDto::None,
                marker_count: 0,
                id: 1,
                title: "Intro".into(),
                length_ms: Some(61_000),
                analysis_progress: AnalysisProgressDto::Failed {
                    code: "too_short".into(),
                },
                analysis: None,
            }],
        };
        let json = serde_json::to_string(&list).unwrap();
        assert_eq!(
            json,
            concat!(
                r#"{"recordings":[{"id":1,"title":"Intro","length_ms":61000,"#,
                r#""analysis_progress":{"state":"failed","code":"too_short"},"analysis":null,"has_stems":false}]}"#
            )
        );
        assert_eq!(
            serde_json::from_str::<RecordingListDto>(&json).unwrap(),
            list
        );
    }

    #[test]
    fn state_event_has_a_stable_wire_format() {
        let event = ServerEventDto::State(PlaybackStateDto {
            stems_enabled: false,
            stem_channels: Vec::new(),
            revision: 3,
            recording_id: Some(2),
            position_ms: 1500,
            position_server_time_ms: 90_000,
            running: true,
            speed: 0.5,
            tuning_hz: 440.0,
            key_shift_semitones: -2,
            play_range: Some(RangeDto {
                start_ms: 1000,
                end_ms: 2000,
            }),
            play_mode: PlayModeDto::ToRegionEnd,
            scrubbing: false,
            volume_percent: 70,
        });
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(
            json,
            concat!(
                r#"{"type":"state","revision":3,"recording_id":2,"position_ms":1500,"#,
                r#""position_server_time_ms":90000,"running":true,"speed":0.5,"#,
                r#""tuning_hz":440.0,"key_shift_semitones":-2,"#,
                r#""play_range":{"start_ms":1000,"end_ms":2000},"play_mode":"to_region_end","#,
                r#""scrubbing":false,"volume_percent":70,"stems_enabled":false,"stem_channels":[]}"#
            )
        );
        assert_eq!(
            serde_json::from_str::<ServerEventDto>(&json).unwrap(),
            event
        );
    }

    #[test]
    fn client_messages_are_tagged_by_type() {
        let seek = ClientMessageDto::Seek {
            position_ms: 42,
            scrubbing: true,
        };
        let json = serde_json::to_string(&seek).unwrap();
        assert_eq!(json, r#"{"type":"seek","position_ms":42,"scrubbing":true}"#);
        assert_eq!(
            serde_json::to_string(&ClientMessageDto::Play).unwrap(),
            r#"{"type":"play"}"#
        );
        assert_eq!(
            serde_json::from_str::<ClientMessageDto>(&json).unwrap(),
            seek
        );
    }

    #[test]
    fn audio_preparation_event_has_a_stable_wire_format() {
        let event = ServerEventDto::AudioPreparation {
            recording_id: 3,
            percent: Some(40),
            failure: None,
        };
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(
            json,
            r#"{"type":"audio_preparation","recording_id":3,"percent":40,"failure":null}"#
        );
        assert_eq!(
            serde_json::from_str::<ServerEventDto>(&json).unwrap(),
            event
        );
    }

    #[test]
    fn audio_output_event_has_a_stable_wire_format() {
        let event = ServerEventDto::AudioOutput { available: false };
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(json, r#"{"type":"audio_output","available":false}"#);
        assert_eq!(
            serde_json::from_str::<ServerEventDto>(&json).unwrap(),
            event
        );
    }

    #[test]
    fn analysis_changed_event_has_a_stable_wire_format() {
        let event = ServerEventDto::AnalysisChanged { recording_id: 4 };
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(json, r#"{"type":"analysis_changed","recording_id":4}"#);
        assert_eq!(
            serde_json::from_str::<ServerEventDto>(&json).unwrap(),
            event
        );
    }

    #[test]
    fn a_running_analysis_carries_its_percentage() {
        let json = serde_json::to_string(&AnalysisProgressDto::Running { percent: 40 }).unwrap();
        assert_eq!(json, r#"{"state":"running","percent":40}"#);
        // An older server sends no percentage.
        assert_eq!(
            serde_json::from_str::<AnalysisProgressDto>(r#"{"state":"running"}"#).unwrap(),
            AnalysisProgressDto::Running { percent: 0 }
        );
    }

    #[test]
    fn upload_progress_event_has_a_stable_wire_format() {
        let event = ServerEventDto::UploadProgress {
            upload_id: "a-1".into(),
            received_bytes: 4096,
        };
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(
            json,
            r#"{"type":"upload_progress","upload_id":"a-1","received_bytes":4096}"#
        );
        assert_eq!(
            serde_json::from_str::<ServerEventDto>(&json).unwrap(),
            event
        );
    }

    #[test]
    fn library_changed_event_has_a_stable_wire_format() {
        let json = serde_json::to_string(&ServerEventDto::LibraryChanged).unwrap();
        assert_eq!(json, r#"{"type":"library_changed"}"#);
        assert_eq!(
            serde_json::from_str::<ServerEventDto>(&json).unwrap(),
            ServerEventDto::LibraryChanged
        );
    }

    #[test]
    fn unknown_message_types_are_rejected() {
        assert!(serde_json::from_str::<ClientMessageDto>(r#"{"type":"explode"}"#).is_err());
    }

    #[test]
    fn a_reason_carries_code_numbers_and_message() {
        let reason = veltrunox_core::Reason::with_args(&"too long", "file_too_large", vec![200]);
        let dto = ReasonDto::from(&reason);
        assert_eq!(
            serde_json::to_string(&dto).unwrap(),
            r#"{"code":"file_too_large","args":[200],"message":"too long"}"#
        );
        let without_numbers: ReasonDto =
            serde_json::from_str(r#"{"code":"not_allowed","message":"not allowed"}"#).unwrap();
        assert!(without_numbers.args.is_empty());
        assert_eq!(veltrunox_core::Reason::from(dto), reason);
    }
}
