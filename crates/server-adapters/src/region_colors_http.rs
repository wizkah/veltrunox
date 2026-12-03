//! The colours of regions by the start of their name, one list per server.

use crate::{
    access::Caller,
    http::{ApiError, blocking},
    state::AppState,
};
use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use veltrunox_core::{Capability, Reason};
use veltrunox_protocol::{
    REGION_COLORS_PATH, RegionColorsDto, region_colors_from_dto, region_colors_to_dto,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route(REGION_COLORS_PATH, get(list).put(replace))
}

/// Everybody who sees the regions sees their colours.
async fn list(
    State(app): State<AppState>,
    caller: Caller,
) -> Result<Json<RegionColorsDto>, ApiError> {
    let _ = &caller;
    blocking(move || {
        let colors = app
            .region_colors
            .region_colors()
            .map_err(|_| ApiError::Internal)?;
        Ok(Json(region_colors_to_dto(&colors)))
    })
    .await
}

/// Replaces the whole list; the clients are told to read it again.
async fn replace(
    State(app): State<AppState>,
    caller: Caller,
    Json(body): Json<RegionColorsDto>,
) -> Result<Json<RegionColorsDto>, ApiError> {
    caller.require(Capability::ManageRecordings)?;
    let colors = region_colors_from_dto(&body).map_err(|error| {
        ApiError::Refused(
            StatusCode::BAD_REQUEST,
            Reason::coded("region_colors_invalid", &error.to_string()),
        )
    })?;
    blocking(move || {
        app.region_colors
            .set_region_colors(&colors)
            .map_err(|_| ApiError::Internal)?;
        app.hub.region_colors_changed();
        Ok(Json(region_colors_to_dto(&colors)))
    })
    .await
}
