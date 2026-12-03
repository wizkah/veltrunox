use crate::analysis_worker::{AnalysisQueue, FileAnalyzer};
use crate::hooks::{AudioHooks, LengthCache};
use crate::hub::Hub;
use crate::model_downloads::Models;
use crate::model_files::ModelFiles;
use crate::paced::CardUse;
use crate::stem_analysis::{JobContext, StemJobs};
use crate::stem_package::StemStore;
use crate::sync_run::{SyncSession, own_name};
use crate::unpacked::{UnpackQueue, UnpackedCache};
use crate::upload::UploadStore;
use std::path::Path;
use std::sync::Arc;
use veltrunox_core::{ModelEntry, PlaybackState, Volume};
use veltrunox_server_app::{
    AccountService, AnalysisRepository, AnalysisService, ApiTokenService, BookmarkRepository,
    BookmarkService, Clock, MediaCatalog, NetworkPresence, NoDiscovery, PeerDiscovery,
    PeerRepository, PlaybackBroadcast, PlaybackService, RecordingRepository, RegionColorRepository,
    StemRepository, StemSeparator, StemService, SyncService, SyncStateRepository,
    WaveformRepository,
};

/// Everything the endpoints share.
#[derive(Clone)]
pub struct AppState {
    pub recordings: Arc<dyn RecordingRepository>,
    pub media: Arc<dyn MediaCatalog>,
    pub waveforms: Arc<dyn WaveformRepository>,
    pub bookmarks: Arc<BookmarkService>,
    pub playback: Arc<PlaybackService>,
    pub hub: Arc<Hub>,
    pub clock: Arc<dyn Clock>,
    pub stems: Arc<StemService>,
    pub stem_repository: Arc<dyn StemRepository>,
    /// What a library sync reads of this server.
    pub sync: Arc<SyncService>,
    /// What a library sync remembers: counterparts, bases and tombstones.
    pub sync_state: Arc<dyn SyncStateRepository>,
    /// The servers this one syncs with.
    pub peers: Arc<dyn PeerRepository>,
    /// The colours of regions by their name.
    pub region_colors: Arc<dyn RegionColorRepository>,
    /// Being found on the local network and finding others.
    pub presence: Arc<NetworkPresence>,
    /// The sync with the peer that is being looked at or runs.
    pub sync_session: Arc<SyncSession>,
    /// `None` takes and gives no stem packages.
    pub stem_store: Option<Arc<StemStore>>,
    /// `None` cannot analyse: no program is configured.
    pub stem_jobs: Option<Arc<StemJobs>>,
    /// `None` downloads no models of the analysis.
    pub models: Option<Arc<Models>>,
    pub analysis: Arc<AnalysisService>,
    pub analysis_queue: Arc<AnalysisQueue>,
    /// `None` keeps no unpacked cache.
    pub unpacker: Option<Arc<UnpackQueue>>,
    /// `None` leaves the server open: everybody may do everything.
    pub accounts: Option<Arc<AccountService>>,
    /// `None` knows no API tokens: a token is not accepted and none can be made.
    pub api_tokens: Option<Arc<ApiTokenService>>,
    /// `None` refuses uploads.
    pub uploads: Option<Arc<UploadStore>>,
    /// A token that stands for the owner of the machine, an admin without an account.
    /// Only for an endpoint that nothing but this machine can reach.
    pub owner_token: Option<Arc<str>>,
    /// Refuses to create the first admin, for an endpoint whose users are made elsewhere.
    pub setup_closed: bool,
}

impl AppState {
    /// Wires the use cases to one store and one clock.
    pub fn new<S>(store: Arc<S>, clock: Arc<dyn Clock>) -> Self
    where
        S: RecordingRepository
            + BookmarkRepository
            + AnalysisRepository
            + WaveformRepository
            + MediaCatalog
            + StemRepository
            + SyncStateRepository
            + PeerRepository
            + RegionColorRepository
            + 'static,
    {
        Self::build(
            store,
            clock,
            Volume::default(),
            None::<fn(AudioHooks) -> Arc<dyn PlaybackBroadcast>>,
        )
    }

    /// Like `new`, and every published state also goes to the audio playback,
    /// which `start_audio` creates from the hooks it reports back through.
    /// `volume` is what the audio device has when the server starts.
    pub fn with_audio<S>(
        store: Arc<S>,
        clock: Arc<dyn Clock>,
        volume: Volume,
        start_audio: impl FnOnce(AudioHooks) -> Arc<dyn PlaybackBroadcast>,
    ) -> Self
    where
        S: RecordingRepository
            + BookmarkRepository
            + AnalysisRepository
            + WaveformRepository
            + MediaCatalog
            + StemRepository
            + SyncStateRepository
            + PeerRepository
            + RegionColorRepository
            + 'static,
    {
        Self::build(store, clock, volume, Some(start_audio))
    }

    fn build<S>(
        store: Arc<S>,
        clock: Arc<dyn Clock>,
        volume: Volume,
        start_audio: Option<impl FnOnce(AudioHooks) -> Arc<dyn PlaybackBroadcast>>,
    ) -> Self
    where
        S: RecordingRepository
            + BookmarkRepository
            + AnalysisRepository
            + WaveformRepository
            + MediaCatalog
            + StemRepository
            + SyncStateRepository
            + PeerRepository
            + RegionColorRepository
            + 'static,
    {
        let lengths = Arc::new(LengthCache::new(store.clone()));
        let initial = PlaybackState {
            volume,
            ..PlaybackState::initial(clock.now())
        };
        let hub = Arc::new(Hub::new(initial));
        let broadcast: Arc<dyn PlaybackBroadcast> = match start_audio {
            Some(start) => {
                let audio = start(AudioHooks {
                    hub: hub.clone(),
                    lengths: lengths.clone(),
                });
                Arc::new(Fanout(vec![hub.clone(), audio]))
            }
            None => hub.clone(),
        };
        let broadcast_for_analysis = broadcast.clone();
        let playback = Arc::new(PlaybackService::new(
            initial,
            store.clone(),
            lengths.clone(),
            clock.clone(),
            broadcast,
        ));
        let bookmarks = Arc::new(BookmarkService::new(
            store.clone(),
            hub.clone(),
            lengths.clone(),
        ));
        let stems = Arc::new(StemService::new(
            store.clone(),
            store.clone(),
            lengths.clone(),
            bookmarks.clone(),
            broadcast_for_analysis.clone(),
            store.clone(),
        ));
        let analysis = Arc::new(AnalysisService::new(
            store.clone(),
            store.clone(),
            store.clone(),
            Arc::new(FileAnalyzer),
            broadcast_for_analysis,
        ));
        let analysis_queue = Arc::new(AnalysisQueue::start(analysis.clone()));
        Self {
            recordings: store.clone(),
            media: store.clone(),
            stem_repository: store.clone(),
            sync_state: store.clone(),
            peers: store.clone(),
            region_colors: store.clone(),
            presence: Arc::new(presence(
                Arc::new(NoDiscovery),
                store.clone(),
                store.clone(),
            )),
            sync_session: Arc::default(),
            sync: Arc::new(SyncService::new(
                store.clone(),
                store.clone(),
                store.clone(),
                store.clone(),
                store.clone(),
            )),
            stem_store: None,
            stem_jobs: None,
            models: None,
            unpacker: None,
            stems,
            waveforms: store,
            bookmarks,
            playback,
            hub,
            clock,
            analysis,
            analysis_queue,
            accounts: None,
            api_tokens: None,
            uploads: None,
            owner_token: None,
            setup_closed: false,
        }
    }

    /// How writing audio has to treat the card.
    pub(crate) fn card_use(&self) -> CardUse {
        self.unpacker
            .as_ref()
            .map(|unpacker| unpacker.card())
            .unwrap_or_default()
    }

    /// Announces this server and finds others with `discovery` instead of not at all. Before
    /// the network endpoint is announced.
    pub fn with_discovery(mut self, discovery: Arc<dyn PeerDiscovery>) -> Self {
        self.presence = Arc::new(presence(
            discovery,
            self.peers.clone(),
            self.sync_state.clone(),
        ));
        self
    }

    /// Accepts uploads into the store.
    pub fn with_uploads(mut self, uploads: UploadStore) -> Self {
        self.uploads = Some(Arc::new(uploads));
        self
    }

    /// Takes and gives stem packages, keeping the stem files in the store.
    pub fn with_stems(mut self, stems: StemStore) -> Self {
        self.stem_store = Some(Arc::new(stems));
        self
    }

    /// Unpacks new audio into the cache; needed before `with_stem_analysis`.
    pub fn with_unpacked(mut self, cache: Arc<UnpackedCache>) -> Self {
        self.unpacker = Some(Arc::new(UnpackQueue::start(
            cache,
            self.media.clone(),
            self.stem_repository.clone(),
        )));
        self
    }

    /// Analyses recordings into stems with the separator; needs `with_stems` first.
    pub fn with_stem_analysis(mut self, separator: Arc<dyn StemSeparator>) -> Self {
        self.stem_jobs = self.stem_store.clone().map(|store| {
            Arc::new(StemJobs::start(
                separator,
                JobContext {
                    recordings: self.recordings.clone(),
                    media: self.media.clone(),
                    stem_repository: self.stem_repository.clone(),
                    stems: self.stems.clone(),
                    store,
                    playback: self.playback.clone(),
                    broadcast: self.hub.clone(),
                    unpacker: self.unpacker.clone(),
                },
            ))
        });
        self
    }

    /// Downloads the models of `entries` into `directory` and deletes them there.
    /// `delivered_card` says that the libraries of the graphics card came with the
    /// program.
    pub fn with_models(
        mut self,
        entries: Vec<ModelEntry>,
        directory: &Path,
        delivered_card: bool,
    ) -> Self {
        self.models = Some(Arc::new(Models::new(
            entries,
            ModelFiles::new(directory),
            self.hub.clone(),
            delivered_card,
        )));
        self
    }

    /// Accepts API tokens and lets signed-in users make them; only useful with accounts.
    pub fn with_api_tokens(mut self, api_tokens: Arc<ApiTokenService>) -> Self {
        self.api_tokens = Some(api_tokens);
        self
    }

    /// Accepts the token as the owner of the machine.
    pub fn with_owner_token(mut self, token: &str) -> Self {
        self.owner_token = Some(token.into());
        self
    }

    /// Never offers or accepts the set-up of the first admin.
    pub fn without_setup(mut self) -> Self {
        self.setup_closed = true;
        self
    }

    /// Requires sign-in (or guest access) and checks the rights of every action.
    pub fn with_accounts(mut self, accounts: Arc<AccountService>) -> Self {
        self.accounts = Some(accounts);
        self
    }
}

/// Passes every notice on to all receivers.
struct Fanout(Vec<Arc<dyn PlaybackBroadcast>>);

impl PlaybackBroadcast for Fanout {
    fn state_changed(&self, state: &veltrunox_core::PlaybackState) {
        self.0.iter().for_each(|target| target.state_changed(state));
    }

    fn bookmarks_changed(&self, recording: veltrunox_core::RecordingId) {
        self.0
            .iter()
            .for_each(|target| target.bookmarks_changed(recording));
    }

    fn analysis_changed(&self, recording: veltrunox_core::RecordingId) {
        self.0
            .iter()
            .for_each(|target| target.analysis_changed(recording));
    }

    fn library_changed(&self) {
        self.0.iter().for_each(|target| target.library_changed());
    }

    fn stems_changed(&self, recording: veltrunox_core::RecordingId) {
        self.0
            .iter()
            .for_each(|target| target.stems_changed(recording));
    }
}

fn presence(
    discovery: Arc<dyn PeerDiscovery>,
    peers: Arc<dyn PeerRepository>,
    state: Arc<dyn SyncStateRepository>,
) -> NetworkPresence {
    NetworkPresence::new(
        discovery,
        peers,
        state,
        own_name(),
        veltrunox_protocol::SYNC_FORMAT_VERSION,
    )
}
