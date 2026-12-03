//! Server use cases and the ports they need.

mod accounts;
mod analysis;
mod api_tokens;
mod bookmarks;
mod discovery;
mod models;
mod playback;
mod ports;
mod stems;
mod sync;
#[cfg(test)]
mod testing;

pub use accounts::{AccessStatus, AccountError, AccountService, Identity, Session};
pub use analysis::AnalysisService;
pub use api_tokens::{API_TOKEN_PREFIX, ApiTokenService, CreatedToken, TokenError};
pub use bookmarks::{BookmarkService, ImportMode, ImportOutcome};
pub use discovery::{NetworkPresence, NoDiscovery, PresenceError};
pub use models::{Download, DownloadFailure, ModelError, ModelService, ModelState, ModelStatus};
pub use playback::{IntentError, PlaybackService};
pub use ports::{
    AnalysisFailure, AnalysisRepository, Announcement, ApiTokenRecord, ApiTokenRepository,
    BookmarkError, BookmarkRepository, BookmarkTimes, Clock, Counterpart, DiscoveryError,
    FoundServer, HashFailure, MediaCatalog, ModelStore, Owned, PasswordHasher, Peer, PeerConfig,
    PeerDiscovery, PeerRepository, PlaybackBroadcast, RecordingAnalyzer, RecordingLengths,
    RecordingRepository, RecordingScan, RegionColorRepository, SeparationError, SessionRepository,
    SessionTokens, Stem, StemRepository, StemSeparator, StemSet, StemSources, StorageError,
    SyncStateRepository, Tombstone, TombstoneKind, UserRecord, UserRepository, UserStoreError,
    WallClock, WaveformRepository,
};
pub use stems::{ImportedStems, StemError, StemService, Structure};
pub use sync::{LocalLibrary, SyncService};

use veltrunox_core::Recording;

/// Use case: list the recordings of the library.
pub fn list_recordings(
    repository: &dyn RecordingRepository,
) -> Result<Vec<Recording>, StorageError> {
    repository.list()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeRecordings;

    #[test]
    fn lists_what_the_repository_holds() {
        let listed = list_recordings(&FakeRecordings::with_one()).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].title.as_str(), "Intro");
    }
}
