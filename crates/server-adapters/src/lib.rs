//! Server adapters: persistence and the HTTP and real-time endpoints.

mod access;
mod accounts_http;
mod analysis;
mod analysis_worker;
mod api_tokens;
mod audio;
mod bookmark_csv;
mod clock;
mod end_watch;
mod events;
mod exchange_http;
mod hooks;
mod http;
mod hub;
mod import;
mod mdns_discovery;
mod model_downloads;
mod model_files;
mod models_http;
mod paced;
mod peer_link;
mod peer_pairing;
mod peer_state;
mod peer_trust;
mod region_colors_http;
mod region_colors_store;
mod security;
mod sqlite;
mod state;
mod stem_analysis;
mod stem_package;
mod stems_http;
mod stems_store;
mod sync_control_http;
mod sync_http;
mod sync_run;
mod sync_state;
mod tokens_http;
mod unpacked;
mod upload;
mod users;

pub use analysis::{AnalysisError, analyse, analyse_reporting};
pub use analysis_worker::{AnalysisQueue, FileAnalyzer};
pub use audio::{
    AudioFiles, AudioPlayback, DecodeError, Engine, FrameSource, Hints, MemorySource, Pcm,
    StreamSource, decode_file, list_output_devices, system_volume,
};
pub use clock::SystemClock;
pub use end_watch::watch_end;
pub use hooks::AudioHooks;
pub use http::router;
pub use import::{ImportError, import_directory};
pub use mdns_discovery::{MdnsDiscovery, SERVICE_TYPE};
pub use model_files::{MODEL_FILE, ModelFiles};
pub use peer_link::{PeerError, PeerLink};
pub use peer_pairing::{AdminSignIn, Consent, pair};
pub use peer_state::{PeerState, TrustError, check as check_peer, trust_again};
pub use peer_trust::{
    OfferedAuthority, Probe, Transport, certificate_fingerprint, normalise_address, probe,
};
pub use security::{Argon2Hasher, RandomTokens, SystemWallClock};
pub use sqlite::SqliteStore;
pub use state::AppState;
pub use stem_analysis::{ChosenSeparator, ProgramSeparator, physical_memory};
pub use stem_package::StemStore;
pub use sync_run::{
    ItemReport, Outcome, PlanItem, Preview, Progress, Report, RunControl, SessionStatus, SyncError,
    SyncSession, preview, run,
};
pub use unpacked::{UnpackQueue, UnpackedCache};
pub use upload::UploadStore;
