//! Endpoints for the stems of a recording (ADR-015).

use crate::{
    access::Caller,
    http::{ApiError, blocking},
    paced::{CardUse, Pacer},
    state::AppState,
    stem_analysis::{Job, JobState, StemTask, stored_structure},
    stem_package::{PackageError, StemStore},
    upload::write_paced,
};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::IntoResponse,
    routing::{get, post, put},
};
use futures_util::StreamExt;
use serde::Deserialize;
use std::sync::Arc;
use std::time::Instant;
use tokio::io::AsyncWriteExt;
use veltrunox_core::{Capability, Reason, RecordingId, Refusal};
use veltrunox_core::{SplitModel, StemSource};
use veltrunox_protocol::{
    ImportedStemsDto, PackageRecordingDto, STEM_ANALYSIS_PATH, STEM_PACKAGE_PATH,
    STEM_PACKAGES_PATH, STEM_REGIONS_PATH, STEM_SELECTION_PATH, STEM_WAVEFORM_LEVEL_PATH,
    STEM_WAVEFORM_PATH, STEMS_PATH, SelectStemsDto, StemAnalysisDto, StemDto, StemListDto,
    WaveformInfoDto, peaks_to_bytes, waveform_info_to_dto,
};
use veltrunox_server_app::{Stem, StemError, list_recordings};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(STEM_PACKAGES_PATH, post(import_package))
        .route(STEMS_PATH, get(stems).delete(remove_stems))
        .route(STEM_SELECTION_PATH, put(select_stems))
        .route(STEM_PACKAGE_PATH, get(export_package))
        .route(STEM_ANALYSIS_PATH, post(analyse))
        .route(STEM_REGIONS_PATH, post(create_regions))
        .route(STEM_WAVEFORM_PATH, get(waveform_info))
        .route(STEM_WAVEFORM_LEVEL_PATH, get(waveform_level))
}

fn store_of(app: &AppState) -> Result<Arc<StemStore>, ApiError> {
    app.stem_store.clone().ok_or_else(|| {
        ApiError::Refused(
            StatusCode::SERVICE_UNAVAILABLE,
            Reason::coded("stems_unavailable", "stems are not set up on this server"),
        )
    })
}

impl From<PackageError> for ApiError {
    fn from(error: PackageError) -> Self {
        match error {
            PackageError::Invalid(_) => Self::Refused(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                Reason::coded("stems_package_invalid", &error.to_string()),
            ),
            PackageError::Io(_) => Self::Internal,
        }
    }
}

impl From<StemError> for ApiError {
    fn from(error: StemError) -> Self {
        let status = match error {
            StemError::UnknownRecording => StatusCode::NOT_FOUND,
            StemError::LengthMismatch | StemError::RateMismatch => StatusCode::UNPROCESSABLE_ENTITY,
            StemError::Storage(_) | StemError::Bookmark(_) => return Self::Internal,
        };
        Self::Refused(status, error.reason())
    }
}

async fn import_package(
    State(app): State<AppState>,
    caller: Caller,
    body: Body,
) -> Result<Json<ImportedStemsDto>, ApiError> {
    caller.require(Capability::ManageRecordings)?;
    let store = store_of(&app)?;
    let received = store.temporary_file("zip");
    receive(body, received.path(), store.max_bytes(), app.card_use()).await?;
    blocking(move || {
        let imported = install_package(&app, &store, received.path())?;
        Ok(Json(ImportedStemsDto {
            recording: imported.recording.id.value(),
            title: imported.recording.title.as_str().to_owned(),
            stems: imported.stems as u32,
            regions_added: imported.regions_added as u32,
        }))
    })
    .await
}

/// Gives the recording the package names the stem set in it. Blocking.
pub(crate) fn install_package(
    app: &AppState,
    store: &StemStore,
    file: &std::path::Path,
) -> Result<veltrunox_server_app::ImportedStems, ApiError> {
    let package = store.read(file)?;
    let imported = {
        let _guard = store.lock();
        let set = store.keep(&package)?;
        app.stems
            .install(&package.content_hash, &set, &package.structure)
    };
    // Replaced stems, or the files of a refused package, are not referred to any more.
    let _ = store.sweep(app.stem_repository.as_ref());
    let imported = imported?;
    if let Some(unpacker) = &app.unpacker {
        unpacker.enqueue(imported.recording.id);
    }
    app.playback
        .reload_mix(imported.recording.id)
        .map_err(|_| ApiError::Internal)?;
    Ok(imported)
}

async fn receive(
    body: Body,
    path: &std::path::Path,
    limit: u64,
    card: CardUse,
) -> Result<(), ApiError> {
    let mut file = tokio::fs::File::create(path)
        .await
        .map_err(|_| ApiError::Internal)?;
    let mut received = 0_u64;
    let mut pacer = Pacer::new(card, Instant::now());
    let mut chunks = body.into_data_stream();
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk.map_err(|_| {
            ApiError::Refused(
                StatusCode::BAD_REQUEST,
                Reason::coded("upload_interrupted", "the upload was interrupted"),
            )
        })?;
        received += chunk.len() as u64;
        if received > limit {
            let megabytes = limit >> 20;
            return Err(ApiError::Refused(
                StatusCode::PAYLOAD_TOO_LARGE,
                Reason::with_args(
                    &format!("the file is larger than the limit of {megabytes} MB"),
                    "file_too_large",
                    vec![megabytes],
                ),
            ));
        }
        write_paced(&mut file, &chunk, &mut pacer).await?;
    }
    file.flush().await.map_err(|_| ApiError::Internal)
}

async fn stems(
    State(app): State<AppState>,
    caller: Caller,
    Path(recording): Path<u64>,
) -> Result<Json<StemListDto>, ApiError> {
    let _ = &caller;
    let id = RecordingId::new(recording);
    let jobs = app.stem_jobs.clone();
    let (set, structure_set, sources) = blocking(move || {
        let set = app.stems.stem_set(id).map_err(|_| ApiError::Internal)?;
        let structure_set = app
            .stems
            .structure_set(id)
            .map_err(|_| ApiError::Internal)?;
        let sources = app.stems.stem_sources(id).map_err(|_| ApiError::Internal)?;
        Ok((set, structure_set, sources))
    })
    .await?;
    let job = jobs.as_ref().and_then(|jobs| jobs.state(id));
    let (split_models, finds_structure) = jobs.as_ref().map_or_else(Default::default, |jobs| {
        let separator = jobs.separator();
        (separator.splittable(), separator.finds_structure())
    });
    let regions_available = structure_set
        .as_ref()
        .is_some_and(|set| finds_structure || stored_structure(set).is_some());
    let creating_regions = matches!(
        job,
        Some(Job {
            task: StemTask::Regions,
            ..
        })
    );
    let analysis = match job.map(|job| job.state) {
        None => StemAnalysisDto::None,
        Some(JobState::Queued) => StemAnalysisDto::Queued,
        Some(JobState::Running(percent)) => StemAnalysisDto::Running { percent },
        Some(JobState::Failed(code)) => StemAnalysisDto::Failed {
            code: code.to_owned(),
        },
    };
    Ok(Json(StemListDto {
        analysis_available: jobs.is_some(),
        analysis,
        creating_regions,
        sets: sources
            .all
            .iter()
            .map(|source| source.as_str().to_owned())
            .collect(),
        selected: sources.selected.map(|source| source.as_str().to_owned()),
        split_models: split_models
            .iter()
            .map(|model| model.id().to_owned())
            .collect(),
        regions_available,
        finds_structure,
        stems: set
            .stems
            .iter()
            .map(|stem| StemDto {
                name: stem.name.as_str().to_owned(),
                key: stem
                    .path
                    .file_stem()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                length_ms: stem.length.value(),
            })
            .collect(),
    }))
}

#[derive(Deserialize)]
struct AnalyseQuery {
    /// The model to split with; the default one if not said.
    model: Option<String>,
}

impl AnalyseQuery {
    fn model(&self) -> Result<SplitModel, ApiError> {
        let Some(id) = &self.model else {
            return Ok(SplitModel::default());
        };
        SplitModel::from_id(id).ok_or_else(|| {
            ApiError::Refused(
                StatusCode::BAD_REQUEST,
                Reason::coded("stems_model_unknown", "there is no such separation model"),
            )
        })
    }
}

async fn analyse(
    State(app): State<AppState>,
    caller: Caller,
    Path(recording): Path<u64>,
    Query(query): Query<AnalyseQuery>,
) -> Result<StatusCode, ApiError> {
    caller.require(Capability::ManageRecordings)?;
    let model = query.model()?;
    let jobs = app.stem_jobs.clone().ok_or_else(no_program)?;
    if !jobs.separator().splittable().contains(&model) {
        return Err(ApiError::Refused(
            StatusCode::CONFLICT,
            Reason::coded(
                "stems_model_not_installed",
                "the separation model is not installed",
            ),
        ));
    }
    let id = RecordingId::new(recording);
    let known = blocking(move || {
        Ok(list_recordings(app.recordings.as_ref())
            .map_err(|_| ApiError::Internal)?
            .iter()
            .any(|recording| recording.id == id))
    })
    .await?;
    if !known {
        return Err(ApiError::NotFound);
    }
    jobs.enqueue(id, StemTask::Split(model));
    Ok(StatusCode::ACCEPTED)
}

/// Creates regions from the structure of the stems. A structure found before is used again.
/// While a split of the recording waits or runs, the job is queued behind it, so that it
/// finds the structure in the new stems.
async fn create_regions(
    State(app): State<AppState>,
    caller: Caller,
    Path(recording): Path<u64>,
) -> Result<StatusCode, ApiError> {
    caller.require(Capability::ManageRecordings)?;
    let id = RecordingId::new(recording);
    let jobs = app.stem_jobs.clone();
    let splitting = jobs.as_ref().is_some_and(|jobs| {
        matches!(
            jobs.split_state(id),
            Some(JobState::Queued | JobState::Running(_))
        )
    });
    if !splitting {
        let found = blocking(move || {
            let Some(set) = app
                .stems
                .structure_set(id)
                .map_err(|_| ApiError::Internal)?
            else {
                return Ok(None);
            };
            let Some((structure, analysis)) = stored_structure(&set) else {
                return Ok(Some(false));
            };
            app.stems.add_structure(id, &set, &structure, analysis)?;
            Ok(Some(true))
        })
        .await?;
        match found {
            None => return Err(ApiError::NotFound),
            Some(true) => return Ok(StatusCode::NO_CONTENT),
            Some(false) => {}
        }
    }
    let jobs = jobs.ok_or_else(no_program)?;
    if !jobs.separator().finds_structure() {
        return Err(structure_unavailable());
    }
    jobs.enqueue(id, StemTask::Regions);
    Ok(StatusCode::ACCEPTED)
}

fn structure_unavailable() -> ApiError {
    ApiError::Refused(
        StatusCode::SERVICE_UNAVAILABLE,
        Reason::coded(
            "stems_structure_unavailable",
            "nothing installed finds the song structure",
        ),
    )
}

fn no_program() -> ApiError {
    ApiError::Refused(
        StatusCode::SERVICE_UNAVAILABLE,
        Reason::coded(
            "stems_analysis_unavailable",
            "no analysis program is set up on this server",
        ),
    )
}

#[derive(Deserialize)]
struct RemoveQuery {
    /// The set to remove; all of them if not said.
    model: Option<String>,
}

fn source_of(name: &str) -> Result<StemSource, ApiError> {
    StemSource::new(name).map_err(|_| ApiError::NotFound)
}

async fn remove_stems(
    State(app): State<AppState>,
    caller: Caller,
    Path(recording): Path<u64>,
    Query(query): Query<RemoveQuery>,
) -> Result<StatusCode, ApiError> {
    caller.require(Capability::ManageRecordings)?;
    let store = store_of(&app)?;
    let source = query.model.as_deref().map(source_of).transpose()?;
    blocking(move || {
        let id = RecordingId::new(recording);
        app.stems
            .remove(id, source.as_ref())
            .map_err(|_| ApiError::Internal)?;
        app.playback
            .reload_mix(id)
            .map_err(|_| ApiError::Internal)?;
        let _ = store.sweep(app.stem_repository.as_ref());
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

/// Changes which stems play, so it needs the right that the mix needs.
async fn select_stems(
    State(app): State<AppState>,
    caller: Caller,
    Path(recording): Path<u64>,
    Json(wanted): Json<SelectStemsDto>,
) -> Result<StatusCode, ApiError> {
    caller.require(Capability::PlayControl)?;
    let source = source_of(&wanted.model)?;
    blocking(move || {
        let id = RecordingId::new(recording);
        if !app
            .stems
            .select(id, &source)
            .map_err(|_| ApiError::Internal)?
        {
            return Err(ApiError::NotFound);
        }
        app.playback
            .reload_mix(id)
            .map_err(|_| ApiError::Internal)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

async fn export_package(
    State(app): State<AppState>,
    caller: Caller,
    Path(recording): Path<u64>,
) -> Result<impl IntoResponse, ApiError> {
    let _ = &caller;
    let store = store_of(&app)?;
    let id = RecordingId::new(recording);
    let bytes = blocking(move || {
        let title = list_recordings(app.recordings.as_ref())
            .map_err(|_| ApiError::Internal)?
            .into_iter()
            .find(|known| known.id == id)
            .ok_or(ApiError::NotFound)?
            .title;
        let content_hash = app
            .media
            .content_hash(id)
            .map_err(|_| ApiError::Internal)?
            .ok_or(ApiError::NotFound)?;
        // Held so that no replaced file is swept away while it is read.
        let _guard = store.lock();
        let set = app.stems.stem_set(id).map_err(|_| ApiError::Internal)?;
        if set.stems.is_empty() {
            return Err(ApiError::NotFound);
        }
        let written = store.write(
            PackageRecordingDto {
                content_hash,
                title: title.as_str().to_owned(),
            },
            &set,
        )?;
        std::fs::read(written.path()).map_err(|_| ApiError::Internal)
    })
    .await?;
    Ok(([(header::CONTENT_TYPE, "application/zip")], bytes))
}

fn stem_at(app: &AppState, recording: u64, index: usize) -> Result<Stem, ApiError> {
    app.stems
        .stem_set(RecordingId::new(recording))
        .map_err(|_| ApiError::Internal)?
        .stems
        .into_iter()
        .nth(index)
        .ok_or(ApiError::NotFound)
}

async fn waveform_info(
    State(app): State<AppState>,
    caller: Caller,
    Path((recording, index)): Path<(u64, usize)>,
) -> Result<Json<WaveformInfoDto>, ApiError> {
    let _ = &caller;
    let stem = blocking(move || stem_at(&app, recording, index)).await?;
    Ok(Json(waveform_info_to_dto(stem.length, &stem.waveform)))
}

async fn waveform_level(
    State(app): State<AppState>,
    caller: Caller,
    Path((recording, index, level)): Path<(u64, usize, usize)>,
) -> Result<impl IntoResponse, ApiError> {
    let _ = &caller;
    let stem = blocking(move || stem_at(&app, recording, index)).await?;
    let found = stem.waveform.levels.get(level).ok_or(ApiError::NotFound)?;
    Ok((
        [(header::CONTENT_TYPE, "application/octet-stream")],
        peaks_to_bytes(&found.peaks),
    ))
}
