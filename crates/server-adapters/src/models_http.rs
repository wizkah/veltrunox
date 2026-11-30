//! Endpoints for the models of the analysis (ADR-018).

use crate::{
    access::Caller,
    http::{ApiError, blocking},
    model_downloads::Models,
    state::AppState,
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post},
};
use std::sync::Arc;
use veltrunox_core::{Capability, Reason, Refusal, SplitModel};
use veltrunox_protocol::{
    MODEL_DOWNLOAD_PATH, MODEL_PATH, MODELS_PATH, ModelDto, ModelListDto, ModelStateDto,
};
use veltrunox_server_app::{DownloadFailure, ModelError, ModelState, ModelStatus};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(MODELS_PATH, get(list))
        .route(MODEL_PATH, delete(remove))
        .route(MODEL_DOWNLOAD_PATH, post(download).delete(cancel))
}

impl From<ModelError> for ApiError {
    fn from(error: ModelError) -> Self {
        let status = match error {
            ModelError::Unknown => StatusCode::NOT_FOUND,
            ModelError::Installed
            | ModelError::Downloading
            | ModelError::NotDownloading
            | ModelError::InUse => StatusCode::CONFLICT,
            ModelError::Storage(_) => return Self::Internal,
        };
        Self::Refused(status, error.reason())
    }
}

fn models_of(app: &AppState) -> Result<Arc<Models>, ApiError> {
    app.models.clone().ok_or_else(|| {
        ApiError::Refused(
            StatusCode::SERVICE_UNAVAILABLE,
            Reason::coded(
                "models_unavailable",
                "this server cannot download models of the analysis",
            ),
        )
    })
}

fn model_of(id: &str) -> Result<SplitModel, ApiError> {
    SplitModel::from_id(id).ok_or_else(|| ModelError::Unknown.into())
}

async fn list(State(app): State<AppState>, caller: Caller) -> Result<Json<ModelListDto>, ApiError> {
    caller.require(Capability::ManageModels)?;
    let Some(models) = app.models.clone() else {
        return Ok(Json(ModelListDto {
            available: false,
            models: Vec::new(),
        }));
    };
    blocking(move || {
        Ok(Json(ModelListDto {
            available: true,
            models: models.service.list().into_iter().map(model_dto).collect(),
        }))
    })
    .await
}

fn model_dto(status: ModelStatus) -> ModelDto {
    let state = match status.state {
        ModelState::Absent => ModelStateDto::NotInstalled,
        ModelState::Downloading { received } => ModelStateDto::Downloading { received },
        ModelState::Installed => ModelStateDto::Installed,
        ModelState::Failed(failure) => ModelStateDto::Failed {
            code: failure_code(failure).to_owned(),
        },
    };
    ModelDto {
        id: status.entry.model.id().to_owned(),
        bytes: status.entry.bytes,
        source: status.entry.url,
        terms: status.entry.terms.id().to_owned(),
        state,
    }
}

fn failure_code(failure: DownloadFailure) -> &'static str {
    match failure {
        DownloadFailure::Network => "model_download_failed",
        DownloadFailure::Checksum => "model_checksum_wrong",
        DownloadFailure::Storage => "storage_failed",
        DownloadFailure::Cancelled => "model_download_cancelled",
    }
}

async fn download(
    State(app): State<AppState>,
    caller: Caller,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    caller.require(Capability::ManageModels)?;
    let models = models_of(&app)?;
    let model = model_of(&id)?;
    blocking(move || {
        models.download(model)?;
        Ok(StatusCode::ACCEPTED)
    })
    .await
}

async fn cancel(
    State(app): State<AppState>,
    caller: Caller,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    caller.require(Capability::ManageModels)?;
    models_of(&app)?.service.cancel(model_of(&id)?)?;
    Ok(StatusCode::ACCEPTED)
}

async fn remove(
    State(app): State<AppState>,
    caller: Caller,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    caller.require(Capability::ManageModels)?;
    let models = models_of(&app)?;
    let model = model_of(&id)?;
    let needed = app
        .stem_jobs
        .as_ref()
        .is_some_and(|jobs| jobs.splits_with(model));
    blocking(move || {
        models.delete(model, needed)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}
