//! The client of a peer (ADR-019), against a real server.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use reqwest::{Client, Method, StatusCode};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use support::secured_server_over;
use veltrunox_core::RecordingTitle;
use veltrunox_protocol::{SyncApplyDto, SyncDoneDto};
use veltrunox_server_adapters::{PeerError, PeerLink, SqliteStore};
use veltrunox_server_app::{MediaCatalog, PeerConfig};

const PASSWORD: &str = "correct horse battery";

async fn call(url: &str, path: &str, token: Option<&str>, body: Value) -> (StatusCode, Value) {
    let mut request = Client::new().request(Method::POST, format!("{url}{path}"));
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let response = request.json(&body).send().await.unwrap();
    let status = response.status();
    let text = response.text().await.unwrap();
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// A secured server with one recording and an admin; returns its address and tokens of the
/// reaches `sync` and `edit_bookmarks`.
async fn peer() -> (String, String, String) {
    let store = Arc::new(SqliteStore::in_memory().unwrap());
    store
        .add_media(
            RecordingTitle::new("Song").unwrap(),
            Path::new("audio.mp3"),
            &"a".repeat(64),
        )
        .unwrap();
    let url = secured_server_over(store).await;
    let (_, session) = call(
        &url,
        "/api/v1/setup",
        None,
        json!({"user_name": "root", "password": PASSWORD}),
    )
    .await;
    let admin = session["token"].as_str().unwrap().to_owned();
    let mut tokens = Vec::new();
    for scope in ["sync", "edit_bookmarks"] {
        let (_, created) = call(
            &url,
            "/api/v1/tokens",
            Some(&admin),
            json!({"name": scope, "scope": scope}),
        )
        .await;
        tokens.push(created["token"].as_str().unwrap().to_owned());
    }
    (url, tokens.remove(0), tokens.remove(0))
}

fn config(url: &str, token: &str) -> PeerConfig {
    PeerConfig {
        name: "Peer".into(),
        url: url.into(),
        token: token.into(),
        ca_pem: None,
        allow_plain: true,
    }
}

/// The link is blocking, so a test runs it off the runtime.
async fn off_runtime<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::task::spawn_blocking(work).await.unwrap()
}

#[tokio::test]
async fn the_manifest_and_one_recording_are_read_with_the_sync_token() {
    let (url, sync, _) = peer().await;
    let (manifest, one, missing) = off_runtime(move || {
        let link = PeerLink::new(&config(&url, &sync)).unwrap();
        (
            link.manifest().unwrap(),
            link.recording(&"a".repeat(64)).unwrap(),
            link.recording(&"b".repeat(64)).unwrap(),
        )
    })
    .await;
    assert_eq!(manifest.recordings.len(), 1);
    assert_eq!(manifest.recordings[0].hash, "a".repeat(64));
    assert_eq!(one.unwrap().state.title, "Song");
    assert!(missing.is_none());
}

#[tokio::test]
async fn a_wrong_token_a_weak_token_and_a_wrong_address_are_told_apart() {
    let (url, _, edit) = peer().await;
    let address = url.clone();
    let errors = off_runtime(move || {
        (
            PeerLink::new(&config(&address, "vxt_wrong"))
                .unwrap()
                .manifest()
                .unwrap_err(),
            PeerLink::new(&config(&address, &edit))
                .unwrap()
                .manifest()
                .unwrap_err(),
            PeerLink::new(&config("http://127.0.0.1:1", "vxt_x"))
                .unwrap()
                .manifest()
                .unwrap_err(),
            PeerLink::new(&config("ftp://nope", "vxt_x")).err().unwrap(),
            PeerLink::new(&config(&address, "  ")).err().unwrap(),
        )
    })
    .await;
    assert!(
        matches!(errors.0, PeerError::SignInRefused),
        "{:?}",
        errors.0
    );
    assert!(matches!(errors.1, PeerError::NotAllowed), "{:?}", errors.1);
    assert!(
        matches!(errors.2, PeerError::Unreachable(_)),
        "{:?}",
        errors.2
    );
    assert!(matches!(errors.3, PeerError::Config(_)));
    assert!(matches!(errors.4, PeerError::Config(_)));
}

#[tokio::test]
async fn a_state_is_applied_and_a_stale_one_is_reported_as_changed_meanwhile() {
    let (url, sync, _) = peer().await;
    off_runtime(move || {
        let link = PeerLink::new(&config(&url, &sync)).unwrap();
        let hash = "a".repeat(64);
        let seen = link.recording(&hash).unwrap().unwrap().state;
        let mut wanted = seen.clone();
        wanted.title = "Renamed".into();
        link.apply(
            &hash,
            &SyncApplyDto {
                expected: seen.clone(),
                desired: wanted.clone(),
            },
        )
        .unwrap();
        assert_eq!(link.recording(&hash).unwrap().unwrap().state, wanted);

        let stale = link.apply(
            &hash,
            &SyncApplyDto {
                expected: seen.clone(),
                desired: seen,
            },
        );
        assert!(
            matches!(stale, Err(PeerError::ChangedMeanwhile)),
            "{stale:?}"
        );
    })
    .await;
}

#[tokio::test]
async fn the_end_of_a_sync_is_told_to_the_peer() {
    let (url, sync, _) = peer().await;
    off_runtime(move || {
        let link = PeerLink::new(&config(&url, &sync)).unwrap();
        let now = link.manifest().unwrap().server_time_ms;
        link.done(&SyncDoneDto {
            instance_id: "laptop".into(),
            name: "Laptop".into(),
            synced_until_ms: now,
        })
        .unwrap();
        let refused = link.done(&SyncDoneDto {
            instance_id: String::new(),
            name: "x".into(),
            synced_until_ms: 1,
        });
        assert!(matches!(
            refused,
            Err(PeerError::Refused { status: 400, .. })
        ));
    })
    .await;
}
