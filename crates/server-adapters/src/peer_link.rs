//! The other server of a library sync, reached over its HTTP API (ADR-019). Blocking: a sync
//! runs on a thread of its own, one request after the other, and streams the files.

use crate::peer_trust;
use crate::sync_http::percent_encode;
use crate::upload::percent_decode;
use reqwest::{
    StatusCode,
    blocking::{Body, Client, RequestBuilder, Response},
};
use std::fs::File;
use std::io;
use std::path::Path;
use std::time::Duration;
use veltrunox_protocol::{
    CONTENT_HASH_HEADER, FILE_NAME_HEADER, RECORDINGS_PATH, STEM_PACKAGES_PATH, SYNC_AUDIO_PATH,
    SYNC_DELETE_PATH, SYNC_DONE_PATH, SYNC_FORMAT_VERSION, SYNC_MANIFEST_PATH, SYNC_RECORDING_PATH,
    SYNC_STATUS_PATH, SYNC_STEMS_PATH, ServerIdentityDto, SyncApplyDto, SyncDeleteDto, SyncDoneDto,
    SyncManifestDto, SyncRecordingDto,
};
use veltrunox_server_app::PeerConfig;

/// A transfer may take long over a slow line; this only ends one that has stopped for good.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, thiserror::Error)]
pub enum PeerError {
    #[error("the peer cannot be reached: {0}")]
    Unreachable(String),
    #[error("the certificate of the peer is not trusted: {0}")]
    CertificateUntrusted(String),
    #[error("the address does not match the names in the certificate of the peer")]
    CertificateWrongName,
    #[error("the certificate authority of the peer is not the one accepted for it")]
    CertificateChanged,
    #[error("the peer does not accept the sync token")]
    SignInRefused,
    #[error("the peer refuses the user name or password")]
    PasswordRefused,
    #[error("the account is not an admin of the peer")]
    NotAdmin,
    #[error("too many sign-in attempts at the peer; try again in {0} seconds")]
    TooManyAttempts(u64),
    #[error("an unencrypted connection was not confirmed")]
    PlainNotConfirmed,
    #[error("the sync token is not allowed to do this")]
    NotAllowed,
    #[error("the peer does not take part in a sync; it may be too old")]
    TooOld,
    #[error("the peer speaks version {0} of the sync, this server version {1}")]
    OtherVersion(u32, u32),
    /// The recording was changed on the peer after it was read.
    #[error("the recording changed on the peer meanwhile")]
    ChangedMeanwhile,
    #[error("the peer refused ({status}): {code}")]
    Refused { status: u16, code: String },
    #[error("the answer of the peer cannot be read: {0}")]
    BadAnswer(String),
    #[error("a file cannot be read or written: {0}")]
    File(#[from] io::Error),
    #[error("the address, token or certificate of the peer is not usable: {0}")]
    Config(String),
}

/// A client for one peer.
pub struct PeerLink {
    client: Client,
    base: String,
    token: String,
    /// Whether connections are checked against an authority accepted for the peer.
    authority_accepted: bool,
}

impl PeerLink {
    pub fn new(config: &PeerConfig) -> Result<Self, PeerError> {
        let base = config.url.trim().trim_end_matches('/').to_owned();
        if !(base.starts_with("http://") || base.starts_with("https://")) {
            return Err(PeerError::Config(
                "the address starts with http:// or https://".to_owned(),
            ));
        }
        if base.starts_with("http://") && !config.allow_plain {
            return Err(PeerError::PlainNotConfirmed);
        }
        if config.token.trim().is_empty() {
            return Err(PeerError::Config("the token is missing".to_owned()));
        }
        let authority = config
            .ca_pem
            .as_deref()
            .filter(|pem| !pem.trim().is_empty());
        Ok(Self {
            client: peer_trust::client(authority, REQUEST_TIMEOUT)?,
            base,
            token: config.token.trim().to_owned(),
            authority_accepted: authority.is_some(),
        })
    }

    /// Who the peer is; needs no token.
    pub fn identity(&self) -> Result<ServerIdentityDto, PeerError> {
        peer_trust::identity(&self.client, &self.base, self.authority_accepted)
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    fn get(&self, path: &str) -> RequestBuilder {
        self.client.get(self.url(path)).bearer_auth(&self.token)
    }

    fn post(&self, path: &str) -> RequestBuilder {
        self.client.post(self.url(path)).bearer_auth(&self.token)
    }

    /// Sends the request and turns a refusal into an error.
    fn send(&self, request: RequestBuilder) -> Result<Response, PeerError> {
        let response = request
            .send()
            .map_err(|error| peer_trust::reached(&error, self.authority_accepted))?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        let text = response.text().unwrap_or_default();
        let code = serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|value| value["code"].as_str().map(str::to_owned))
            .unwrap_or_default();
        Err(match status {
            StatusCode::UNAUTHORIZED => PeerError::SignInRefused,
            StatusCode::FORBIDDEN => PeerError::NotAllowed,
            StatusCode::CONFLICT if code == "sync_changed_meanwhile" => PeerError::ChangedMeanwhile,
            _ => PeerError::Refused {
                status: status.as_u16(),
                code,
            },
        })
    }

    fn json<T: serde::de::DeserializeOwned>(response: Response) -> Result<T, PeerError> {
        let bytes = response
            .bytes()
            .map_err(|error| PeerError::BadAnswer(error.to_string()))?;
        serde_json::from_slice(&bytes).map_err(|error| PeerError::BadAnswer(error.to_string()))
    }

    fn body<T: serde::Serialize>(request: RequestBuilder, value: &T) -> RequestBuilder {
        request
            .header("content-type", "application/json")
            .body(serde_json::to_vec(value).unwrap_or_default())
    }

    /// The library of the peer. A peer without the sync answers 404.
    pub fn manifest(&self) -> Result<SyncManifestDto, PeerError> {
        let response = match self.send(self.get(SYNC_MANIFEST_PATH)) {
            Err(PeerError::Refused { status: 404, .. }) => return Err(PeerError::TooOld),
            other => other?,
        };
        let manifest: SyncManifestDto = Self::json(response)?;
        if manifest.format_version != SYNC_FORMAT_VERSION {
            return Err(PeerError::OtherVersion(
                manifest.format_version,
                SYNC_FORMAT_VERSION,
            ));
        }
        Ok(manifest)
    }

    /// One recording of the peer as it is now; `None` if it has none with this hash.
    pub fn recording(&self, hash: &str) -> Result<Option<SyncRecordingDto>, PeerError> {
        match self.send(self.get(&SYNC_RECORDING_PATH.replace("{hash}", hash))) {
            Ok(response) => Ok(Some(Self::json(response)?)),
            Err(PeerError::Refused { status: 404, .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub fn apply(&self, hash: &str, body: &SyncApplyDto) -> Result<(), PeerError> {
        let path = SYNC_RECORDING_PATH.replace("{hash}", hash);
        let request = self.client.put(self.url(&path)).bearer_auth(&self.token);
        self.send(Self::body(request, body)).map(drop)
    }

    pub fn delete(&self, hash: &str, body: &SyncDeleteDto) -> Result<(), PeerError> {
        let path = SYNC_DELETE_PATH.replace("{hash}", hash);
        self.send(Self::body(self.post(&path), body)).map(drop)
    }

    /// Whether the peer takes the token, with the smallest request that needs it.
    pub fn check_token(&self) -> Result<(), PeerError> {
        self.send(self.get(SYNC_STATUS_PATH)).map(drop)
    }

    pub fn done(&self, body: &SyncDoneDto) -> Result<(), PeerError> {
        self.send(Self::body(self.post(SYNC_DONE_PATH), body))
            .map(drop)
    }

    /// Reads the audio of a recording into `target`; returns the file name the peer gave it.
    pub fn download_audio(&self, hash: &str, target: &Path) -> Result<String, PeerError> {
        let response = self.send(self.get(&SYNC_AUDIO_PATH.replace("{hash}", hash)))?;
        Self::save(response, target)
    }

    /// Reads a stem set of a recording as a package into `target`.
    pub fn download_stems(&self, hash: &str, source: &str, target: &Path) -> Result<(), PeerError> {
        let path = SYNC_STEMS_PATH
            .replace("{hash}", hash)
            .replace("{source}", &percent_encode(source));
        Self::save(self.send(self.get(&path))?, target).map(drop)
    }

    fn save(mut response: Response, target: &Path) -> Result<String, PeerError> {
        let name = response
            .headers()
            .get(FILE_NAME_HEADER)
            .and_then(|value| value.to_str().ok())
            .and_then(percent_decode)
            .unwrap_or_default();
        let mut file = File::create(target)?;
        io::copy(&mut response, &mut file)?;
        Ok(name)
    }

    /// Adds the audio file as a recording; the peer checks that it has this hash.
    pub fn upload_audio(&self, file: &Path, name: &str, hash: &str) -> Result<(), PeerError> {
        let length = std::fs::metadata(file)?.len();
        let request = self
            .post(RECORDINGS_PATH)
            .header(FILE_NAME_HEADER, percent_encode(name))
            .header(CONTENT_HASH_HEADER, hash)
            .body(Body::sized(File::open(file)?, length));
        self.send(request).map(drop)
    }

    /// Gives the peer a stem set as a package; it finds the recording by the hash inside.
    pub fn upload_stems(&self, package: &Path) -> Result<(), PeerError> {
        let length = std::fs::metadata(package)?.len();
        let request = self
            .post(STEM_PACKAGES_PATH)
            .body(Body::sized(File::open(package)?, length));
        self.send(request).map(drop)
    }
}
