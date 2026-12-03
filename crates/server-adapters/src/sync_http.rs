//! HTTP endpoints of the library sync (ADR-019): what another server needs to read and write
//! the library of this one. Every endpoint needs the capability to sync, which only an admin
//! and a sync token have.

use crate::http::remove_recording;
use crate::upload::is_sha256;
use crate::{
    access::Caller,
    http::{ApiError, blocking},
    state::AppState,
};
use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    response::Response,
    routing::{get, post},
};
use tokio::io::AsyncReadExt;
use veltrunox_core::{
    Capability, NewBookmarks, NewLabel, NewRegion, Reason, RecordingState, StemSource,
};
use veltrunox_protocol::{
    DeletedRecordingDto, FILE_NAME_HEADER, PackageRecordingDto, SYNC_AUDIO_PATH, SYNC_DELETE_PATH,
    SYNC_DONE_PATH, SYNC_FORMAT_VERSION, SYNC_MANIFEST_PATH, SYNC_RECORDING_PATH, SYNC_STEMS_PATH,
    SyncApplyDto, SyncDeleteDto, SyncDoneDto, SyncManifestDto, SyncRecordingDto,
    recording_state_from_dto, sync_recording_to_dto,
};
use veltrunox_server_app::{Counterpart, PlaybackBroadcast};

const MAX_PEER_NAME_CHARS: usize = 64;
const MAX_INSTANCE_CHARS: usize = 64;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(SYNC_MANIFEST_PATH, get(manifest))
        .route(SYNC_AUDIO_PATH, get(audio))
        .route(SYNC_RECORDING_PATH, get(recording).put(apply))
        .route(SYNC_DELETE_PATH, post(delete))
        .route(SYNC_STEMS_PATH, get(stems))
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

/// The audio file of the recording with this hash, streamed. Its name comes back in a header,
/// so that the receiver knows the format.
async fn audio(
    State(app): State<AppState>,
    caller: Caller,
    Path(hash): Path<String>,
) -> Result<Response, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    if !is_sha256(&hash) {
        return Err(ApiError::NotFound);
    }
    let media = app.media.clone();
    let found = blocking(move || {
        let Some(recording) = media
            .recording_by_hash(&hash.to_ascii_lowercase())
            .map_err(|_| ApiError::Internal)?
        else {
            return Ok(None);
        };
        let path = media
            .media_path(recording.id)
            .map_err(|_| ApiError::Internal)?;
        Ok(path.map(|path| (recording.title, path)))
    })
    .await?;
    let (title, path) = found.ok_or(ApiError::NotFound)?;
    let file = tokio::fs::File::open(&path)
        .await
        .map_err(|_| ApiError::NotFound)?;
    let length = file.metadata().await.map_err(|_| ApiError::Internal)?.len();
    let name = match path.extension().and_then(|extension| extension.to_str()) {
        Some(extension) => format!("{}.{extension}", title.as_str()),
        None => title.as_str().to_owned(),
    };
    Ok(file_response(
        file,
        length,
        (),
        "application/octet-stream",
        &name,
    ))
}

/// Streams the file; `keep` lives until the last byte was sent (a temporary file, for one).
fn file_response(
    file: tokio::fs::File,
    length: u64,
    keep: impl Send + 'static,
    content_type: &'static str,
    name: &str,
) -> Response {
    let stream = futures_util::stream::unfold((file, keep), |(mut file, keep)| async move {
        let mut buffer = vec![0_u8; 1 << 16];
        match file.read(&mut buffer).await {
            Ok(0) => None,
            Ok(read) => {
                buffer.truncate(read);
                Some((Ok::<_, std::io::Error>(Bytes::from(buffer)), (file, keep)))
            }
            Err(error) => Some((Err(error), (file, keep))),
        }
    });
    let mut response = Response::new(Body::from_stream(stream));
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(length));
    if let Ok(value) = HeaderValue::from_str(&percent_encode(name)) {
        headers.insert(FILE_NAME_HEADER, value);
    }
    response
}

/// One recording of the library with its state and times.
async fn recording(
    State(app): State<AppState>,
    caller: Caller,
    Path(hash): Path<String>,
) -> Result<Json<SyncRecordingDto>, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    let sync = app.sync.clone();
    let library = blocking(move || sync.library().map_err(|_| ApiError::Internal)).await?;
    let side = library.recordings.get(&hash).ok_or(ApiError::NotFound)?;
    sync_recording_to_dto(&hash, side)
        .map(Json)
        .ok_or(ApiError::NotFound)
}

/// One stem set of the recording as a package, the one that `STEM_PACKAGES_PATH` takes in.
async fn stems(
    State(app): State<AppState>,
    caller: Caller,
    Path((hash, source)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    if !is_sha256(&hash) {
        return Err(ApiError::NotFound);
    }
    let source = StemSource::new(&source).map_err(|_| ApiError::NotFound)?;
    let store = app.stem_store.clone().ok_or_else(|| {
        ApiError::Refused(
            StatusCode::SERVICE_UNAVAILABLE,
            Reason::coded("stems_unavailable", "stems are not set up on this server"),
        )
    })?;
    let written = blocking(move || {
        let hash = hash.to_ascii_lowercase();
        let found = app
            .media
            .recording_by_hash(&hash)
            .map_err(|_| ApiError::Internal)?
            .ok_or(ApiError::NotFound)?;
        // Held so that no replaced file is swept away while the package is written.
        let _guard = store.lock();
        let set = app
            .stem_repository
            .stem_set_of(found.id, &source)
            .map_err(|_| ApiError::Internal)?
            .filter(|set| !set.stems.is_empty())
            .ok_or(ApiError::NotFound)?;
        let written = store.write(
            PackageRecordingDto {
                content_hash: hash,
                title: found.title.as_str().to_owned(),
            },
            &set,
        )?;
        Ok(written)
    })
    .await?;
    let file = tokio::fs::File::open(written.path())
        .await
        .map_err(|_| ApiError::Internal)?;
    let length = file.metadata().await.map_err(|_| ApiError::Internal)?.len();
    Ok(file_response(
        file,
        length,
        written,
        "application/zip",
        "stems.zip",
    ))
}

/// What went wrong, in a line, for the report of a sync.
pub(crate) fn describe(error: &ApiError) -> String {
    match error {
        ApiError::Refused(status, reason) => format!("{status}: {}", reason.message),
        ApiError::NotFound => "not found".to_owned(),
        ApiError::Invalid(error) => error.to_string(),
        ApiError::Bookmark(error) => error.to_string(),
        _ => "failed".to_owned(),
    }
}

fn changed_meanwhile() -> ApiError {
    ApiError::Refused(
        StatusCode::CONFLICT,
        Reason::coded(
            "sync_changed_meanwhile",
            "the recording was changed while the sync ran",
        ),
    )
}

fn invalid_state(text: &str) -> ApiError {
    ApiError::Refused(
        StatusCode::UNPROCESSABLE_ENTITY,
        Reason::coded("sync_state_invalid", text),
    )
}

fn read_state(dto: &veltrunox_protocol::RecordingStateDto) -> Result<RecordingState, ApiError> {
    recording_state_from_dto(dto).map_err(|error| invalid_state(&error.to_string()))
}

/// The recording with this hash and its state now; 404 if there is none.
pub(crate) fn current(
    app: &AppState,
    hash: &str,
) -> Result<(veltrunox_core::RecordingId, RecordingState), ApiError> {
    if !is_sha256(hash) {
        return Err(ApiError::NotFound);
    }
    let (id, side) = app
        .sync
        .recording(&hash.to_ascii_lowercase())
        .map_err(|_| ApiError::Internal)?
        .ok_or(ApiError::NotFound)?;
    Ok((id, side.state.ok_or(ApiError::NotFound)?))
}

/// Sets the recording to the state the sender wants, if it is as the sender saw it.
async fn apply(
    State(app): State<AppState>,
    caller: Caller,
    Path(hash): Path<String>,
    Json(body): Json<SyncApplyDto>,
) -> Result<StatusCode, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    let expected = read_state(&body.expected)?;
    let desired = read_state(&body.desired)?;
    blocking(move || apply_state(&app, &hash, &expected, &desired)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// One write after the other, each of them a valid state of its own; one that fails leaves what
/// the ones before it did, and the next sync starts from there.
pub(crate) fn apply_state(
    app: &AppState,
    hash: &str,
    expected: &RecordingState,
    desired: &RecordingState,
) -> Result<(), ApiError> {
    let (id, now) = current(app, hash)?;
    if &now != expected {
        return Err(changed_meanwhile());
    }
    // Stem sets come as packages beforehand; here they can only go away, and one is selected.
    if desired
        .stem_sets
        .iter()
        .any(|(source, fingerprint)| now.stem_sets.get(source) != Some(fingerprint))
    {
        return Err(invalid_state("a stem set is not the one the recording has"));
    }
    match (
        &desired.settings.selected_stems,
        desired.stem_sets.is_empty(),
    ) {
        (Some(source), _) if !desired.stem_sets.contains_key(source) => {
            return Err(invalid_state(
                "the selected stem set is not one of the sets",
            ));
        }
        (None, false) => return Err(invalid_state("one of the stem sets must be selected")),
        _ => {}
    }
    for source in now
        .stem_sets
        .keys()
        .filter(|source| !desired.stem_sets.contains_key(*source))
    {
        app.stems
            .remove(id, Some(source))
            .map_err(|_| ApiError::Internal)?;
    }
    // Selecting a set resets the mix, which is stored next.
    let selected = app
        .stem_repository
        .stem_sources(id)
        .map_err(|_| ApiError::Internal)?
        .selected;
    if let (Some(wanted), true) = (
        &desired.settings.selected_stems,
        selected != desired.settings.selected_stems,
    ) {
        app.stems
            .select(id, wanted)
            .map_err(|_| ApiError::Internal)?;
    }
    app.recordings
        .save_settings(id, desired.settings.playback)
        .map_err(|_| ApiError::Internal)?;
    app.playback
        .reload_settings(id)
        .map_err(|_| ApiError::Internal)?;
    if desired.title != now.title {
        app.recordings
            .rename(id, desired.title.clone())
            .map_err(|_| ApiError::Internal)?;
        app.hub.library_changed();
    }
    if desired.labels != now.labels || desired.regions != now.regions {
        let bookmarks = NewBookmarks {
            labels: desired
                .labels
                .iter()
                .map(|(uid, label)| NewLabel {
                    uid: Some(uid.clone()),
                    name: label.name.clone(),
                    position: label.position,
                })
                .collect(),
            regions: desired
                .regions
                .iter()
                .map(|(uid, region)| NewRegion {
                    uid: Some(uid.clone()),
                    name: region.name.clone(),
                    range: region.range,
                })
                .collect(),
        };
        app.bookmarks
            .replace_all(id, &bookmarks)
            .map_err(ApiError::Bookmark)?;
    }
    Ok(())
}

/// Deletes the recording, if it is as the sender saw it.
async fn delete(
    State(app): State<AppState>,
    caller: Caller,
    Path(hash): Path<String>,
    Json(body): Json<SyncDeleteDto>,
) -> Result<StatusCode, ApiError> {
    caller.require(Capability::SyncLibrary)?;
    let expected = read_state(&body.expected)?;
    let hub = app.hub.clone();
    blocking(move || {
        let (id, now) = current(&app, &hash)?;
        if now != expected {
            return Err(changed_meanwhile());
        }
        remove_recording(&app, id)
    })
    .await?;
    hub.library_changed();
    Ok(StatusCode::NO_CONTENT)
}

/// Encodes everything but letters, digits and `-_.~` as `%XX` over the UTF-8 bytes.
pub(crate) fn percent_encode(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_is_encoded_for_a_header() {
        assert_eq!(percent_encode("Song 1.mp3"), "Song%201.mp3");
        assert_eq!(percent_encode("Größe.flac"), "Gr%C3%B6%C3%9Fe.flac");
        assert_eq!(percent_encode("a-b_c~d.ogg"), "a-b_c~d.ogg");
    }
}
