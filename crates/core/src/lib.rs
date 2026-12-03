//! Domain types and pure operations shared by server and client.

mod analysis;
mod auth;
mod bookmark;
mod bookmark_import;
mod graphics_card;
mod models;
mod playback;
mod reason;
mod recording;
mod region_colors;
mod stems;
mod sync;
mod tempo_pitch;
mod units;
mod waveform;

pub use analysis::{
    AnalysisInfo, AnalysisProgress, Confidence, KeyMode, LibraryEntry, MusicalKey, PitchClass,
    RecordingAnalysis,
};
pub use auth::{
    ApiTokenId, Capability, InvalidUser, MAX_TOKEN_NAME_CHARS, PasswordPolicy, Role, TokenName,
    TokenScope, UserId, UserName,
};
pub use bookmark::{
    BookmarkId, BookmarkName, Bookmarks, EntryRef, Label, NewBookmarks, NewLabel, NewRegion,
    Region, Uid, Version, VersionConflict, check_version,
};
pub use bookmark_import::{
    ConflictKind, ImportConflict, ImportDiff, ImportedBookmarks, ImportedLabel, ImportedRegion,
    KnownEntry, plan_import,
};
pub use graphics_card::{
    GRAPHICS_CARD_COMPLETE, GRAPHICS_CARD_ID, GRAPHICS_CARD_LIBRARIES, GRAPHICS_CARD_VARIABLE,
};
pub use models::{CatalogueModel, MODEL_FILE, ModelEntry, ModelFile, ModelTerms, model_catalogue};
pub use playback::{
    Intent, PlayMode, PlaybackSettings, PlaybackState, PositionReference, TransportError,
    end_playback, end_region, pause, play, play_region, seek, select_recording, set_key,
    set_play_mode, set_speed, set_stem_mix, set_tuning, set_volume,
};
pub use reason::{Reason, Refusal};
pub use recording::{InvalidRecording, Recording, RecordingId, RecordingTitle};
pub use region_colors::{
    InvalidRegionColors, MAX_REGION_COLORS, MAX_REGION_TERM_CHARS, RegionColor, RegionColors,
};
pub use stems::{
    MAX_STEMS, Section, SplitModel, StemChannel, StemMix, StemName, StemSource, section_regions,
};
pub use sync::{
    Change, ChangeTimes, ClockOffset, Conflict, ConflictRef, Effect, ItemAction, MergeContext,
    MergePlan, RecordingAction, RecordingPlan, RecordingState, Removals, Side, SideRecording,
    StemSetAction, SyncLabel, SyncRegion, SyncSettings, agreed_state, fix_selection, plan_library,
    plan_recording, removals, resulting_states,
};
pub use tempo_pitch::{Bpm, TargetSpeed, pitch_shift_semitones, speed_for_target_tempo};
pub use units::{InvalidValue, KeyShift, Millis, Speed, TimeRange, TuningHz, Volume};
pub use waveform::{FINEST_BLOCK_FRAMES, Peak, Waveform, WaveformBuilder, WaveformLevel};
