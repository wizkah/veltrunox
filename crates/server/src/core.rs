//! Wires the adapters to one running core: library, playback, analysis, accounts.

use crate::{config::Config, graphics_card};
use std::{error::Error, path::PathBuf, sync::Arc};
use veltrunox_core::{CatalogueModel, ModelEntry, RecordingTitle, model_catalogue};
use veltrunox_server_adapters::{
    AppState, Argon2Hasher, AudioFiles, AudioPlayback, ChosenSeparator, ProgramSeparator,
    RandomTokens, SqliteStore, StemStore, SystemClock, SystemWallClock, UnpackedCache, UploadStore,
    import_directory, physical_memory, system_volume, watch_end,
};
use veltrunox_server_app::{AccountService, ApiTokenService, RecordingRepository};

const DATABASE_FILE: &str = "veltrunox.db";

/// What an empty library starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seed {
    /// Two recordings without audio, so a fresh server shows something.
    Samples,
    Nothing,
}

/// Opens the database in the data directory, creating both as needed.
pub fn open_store(config: &Config) -> Result<Arc<SqliteStore>, Box<dyn Error>> {
    std::fs::create_dir_all(&config.data_dir)?;
    Ok(Arc::new(SqliteStore::open(
        &config.data_dir.join(DATABASE_FILE),
    )?))
}

/// Starts playback and analysis. Needs a Tokio runtime to be entered; the
/// background tasks live as long as that runtime.
pub fn start_core(config: &Config, seed: Seed) -> Result<AppState, Box<dyn Error>> {
    let store = open_store(config)?;
    let imported = match &config.media_dir {
        Some(directory) => import_directory(directory, store.as_ref())?,
        None => Vec::new(),
    };
    if config.media_dir.is_some() {
        println!("imported {} new audio file(s)", imported.len());
    }
    if seed == Seed::Samples {
        add_sample_recordings_if_empty(store.as_ref())?;
    }

    let clock = Arc::new(SystemClock::new());
    let catalog = store.clone();
    let store_for_uploads = store.clone();
    let store_for_stems = store.clone();
    let analyses = store.clone();
    let stem_sets = store.clone();
    let accounts = Arc::new(AccountService::new(
        store.clone(),
        store.clone(),
        Arc::new(Argon2Hasher::new()),
        Arc::new(RandomTokens),
        Arc::new(SystemWallClock),
    )?);
    let api_tokens = Arc::new(ApiTokenService::new(
        store.clone(),
        Arc::new(RandomTokens),
        Arc::new(SystemWallClock),
    ));
    let audio_clock = clock.clone();
    let volume = system_volume(config.audio_device.as_deref());
    let cache = Arc::new(UnpackedCache::open(
        &config.cache_directory(),
        config.cache_limit_bytes,
    )?);
    let playback_cache = cache.clone();
    let app = AppState::with_audio(store, clock, volume, |hooks| {
        Arc::new(AudioPlayback::start(
            config.audio_device.clone(),
            volume,
            AudioFiles {
                media: catalog,
                stems: stem_sets,
                cache: playback_cache,
            },
            analyses,
            audio_clock,
            hooks,
        ))
    })
    .with_accounts(accounts)
    .with_api_tokens(api_tokens)
    .with_uploads(UploadStore::open(
        &config.upload_directory(),
        config.max_upload_bytes,
        store_for_uploads.as_ref(),
    )?)
    .with_stems(StemStore::open(
        &config.stem_directory(),
        config.max_upload_bytes,
        store_for_stems.as_ref(),
    )?)
    .with_unpacked(cache);
    if let Some(unpacker) = &app.unpacker {
        imported.into_iter().for_each(|id| unpacker.enqueue(id));
    }
    let app = match stem_separator(config) {
        Some(separator) => app.with_stem_analysis(Arc::new(separator)),
        None => app,
    };
    let downloadable = downloadable_models(config);
    let app = if downloadable.is_empty() {
        app
    } else {
        let card =
            delivered_analyzer(config).is_some_and(|program| graphics_card::delivered(&program));
        app.with_models(downloadable, &config.model_directory(), card)
    };
    watch_end(&app);
    queue_pending_analyses(&app);
    Ok(app)
}

/// The analysis program that comes with the running one, if it is there.
fn delivered_analyzer(config: &Config) -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    config.delivered_analyzer(program.parent()?)
}

/// The models of the catalogue that the delivered analysis program can use; only these are
/// offered for download.
pub fn downloadable_models(config: &Config) -> Vec<ModelEntry> {
    let Some(program) = delivered_analyzer(config) else {
        return Vec::new();
    };
    let memory = physical_memory();
    model_catalogue()
        .into_iter()
        .filter(|entry| match entry.model {
            CatalogueModel::GraphicsCard => graphics_card::usable(memory),
            model => ChosenSeparator::has_graph(&program, model),
        })
        .filter(|entry| entry.model.fits_in(memory))
        .collect()
}

/// The programs that split recordings into stems, if there is any.
fn stem_separator(config: &Config) -> Option<ChosenSeparator> {
    let installed = config.stem_analysis_program().map(|found| {
        let program = ProgramSeparator::new(&found.program).with_script(found.script.as_deref());
        // A configured program may keep its models anywhere.
        if config.analysis_program.is_some() {
            program
        } else {
            program.with_installation(&config.analysis_directory())
        }
    });
    let models = config.model_directory();
    let delivered = delivered_analyzer(config);
    (installed.is_some() || delivered.is_some()).then(|| {
        let delivered = delivered
            .as_deref()
            .map(|program| (program, models.as_path()));
        ChosenSeparator::new(delivered, installed).with_memory(physical_memory())
    })
}

/// Analyses what has no result yet; they run one after the other in the background.
fn queue_pending_analyses(app: &AppState) {
    match app.analysis.unanalysed() {
        Ok(pending) => pending
            .into_iter()
            .for_each(|id| app.analysis_queue.enqueue(id)),
        Err(error) => eprintln!("cannot list recordings to analyse: {error}"),
    }
}

/// Placeholder until upload exists: an empty library would leave nothing to play.
fn add_sample_recordings_if_empty(store: &dyn RecordingRepository) -> Result<(), Box<dyn Error>> {
    if !store.list()?.is_empty() {
        return Ok(());
    }
    for title in ["Soundcheck", "Verse and chorus run-through"] {
        store.add(RecordingTitle::new(title)?)?;
    }
    Ok(())
}
