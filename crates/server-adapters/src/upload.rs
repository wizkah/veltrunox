//! Upload of recordings (ADR-012): the file store and the endpoint.

use crate::{
    access::Caller,
    audio::probe_file,
    http::{ApiError, blocking},
    hub::Hub,
    paced::{CardUse, Pacer},
    state::AppState,
};
use axum::{
    Json,
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode, header},
};
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::io::AsyncWriteExt;
use veltrunox_core::{Capability, Reason, Recording, RecordingTitle};
use veltrunox_protocol::{
    CONTENT_HASH_HEADER, FILE_NAME_HEADER, UPLOAD_ID_HEADER, UPLOAD_ID_MAX_LENGTH,
    UploadedRecordingDto,
};
use veltrunox_server_app::{MediaCatalog, PlaybackBroadcast, StorageError};

/// Progress notices of one upload are at least this far apart (the last bytes are not reported:
/// the answer to the request says the upload is complete).
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// Prefix of files that are still being received; they are never part of the library.
const TEMPORARY_PREFIX: &str = ".upload-";

/// Directory of the uploaded audio files and the size limit of one upload. Files are named by
/// the hash of their content.
#[derive(Debug, Clone)]
pub struct UploadStore {
    directory: PathBuf,
    max_bytes: u64,
}

impl UploadStore {
    /// Creates the directory if needed and removes what no recording refers to any more:
    /// leftovers of interrupted uploads and files of deleted recordings.
    pub fn open(
        directory: &Path,
        max_bytes: u64,
        catalog: &dyn MediaCatalog,
    ) -> Result<Self, StorageError> {
        fs::create_dir_all(directory).map_err(|error| StorageError(error.to_string()))?;
        let store = Self {
            directory: directory.to_owned(),
            max_bytes,
        };
        store.sweep(catalog)?;
        Ok(store)
    }

    pub fn max_bytes(&self) -> u64 {
        self.max_bytes
    }

    /// Whether the file lies in this store, so removing it is ours to do.
    pub fn owns(&self, path: &Path) -> bool {
        path.parent() == Some(self.directory.as_path())
    }

    fn sweep(&self, catalog: &dyn MediaCatalog) -> Result<usize, StorageError> {
        let referenced = catalog.media_paths()?;
        let entries =
            fs::read_dir(&self.directory).map_err(|error| StorageError(error.to_string()))?;
        let mut removed = 0;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && !referenced.contains(&path) && fs::remove_file(&path).is_ok() {
                removed += 1;
            }
        }
        Ok(removed)
    }

    pub(crate) fn temporary_path(&self, extension: Option<&str>) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let name = format!(
            "{TEMPORARY_PREFIX}{nanos:x}-{}",
            COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        self.directory.join(match extension {
            Some(extension) => format!("{name}.{extension}"),
            None => name,
        })
    }

    pub(crate) fn final_path(&self, hash: &str, extension: Option<&str>) -> PathBuf {
        self.directory.join(match extension {
            Some(extension) => format!("{hash}.{extension}"),
            None => hash.to_owned(),
        })
    }
}

/// Removes the file when dropped, unless it was handed over to the store.
pub(crate) struct TemporaryFile(pub(crate) Option<PathBuf>);

impl TemporaryFile {
    pub(crate) fn path(&self) -> &Path {
        self.0.as_deref().unwrap_or(Path::new(""))
    }

    pub(crate) fn keep(&mut self) {
        self.0 = None;
    }
}

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = fs::remove_file(path);
        }
    }
}

fn refused(status: StatusCode, code: &str, message: &str) -> ApiError {
    ApiError::Refused(status, Reason::coded(code, message))
}

/// Receives one audio file as the raw request body.
pub(crate) async fn upload(
    State(app): State<AppState>,
    caller: Caller,
    headers: HeaderMap,
    body: Body,
) -> Result<(StatusCode, Json<UploadedRecordingDto>), ApiError> {
    caller.require(Capability::Upload)?;
    let store = app.uploads.clone().ok_or_else(|| {
        refused(
            StatusCode::SERVICE_UNAVAILABLE,
            "upload_unavailable",
            "uploading is not set up on this server",
        )
    })?;
    let (title, extension) = file_name_of(&headers)?;
    let upload_id = upload_id_of(&headers)?;
    let declared = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok());
    if declared.is_some_and(|size| size > store.max_bytes) {
        return Err(too_large(store.max_bytes));
    }

    let temporary = TemporaryFile(Some(store.temporary_path(extension.as_deref())));
    let progress = upload_id.as_deref().map(|id| (app.hub.as_ref(), id));
    let hash = receive(body, &store, temporary.path(), progress, app.card_use()).await?;
    if expected_hash_of(&headers)?.is_some_and(|expected| expected != hash) {
        return Err(refused(
            StatusCode::UNPROCESSABLE_ENTITY,
            "hash_mismatch",
            "the file is not the one the sender meant to send",
        ));
    }

    let (recording, existing) = {
        let app = app.clone();
        blocking(move || {
            add_audio_file(&app, &store, temporary, title, extension.as_deref(), &hash)
        })
        .await?
    };
    let status = if existing {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    Ok((
        status,
        Json(UploadedRecordingDto {
            id: recording.id.value(),
            title: recording.title.as_str().to_owned(),
            existing,
        }),
    ))
}

/// Checks that the server can read the audio file, and makes a recording of it unless one with
/// the same audio exists. The file goes into the store, or is removed. Blocking.
pub(crate) fn add_audio_file(
    app: &AppState,
    store: &UploadStore,
    mut temporary: TemporaryFile,
    title: RecordingTitle,
    extension: Option<&str>,
    hash: &str,
) -> Result<(Recording, bool), ApiError> {
    probe_file(temporary.path()).map_err(|error| {
        refused(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "audio_unsupported",
            &format!("this is not audio the server can read: {error}"),
        )
    })?;
    let catalog = app.media.clone();
    if let Some(known) = catalog
        .recording_by_hash(hash)
        .map_err(|_| ApiError::Internal)?
    {
        return Ok((known, true));
    }
    let final_path = store.final_path(hash, extension);
    fs::rename(temporary.path(), &final_path).map_err(|_| ApiError::Internal)?;
    let (recording, existing) = match catalog
        .add_media(title, &final_path, hash)
        .map_err(|_| ApiError::Internal)?
    {
        Some(added) => (added, false),
        // Another upload of the same audio finished first and owns the file now.
        None => (
            catalog
                .recording_by_hash(hash)
                .map_err(|_| ApiError::Internal)?
                .ok_or(ApiError::Internal)?,
            true,
        ),
    };
    if !existing {
        // The file now lives in the store; a duplicate's temporary file is removed on drop.
        temporary.keep();
        app.hub.library_changed();
        app.analysis_queue.enqueue(recording.id);
        if let Some(unpacker) = &app.unpacker {
            unpacker.enqueue(recording.id);
        }
    }
    Ok((recording, existing))
}

fn too_large(limit: u64) -> ApiError {
    let megabytes = limit >> 20;
    ApiError::Refused(
        StatusCode::PAYLOAD_TOO_LARGE,
        Reason::with_args(
            &format!("the file is larger than the limit of {megabytes} MB"),
            "file_too_large",
            vec![megabytes],
        ),
    )
}

/// Writes the body to `path` and returns the SHA-256 of what was received, hex encoded. With
/// `progress` (hub and upload id) the clients hear how many bytes have arrived.
async fn receive(
    body: Body,
    store: &UploadStore,
    path: &Path,
    progress: Option<(&Hub, &str)>,
    card: CardUse,
) -> Result<String, ApiError> {
    let mut file = tokio::fs::File::create(path)
        .await
        .map_err(|_| ApiError::Internal)?;
    let mut hasher = Sha256::new();
    let mut received = 0u64;
    let mut chunks = body.into_data_stream();
    let mut last_report = Instant::now();
    let mut pacer = Pacer::new(card, last_report);
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk.map_err(|_| {
            refused(
                StatusCode::BAD_REQUEST,
                "upload_interrupted",
                "the upload was interrupted",
            )
        })?;
        received += chunk.len() as u64;
        if received > store.max_bytes {
            return Err(too_large(store.max_bytes));
        }
        hasher.update(&chunk);
        write_paced(&mut file, &chunk, &mut pacer).await?;
        if let Some((hub, id)) = progress
            && last_report.elapsed() >= PROGRESS_INTERVAL
        {
            hub.upload_progress(id, received);
            last_report = Instant::now();
        }
    }
    file.flush().await.map_err(|_| ApiError::Internal)?;
    if received == 0 {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "file_empty",
            "the file is empty",
        ));
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// Writes at the rate that leaves the card readable for playback (ADR-016).
pub(crate) async fn write_paced(
    file: &mut tokio::fs::File,
    chunk: &[u8],
    pacer: &mut Pacer,
) -> Result<(), ApiError> {
    file.write_all(chunk)
        .await
        .map_err(|_| ApiError::Internal)?;
    if pacer.wrote(chunk.len()) {
        file.sync_data().await.map_err(|_| ApiError::Internal)?;
        tokio::time::sleep(pacer.flushed(Instant::now())).await;
    }
    Ok(())
}

/// The optional hash the sender expects the file to have; one that is no SHA-256 is refused.
fn expected_hash_of(headers: &HeaderMap) -> Result<Option<String>, ApiError> {
    let Some(value) = headers.get(CONTENT_HASH_HEADER) else {
        return Ok(None);
    };
    value
        .to_str()
        .ok()
        .filter(|hash| is_sha256(hash))
        .map(|hash| Some(hash.to_ascii_lowercase()))
        .ok_or_else(|| {
            refused(
                StatusCode::BAD_REQUEST,
                "hash_invalid",
                "the content hash is not a SHA-256",
            )
        })
}

/// Whether the text is a SHA-256 in hexadecimal digits.
pub(crate) fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.chars().all(|digit| digit.is_ascii_hexdigit())
}

/// The optional upload id; a malformed one is refused rather than ignored.
fn upload_id_of(headers: &HeaderMap) -> Result<Option<String>, ApiError> {
    let Some(value) = headers.get(UPLOAD_ID_HEADER) else {
        return Ok(None);
    };
    value
        .to_str()
        .ok()
        .filter(|id| {
            (1..=UPLOAD_ID_MAX_LENGTH).contains(&id.len())
                && id
                    .chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_'))
        })
        .map(|id| Some(id.to_owned()))
        .ok_or_else(|| {
            refused(
                StatusCode::BAD_REQUEST,
                "upload_id_invalid",
                "the upload id is not valid",
            )
        })
}

/// Title and extension from the file name header (percent-encoded UTF-8, no directories).
fn file_name_of(headers: &HeaderMap) -> Result<(RecordingTitle, Option<String>), ApiError> {
    let encoded = headers
        .get(FILE_NAME_HEADER)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| {
            refused(
                StatusCode::BAD_REQUEST,
                "file_name_missing",
                "the file name is missing",
            )
        })?;
    let decoded = percent_decode(encoded).ok_or_else(|| {
        refused(
            StatusCode::BAD_REQUEST,
            "file_name_invalid",
            "the file name is not valid",
        )
    })?;
    let name = decoded
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_owned();
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, Some(extension)),
        _ => (name.as_str(), None),
    };
    let title = RecordingTitle::new(stem).map_err(|_| {
        refused(
            StatusCode::BAD_REQUEST,
            "file_name_empty",
            "the file name is empty",
        )
    })?;
    // Only a plain extension is kept: it names the file in the store and hints the decoder.
    let extension = extension
        .filter(|extension| {
            (1..=8).contains(&extension.len())
                && extension
                    .chars()
                    .all(|letter| letter.is_ascii_alphanumeric())
        })
        .map(str::to_ascii_lowercase);
    Ok((title, extension))
}

pub(crate) fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let pair = text.get(index + 1..index + 3)?;
            decoded.push(u8::from_str_radix(pair, 16).ok()?);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn named(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(FILE_NAME_HEADER, HeaderValue::from_str(value).unwrap());
        headers
    }

    fn title_and_extension(value: &str) -> (String, Option<String>) {
        match file_name_of(&named(value)) {
            Ok((title, extension)) => (title.as_str().to_owned(), extension),
            Err(_) => panic!("{value} should be accepted"),
        }
    }

    #[test]
    fn the_title_is_the_name_without_extension() {
        assert_eq!(
            title_and_extension("Blue%20Monday.MP3"),
            ("Blue Monday".to_owned(), Some("mp3".to_owned()))
        );
        assert_eq!(
            title_and_extension("Gr%C3%BC%C3%9Fe.flac").0,
            "Grüße".to_owned()
        );
    }

    #[test]
    fn directories_and_odd_extensions_are_dropped() {
        assert_eq!(
            title_and_extension("..%2F..%2Fetc%2Fpasswd.wav"),
            ("passwd".to_owned(), Some("wav".to_owned()))
        );
        assert_eq!(title_and_extension("take.one two").1, None);
        assert_eq!(
            title_and_extension("noextension"),
            ("noextension".to_owned(), None)
        );
        assert_eq!(title_and_extension(".hidden").1, None);
    }

    #[test]
    fn the_upload_id_is_optional_but_must_be_plain() {
        let with = |value: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(UPLOAD_ID_HEADER, HeaderValue::from_str(value).unwrap());
            upload_id_of(&headers)
        };
        assert!(matches!(upload_id_of(&HeaderMap::new()), Ok(None)));
        assert!(matches!(with("a1-B_2"), Ok(Some(id)) if id == "a1-B_2"));
        assert!(with("").is_err());
        assert!(with("white space").is_err());
        assert!(with(&"x".repeat(UPLOAD_ID_MAX_LENGTH + 1)).is_err());
    }

    #[test]
    fn missing_or_empty_names_are_refused() {
        assert!(file_name_of(&HeaderMap::new()).is_err());
        assert!(file_name_of(&named("%20.wav")).is_err());
        assert!(file_name_of(&named("%zz.wav")).is_err());
        assert!(file_name_of(&named("%ff.wav")).is_err());
    }
}
