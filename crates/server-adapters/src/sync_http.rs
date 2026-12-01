//! HTTP endpoints of the library sync (ADR-019): what another server needs to read and write
//! the library of this one. Every endpoint needs the capability to sync, which only an admin
//! and a sync token have.

use crate::{
    access::Caller,
    http::{ApiError, blocking},
    state::AppState,
};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use veltrunox_core::{Capability, Reason};
use veltrunox_protocol::{
    DeletedRecordingDto, SYNC_DONE_PATH, SYNC_FORMAT_VERSION, SYNC_MANIFEST_PATH, SyncDoneDto,
    SyncManifestDto, sync_recording_to_dto,
};
use veltrunox_server_app::Counterpart;

const MAX_PEER_NAME_CHARS: usize = 64;
const MAX_INSTANCE_CHARS: usize = 64;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(SYNC_MANIFEST_PATH, get(manifest))
        .route(SYNC_DONE_PATH, post(done))
}

/// The library as a sync compares it, with the time of this server.
async fn manifest(
    State(app): State<AppState>,
    caller: Caller,
) -> Result<Json<SyncManifestDto>, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    let sync = app.sync.clone();
    let library = blocking(move || sync.library().map_err(|_| ApiError::Internal)).await?;
    Ok(Json(SyncManifestDto {
        format_version: SYNC_FORMAT_VERSION,
        instance_id: library.instance_id,
        server_time_ms: library.server_time_ms,
        recordings: library
            .recordings
            .iter()
            .filter_map(|(hash, side)| sync_recording_to_dto(hash, side))
            .collect(),
        deleted: library
            .deleted
            .into_iter()
            .map(|(hash, deleted_ms)| DeletedRecordingDto { hash, deleted_ms })
            .collect(),
    }))
}

/// The sender completed a sync with this server: it is a known counterpart from now on.
async fn done(
    State(app): State<AppState>,
    caller: Caller,
    Json(body): Json<SyncDoneDto>,
) -> Result<StatusCode, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    let name = body.name.trim().to_owned();
    let valid = !name.is_empty()
        && name.chars().count() <= MAX_PEER_NAME_CHARS
        && !body.instance_id.is_empty()
        && body.instance_id.chars().count() <= MAX_INSTANCE_CHARS;
    if !valid {
        return Err(ApiError::Refused(
            StatusCode::BAD_REQUEST,
            Reason::coded(
                "invalid_sync_peer",
                "the name or identity of the peer is not valid",
            ),
        ));
    }
    let sync = app.sync.clone();
    blocking(move || {
        if sync.instance_id().map_err(|_| ApiError::Internal)? == body.instance_id {
            return Err(ApiError::Refused(
                StatusCode::BAD_REQUEST,
                Reason::coded("sync_with_itself", "a server cannot sync with itself"),
            ));
        }
        sync.record_sync(&Counterpart {
            instance_id: body.instance_id,
            name,
            synced_until_ms: body.synced_until_ms,
        })
        .map_err(|_| ApiError::Internal)
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
