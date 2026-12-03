//! Ports the server use cases need; adapters implement them.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use veltrunox_core::{
    ApiTokenId, BookmarkId, BookmarkName, Bookmarks, CatalogueModel, InvalidValue, Label, Millis,
    NewBookmarks, PasswordPolicy, PlaybackSettings, PlaybackState, Recording, RecordingAnalysis,
    RecordingId, RecordingTitle, Region, RegionColors, Role, SplitModel, StemName, StemSource,
    TimeRange, TokenName, TokenScope, Uid, UserId, UserName, Version, Waveform,
};

#[derive(Debug, thiserror::Error)]
#[error("storage failed: {0}")]
pub struct StorageError(pub String);

/// Port: stored recordings and the playback settings kept with them.
pub trait RecordingRepository: Send + Sync {
    fn list(&self) -> Result<Vec<Recording>, StorageError>;
    fn add(&self, title: RecordingTitle) -> Result<Recording, StorageError>;
    /// `None` if the recording does not exist.
    fn settings(&self, id: RecordingId) -> Result<Option<PlaybackSettings>, StorageError>;
    fn save_settings(
        &self,
        id: RecordingId,
        settings: PlaybackSettings,
    ) -> Result<(), StorageError>;
    /// `false` if the recording does not exist.
    fn rename(&self, id: RecordingId, title: RecordingTitle) -> Result<bool, StorageError>;
    /// Removes the recording with its bookmarks, analysis and waveform; `false` if it does
    /// not exist. The audio file stays: the caller decides what happens to it.
    fn delete(&self, id: RecordingId) -> Result<bool, StorageError>;
}

/// Port: the audio files behind the recordings. Files are known by the hash
/// of their content, so the same audio is never listed twice.
pub trait MediaCatalog: Send + Sync {
    /// `None` if the recording does not exist or has no audio file.
    fn media_path(&self, id: RecordingId) -> Result<Option<PathBuf>, StorageError>;
    /// Adds a recording for the file; `None` if audio with this hash is already known.
    fn add_media(
        &self,
        title: RecordingTitle,
        path: &Path,
        content_hash: &str,
    ) -> Result<Option<Recording>, StorageError>;
    /// The recording whose audio has this hash.
    fn recording_by_hash(&self, content_hash: &str) -> Result<Option<Recording>, StorageError>;
    /// The hash of the recording's audio; `None` without an audio file.
    fn content_hash(&self, id: RecordingId) -> Result<Option<String>, StorageError>;
    /// Every audio file a recording refers to.
    fn media_paths(&self) -> Result<Vec<PathBuf>, StorageError>;
}

/// One stored stem of a recording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stem {
    pub name: StemName,
    pub path: PathBuf,
    pub length: Millis,
    pub waveform: Waveform,
}

/// The stems of a recording, in their order, with the analysis they came with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StemSet {
    pub source: StemSource,
    pub stems: Vec<Stem>,
    /// The analysis part of the package as it came, kept to export it again.
    pub analysis: Option<String>,
}

/// The sets a recording has, by where they came from, and the one in use.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StemSources {
    pub all: Vec<StemSource>,
    pub selected: Option<StemSource>,
}

/// Port: the stem sets of the recordings. A recording keeps one set per source, one of
/// them selected. Whatever changes which stems are selected resets the stored mix.
/// Deleting a recording removes its sets.
pub trait StemRepository: Send + Sync {
    /// The selected set; empty if the recording has no stems or does not exist.
    fn stem_set(&self, id: RecordingId) -> Result<StemSet, StorageError>;
    /// The recording's set from `source`, if it has one.
    fn stem_set_of(
        &self,
        id: RecordingId,
        source: &StemSource,
    ) -> Result<Option<StemSet>, StorageError>;
    fn stem_sources(&self, id: RecordingId) -> Result<StemSources, StorageError>;
    /// Adds the set or replaces the one of its source, and selects it.
    fn put_stem_set(&self, id: RecordingId, set: &StemSet) -> Result<(), StorageError>;
    /// `false` if there is no set of this source.
    fn select_stem_set(&self, id: RecordingId, source: &StemSource) -> Result<bool, StorageError>;
    /// Removes the set of this source, or all; another one is selected if one remains.
    fn remove_stem_sets(
        &self,
        id: RecordingId,
        source: Option<&StemSource>,
    ) -> Result<(), StorageError>;
    /// Keeps the analysis of an existing set; the stems and their mix stay.
    fn set_stem_analysis(
        &self,
        id: RecordingId,
        source: &StemSource,
        analysis: &str,
    ) -> Result<(), StorageError>;
    /// A fingerprint of each set of the recording: the same on two servers if their stems (names
    /// and audio files) and their analysis are the same.
    fn stem_fingerprints(
        &self,
        id: RecordingId,
    ) -> Result<BTreeMap<StemSource, String>, StorageError>;
    /// The recordings that have stems.
    fn recordings_with_stems(&self) -> Result<Vec<RecordingId>, StorageError>;
    /// Every stem file a recording refers to.
    fn stem_paths(&self) -> Result<Vec<PathBuf>, StorageError>;
}

/// Port: the installed models of the analysis.
pub trait ModelStore: Send + Sync {
    fn is_installed(&self, model: CatalogueModel) -> bool;
    /// Removes the model with everything made from it; fine if it is not there.
    fn delete(&self, model: CatalogueModel) -> Result<(), StorageError>;
    /// Whether the graphics card is to be used where it can be; so until switched off.
    fn graphics_card_enabled(&self) -> bool;
    fn set_graphics_card_enabled(&self, enabled: bool) -> Result<(), StorageError>;
}

/// Why the analysis program did not finish its work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeparationError {
    /// It stopped itself before the machine ran out of memory.
    OutOfMemory,
    /// It stopped itself because the system disk, which holds the swap files, is nearly
    /// full.
    DiskFull,
    /// Anything else, described for the log.
    Failed(String),
}

impl From<String> for SeparationError {
    fn from(detail: String) -> Self {
        Self::Failed(detail)
    }
}

impl From<&str> for SeparationError {
    fn from(detail: &str) -> Self {
        Self::Failed(detail.to_owned())
    }
}

/// Port: separates an audio file into stems and finds the structure of a recording from its
/// stems (ADR-015). Both run for minutes and block.
pub trait StemSeparator: Send + Sync {
    /// The models it can split with now.
    fn splittable(&self) -> Vec<SplitModel>;

    /// Whether it can find the structure of a recording.
    fn finds_structure(&self) -> bool;

    /// `report` is told how far it has come in percent.
    fn separate(
        &self,
        audio: &Path,
        title: &str,
        model: SplitModel,
        package: &Path,
        report: &dyn Fn(u8),
    ) -> Result<(), SeparationError>;

    /// Writes what it finds in the named stem files to `output`, as the analysis part of a
    /// package manifest. Reports and fails like `separate`.
    fn find_structure(
        &self,
        stems: &[(&str, &Path)],
        output: &Path,
        report: &dyn Fn(u8),
    ) -> Result<(), SeparationError>;
}

/// Port: stored analysis results. A new result replaces the old one.
pub trait AnalysisRepository: Send + Sync {
    /// `None` if the recording has no result (yet) or does not exist.
    fn analysis(&self, id: RecordingId) -> Result<Option<RecordingAnalysis>, StorageError>;
    fn analyses(&self) -> Result<Vec<(RecordingId, RecordingAnalysis)>, StorageError>;
    fn save_analysis(
        &self,
        id: RecordingId,
        analysis: RecordingAnalysis,
    ) -> Result<(), StorageError>;
    /// Recordings with an audio file that were not scanned completely yet:
    /// no stored analysis result, length or waveform.
    fn unanalysed(&self) -> Result<Vec<RecordingId>, StorageError>;
}

/// Port: stored waveform and length, found by decoding the audio once.
pub trait WaveformRepository: Send + Sync {
    /// Replaces the stored waveform and length of the recording.
    fn save_waveform(
        &self,
        id: RecordingId,
        length: Millis,
        waveform: &Waveform,
    ) -> Result<(), StorageError>;
    /// `None` if the recording has none (yet) or does not exist.
    fn waveform(&self, id: RecordingId) -> Result<Option<Waveform>, StorageError>;
    /// `None` if the length is not known (yet) or the recording does not exist.
    fn stored_length(&self, id: RecordingId) -> Result<Option<Millis>, StorageError>;
}

/// Why an analysis failed: the code of its reason (see `veltrunox_core::Reason`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct AnalysisFailure(pub String);

/// What decoding one audio file yields. The waveform and length exist even if
/// the analysis found nothing (for example in silence).
#[derive(Debug, Clone, PartialEq)]
pub struct RecordingScan {
    pub length: Millis,
    pub waveform: Waveform,
    pub analysis: Result<RecordingAnalysis, AnalysisFailure>,
}

/// Port: decodes an audio file and derives waveform, length, tuning, key and
/// tempo from it. CPU-bound and blocking. `Err` if the file cannot be decoded.
/// `report` is told how far the scan has come in percent (0 to 100), rising.
pub trait RecordingAnalyzer: Send + Sync {
    fn scan(&self, path: &Path, report: &dyn Fn(u8)) -> Result<RecordingScan, AnalysisFailure>;
}

#[derive(Debug, thiserror::Error)]
pub enum BookmarkError {
    #[error("bookmark or recording not found")]
    NotFound,
    #[error("bookmark was changed meanwhile; current version is {}", .0.value())]
    Conflict(Version),
    #[error(transparent)]
    Invalid(#[from] InvalidValue),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

impl veltrunox_core::Refusal for BookmarkError {
    fn reason(&self) -> veltrunox_core::Reason {
        use veltrunox_core::Reason;
        match self {
            Self::NotFound => Reason::new(self, "bookmark_not_found"),
            Self::Conflict(version) => {
                Reason::with_args(self, "bookmark_conflict", vec![version.value()])
            }
            Self::Invalid(error) => error.reason(),
            Self::Storage(_) => Reason::new(self, "storage_failed"),
        }
    }
}

/// A stored item together with the recording it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owned<T> {
    pub recording: RecordingId,
    pub item: T,
}

/// Port: the colours of regions by the start of their name, one list per server.
pub trait RegionColorRepository: Send + Sync {
    /// The standard list until another one has been stored.
    fn region_colors(&self) -> Result<RegionColors, StorageError>;
    fn set_region_colors(&self, colors: &RegionColors) -> Result<(), StorageError>;
}

/// Port: bookmarks with per-record versions. Writes state the version they saw.
pub trait BookmarkRepository: Send + Sync {
    fn list(&self, recording: RecordingId) -> Result<Bookmarks, BookmarkError>;
    /// How many labels and regions each recording has; recordings without any are left out.
    fn counts(&self) -> Result<HashMap<RecordingId, u32>, StorageError>;
    /// Replaces all labels and regions of the recording in one transaction: either the new
    /// set is stored as it is (with new ids and first versions) or nothing changes. An entry
    /// keeps the `uid` it comes with and gets a new one without; a `uid` that belongs to
    /// another recording is refused (`InvalidValue::UidInUse`).
    fn replace_all(
        &self,
        recording: RecordingId,
        bookmarks: &NewBookmarks,
    ) -> Result<Bookmarks, BookmarkError>;
    fn add_label(
        &self,
        recording: RecordingId,
        name: BookmarkName,
        position: Millis,
    ) -> Result<Label, BookmarkError>;
    fn update_label(
        &self,
        id: BookmarkId,
        expected: Version,
        name: BookmarkName,
        position: Millis,
    ) -> Result<Owned<Label>, BookmarkError>;
    fn delete_label(&self, id: BookmarkId, expected: Version)
    -> Result<RecordingId, BookmarkError>;
    fn add_region(
        &self,
        recording: RecordingId,
        name: BookmarkName,
        range: TimeRange,
    ) -> Result<Region, BookmarkError>;
    fn update_region(
        &self,
        id: BookmarkId,
        expected: Version,
        name: BookmarkName,
        range: TimeRange,
    ) -> Result<Owned<Region>, BookmarkError>;
    fn delete_region(
        &self,
        id: BookmarkId,
        expected: Version,
    ) -> Result<RecordingId, BookmarkError>;
    /// Replaces a label by a new region in one step; the region gets a new id.
    fn convert_label_to_region(
        &self,
        id: BookmarkId,
        expected: Version,
        name: BookmarkName,
        range: TimeRange,
    ) -> Result<Owned<Region>, BookmarkError>;
    /// Replaces the given regions (with the versions seen) of a recording by one new region
    /// in one step; the region gets a new id. If any of them is missing, belongs to another
    /// recording or has changed, nothing changes.
    fn merge_regions(
        &self,
        recording: RecordingId,
        regions: &[(BookmarkId, Version)],
        name: BookmarkName,
        range: TimeRange,
    ) -> Result<Region, BookmarkError>;
    /// Replaces a region by two that meet at `position` in one step; both get new ids.
    /// The position must lie inside the region.
    fn split_region(
        &self,
        id: BookmarkId,
        expected: Version,
        names: [BookmarkName; 2],
        position: Millis,
    ) -> Result<Owned<[Region; 2]>, BookmarkError>;
    /// Replaces a region by a new label in one step; the label gets a new id.
    fn convert_region_to_label(
        &self,
        id: BookmarkId,
        expected: Version,
        name: BookmarkName,
        position: Millis,
    ) -> Result<Owned<Label>, BookmarkError>;
}

/// What a tombstone says was deleted (ADR-019).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TombstoneKind {
    Recording,
    Label,
    Region,
    StemSet,
}

/// The trace of a deletion that a counterpart in a sync may still have to learn about. A
/// recording is known by its content hash, a label or region by its `uid`, a stem set by
/// its source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tombstone {
    pub kind: TombstoneKind,
    /// The hash of the recording; for a label, region or stem set that of its recording.
    pub recording_hash: String,
    /// Empty for a recording.
    pub item: String,
    /// Server time of the deletion, in milliseconds since 1970.
    pub deleted_ms: u64,
}

/// Server times of the last change of the labels and regions of a recording, by `uid`.
/// Bookmarks whose time is unknown are left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BookmarkTimes {
    pub labels: BTreeMap<Uid, u64>,
    pub regions: BTreeMap<Uid, u64>,
}

/// Another server this one has synced with, either way round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counterpart {
    pub instance_id: String,
    pub name: String,
    /// All changes up to this server time are known to both sides after the last completed
    /// sync.
    pub synced_until_ms: u64,
}

/// How to reach another server this one syncs with.
#[derive(Clone, PartialEq, Eq)]
pub struct PeerConfig {
    /// What the server calls itself, or what the admin called it.
    pub name: String,
    /// The base address, such as `https://pinsplayer.local`.
    pub url: String,
    /// The sync token made on the peer; a secret.
    pub token: String,
    /// The certificate authority of the peer as PEM text, if its certificate comes from one the
    /// system does not know; connections are then checked against it only.
    pub ca_pem: Option<String>,
    /// The person confirmed that a plain HTTP connection carries everything readable.
    pub allow_plain: bool,
}

impl std::fmt::Debug for PeerConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PeerConfig")
            .field("name", &self.name)
            .field("url", &self.url)
            .field("token", &"…")
            .field("ca_pem", &self.ca_pem)
            .field("allow_plain", &self.allow_plain)
            .finish()
    }
}

/// A server this one syncs with (ADR-020).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peer {
    /// The local key of the entry.
    pub id: u64,
    /// The identity of the other server; unknown for a peer kept from before until the next
    /// contact.
    pub instance_id: Option<String>,
    pub config: PeerConfig,
    /// Server time of this server when the last complete sync with it read the library; `None`
    /// before one.
    pub last_sync_ms: Option<u64>,
}

/// Port: the servers this one syncs with, each known once by its identity.
pub trait PeerRepository: Send + Sync {
    fn peers(&self) -> Result<Vec<Peer>, StorageError>;
    fn peer(&self, id: u64) -> Result<Option<Peer>, StorageError>;
    /// Adds a peer, or updates the one with the same identity (a new pairing of the same
    /// server); returns its id.
    fn save_peer(
        &self,
        instance_id: Option<&str>,
        config: &PeerConfig,
    ) -> Result<u64, StorageError>;
    /// Notes the identity of a peer learnt at a contact.
    fn set_peer_instance(&self, id: u64, instance_id: &str) -> Result<(), StorageError>;
    /// Forgets the peer; `false` if it was not known.
    fn remove_peer(&self, id: u64) -> Result<bool, StorageError>;
    /// Whether this server announces itself on the local network; on until switched off.
    fn network_visible(&self) -> Result<bool, StorageError>;
    fn set_network_visible(&self, visible: bool) -> Result<(), StorageError>;
}

/// What a server announces about itself on the local network (ADR-020).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announcement {
    pub instance_id: String,
    pub name: String,
    /// The version of the sync messages.
    pub sync_version: u32,
    pub port: u16,
    /// Whether the endpoint is HTTPS.
    pub tls: bool,
}

/// A server found on the local network. Being found gives an address and a name, no trust.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundServer {
    pub instance_id: String,
    pub name: String,
    pub sync_version: u32,
    /// Where it is reached, with `https://` or `http://`.
    pub url: String,
}

#[derive(Debug, thiserror::Error)]
#[error("the local network cannot be used for discovery: {0}")]
pub struct DiscoveryError(pub String);

/// Port: announce this server on the local network and look for others (ADR-020).
pub trait PeerDiscovery: Send + Sync {
    /// Announces this server, in place of what it announced before.
    fn announce(&self, announcement: &Announcement) -> Result<(), DiscoveryError>;
    /// Ends the announcement, if there is one.
    fn withdraw(&self);
    /// The servers that answer within the time, this one included if it announces itself.
    fn search(&self, within: std::time::Duration) -> Result<Vec<FoundServer>, DiscoveryError>;
}

/// Port: what a library sync needs to remember (ADR-019): who this server is, which servers
/// it has synced with, the state of each recording after the last sync, and the deletions
/// that are not yet known everywhere. Labels, regions and the settings of a recording get
/// their `uid` and change time inside the store, so that no write path can miss them.
pub trait SyncStateRepository: Send + Sync {
    /// Forgets the state of one recording after the sync with the counterpart.
    fn delete_sync_base(&self, instance_id: &str, recording_hash: &str)
    -> Result<(), StorageError>;
    /// The time of this server in milliseconds since 1970, on the clock that stamps its changes.
    fn server_time_ms(&self) -> Result<u64, StorageError>;
    /// The identity of this server, made on first use and kept.
    fn instance_id(&self) -> Result<String, StorageError>;
    /// The `uid` of a stored label or region, `None` if it does not exist.
    fn bookmark_uid(
        &self,
        kind: TombstoneKind,
        id: BookmarkId,
    ) -> Result<Option<String>, StorageError>;
    /// Server time of the last change of the playback settings (including the selected stem
    /// set and the mix); `None` if the recording does not exist or has not changed them
    /// since it began to track the time.
    fn settings_changed_ms(&self, id: RecordingId) -> Result<Option<u64>, StorageError>;
    fn bookmark_change_times(&self, id: RecordingId) -> Result<BookmarkTimes, StorageError>;
    fn tombstones(&self) -> Result<Vec<Tombstone>, StorageError>;
    fn counterparts(&self) -> Result<Vec<Counterpart>, StorageError>;
    /// Notes a completed sync with the counterpart and removes the tombstones that every
    /// known counterpart has now covered.
    fn record_sync(&self, counterpart: &Counterpart) -> Result<(), StorageError>;
    /// Knows the counterpart before a first sync with it is complete, so that the state of
    /// its recordings can be kept as the sync goes on. It has covered nothing yet
    /// (`synced_until_ms` 0), which also keeps tombstones until it has.
    fn ensure_counterpart(&self, instance_id: &str, name: &str) -> Result<(), StorageError>;
    /// Forgets the counterpart and the state kept for it, and removes the tombstones nobody
    /// needs any more; `false` if it was not known.
    fn forget_counterpart(&self, instance_id: &str) -> Result<bool, StorageError>;
    /// The state of a recording after the last sync with the counterpart, as written.
    fn sync_base(
        &self,
        instance_id: &str,
        recording_hash: &str,
    ) -> Result<Option<String>, StorageError>;
    /// Keeps the state of a recording after its sync. The counterpart must be known.
    fn save_sync_base(
        &self,
        instance_id: &str,
        recording_hash: &str,
        snapshot: &str,
    ) -> Result<(), StorageError>;
}

/// Port: how long the recordings are, as far as the server knows yet. A length
/// is known once the audio has been decoded.
pub trait RecordingLengths: Send + Sync {
    fn length(&self, id: RecordingId) -> Option<Millis>;
}

/// Port: controllable time source in server milliseconds.
pub trait Clock: Send + Sync {
    fn now(&self) -> Millis;
}

/// Port: tells connected clients what changed.
pub trait PlaybackBroadcast: Send + Sync {
    fn state_changed(&self, state: &PlaybackState);
    /// Clients reload the bookmarks of this recording.
    fn bookmarks_changed(&self, recording: RecordingId);
    /// The analysis result or status of this recording changed; clients reload the library.
    fn analysis_changed(&self, recording: RecordingId);
    /// Recordings were added, renamed or removed; clients reload the library.
    fn library_changed(&self);
    /// The stem set of this recording was replaced or removed.
    fn stems_changed(&self, _recording: RecordingId) {}
}

/// Port: wall-clock time in seconds since 1970, for session lifetimes and
/// login delays (the `Clock` above counts from the server start).
pub trait WallClock: Send + Sync {
    fn unix_seconds(&self) -> u64;
}

/// A stored user account. Only admins and users have accounts; the guest has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRecord {
    pub id: UserId,
    pub name: UserName,
    pub role: Role,
    pub password_hash: String,
    pub active: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum UserStoreError {
    #[error("a user with this name exists already")]
    NameTaken,
    #[error("user not found")]
    NotFound,
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// Port: users, their roles and password hashes, and the guest-access switch.
pub trait UserRepository: Send + Sync {
    fn count(&self) -> Result<u64, StorageError>;
    /// Creates the user only if no user exists yet, in one step; `None` otherwise.
    fn create_first_admin(
        &self,
        name: &UserName,
        password_hash: &str,
    ) -> Result<Option<UserRecord>, UserStoreError>;
    fn create(
        &self,
        name: &UserName,
        role: Role,
        password_hash: &str,
    ) -> Result<UserRecord, UserStoreError>;
    /// Looks up by `UserName::key`.
    fn find_by_name(&self, key: &str) -> Result<Option<UserRecord>, StorageError>;
    fn find(&self, id: UserId) -> Result<Option<UserRecord>, StorageError>;
    fn list(&self) -> Result<Vec<UserRecord>, StorageError>;
    fn set_role(&self, id: UserId, role: Role) -> Result<(), UserStoreError>;
    fn set_active(&self, id: UserId, active: bool) -> Result<(), UserStoreError>;
    fn set_password_hash(&self, id: UserId, password_hash: &str) -> Result<(), UserStoreError>;
    /// Removes the user and their sessions.
    fn delete(&self, id: UserId) -> Result<(), UserStoreError>;
    fn guest_enabled(&self) -> Result<bool, StorageError>;
    fn set_guest_enabled(&self, enabled: bool) -> Result<(), StorageError>;
    /// The rules for new passwords; `Standard` until the admin changes them.
    fn password_policy(&self) -> Result<PasswordPolicy, StorageError>;
    fn set_password_policy(&self, policy: PasswordPolicy) -> Result<(), StorageError>;
}

/// A stored API token; the token itself is never kept, only its digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiTokenRecord {
    pub id: ApiTokenId,
    pub user: UserId,
    pub name: TokenName,
    pub scope: TokenScope,
    pub created_at: u64,
    /// `None` until the token was used.
    pub last_used: Option<u64>,
}

/// Port: API tokens of users, known by the digest of their token only.
pub trait ApiTokenRepository: Send + Sync {
    fn create(
        &self,
        user: UserId,
        name: &TokenName,
        scope: TokenScope,
        digest: &str,
        now: u64,
    ) -> Result<ApiTokenRecord, StorageError>;
    /// The tokens of one user, oldest first.
    fn list_for_user(&self, user: UserId) -> Result<Vec<ApiTokenRecord>, StorageError>;
    /// The active user a token belongs to and the token's reach; a hit counts as use.
    fn user_of(
        &self,
        digest: &str,
        now: u64,
    ) -> Result<Option<(UserRecord, TokenScope)>, StorageError>;
    /// Removes the token if it belongs to `user`; `false` if there is none.
    fn revoke(&self, user: UserId, id: ApiTokenId) -> Result<bool, StorageError>;
}

/// Port: login sessions, known by the digest of their token only.
pub trait SessionRepository: Send + Sync {
    fn save(&self, digest: &str, user: UserId, now: u64) -> Result<(), StorageError>;
    /// The active user of a session that was used within `max_idle` seconds;
    /// a hit counts as use. Older sessions are removed.
    fn user_of(
        &self,
        digest: &str,
        now: u64,
        max_idle: u64,
    ) -> Result<Option<UserRecord>, StorageError>;
    fn end(&self, digest: &str) -> Result<(), StorageError>;
    fn delete_for_user(&self, user: UserId) -> Result<(), StorageError>;
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct HashFailure(pub String);

/// Port: hashes and checks passwords with a deliberately slow algorithm.
pub trait PasswordHasher: Send + Sync {
    fn hash(&self, password: &str) -> Result<String, HashFailure>;
    /// `false` for a wrong password and for an unreadable hash.
    fn verify(&self, password: &str, hash: &str) -> bool;
}

/// Port: creates session tokens and the digests under which they are stored.
pub trait SessionTokens: Send + Sync {
    /// A new unguessable token.
    fn issue(&self) -> String;
    fn digest(&self, token: &str) -> String;
}
