//! The sync endpoints of a server (ADR-019): who may use them and what they report.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use reqwest::{Client, Method, StatusCode};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use support::secured_server_over;
use veltrunox_core::{BookmarkName, Millis, RecordingTitle, Speed};
use veltrunox_protocol::SyncManifestDto;
use veltrunox_server_adapters::SqliteStore;
use veltrunox_server_app::{BookmarkRepository, MediaCatalog, RecordingRepository};

const PASSWORD: &str = "correct horse battery";

async fn call(
    url: &str,
    method: Method,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Client::new().request(method, format!("{url}{path}"));
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.unwrap();
    let status = response.status();
    let text = response.text().await.unwrap();
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// A store with two recordings that have audio, a label and a changed speed on the first, and
/// a deleted third one.
fn store() -> Arc<SqliteStore> {
    let store = Arc::new(SqliteStore::in_memory().unwrap());
    let add = |title: &str, hash: &str| {
        store
            .add_media(
                RecordingTitle::new(title).unwrap(),
                Path::new("audio.mp3"),
                hash,
            )
            .unwrap()
            .unwrap()
    };
    let song = add("Song", "hash-song");
    add("Other", "hash-other");
    let gone = add("Gone", "hash-gone");
    store
        .add_label(
            song.id,
            BookmarkName::new("Verse").unwrap(),
            Millis::new(100),
        )
        .unwrap();
    let mut settings = store.settings(song.id).unwrap().unwrap();
    settings.speed = Speed::new(0.75).unwrap();
    store.save_settings(song.id, settings).unwrap();
    store.delete(gone.id).unwrap();
    store
}

struct Setup {
    url: String,
    admin: String,
    sync_token: String,
}

async fn setup() -> Setup {
    let url = secured_server_over(store()).await;
    let (status, session) = call(
        &url,
        Method::POST,
        "/api/v1/setup",
        None,
        Some(json!({"user_name": "root", "password": PASSWORD})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let admin = session["token"].as_str().unwrap().to_owned();
    let (status, created) = call(
        &url,
        Method::POST,
        "/api/v1/tokens",
        Some(&admin),
        Some(json!({"name": "pi", "scope": "sync"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["api_token"]["scope"], "sync");
    let sync_token = created["token"].as_str().unwrap().to_owned();
    Setup {
        url,
        admin,
        sync_token,
    }
}

async fn manifest(setup: &Setup, token: &str) -> SyncManifestDto {
    let response = Client::new()
        .get(format!("{}/api/v1/sync/manifest", setup.url))
        .bearer_auth(token)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    response.json().await.unwrap()
}

#[tokio::test]
async fn only_an_admin_makes_a_sync_token() {
    let setup = setup().await;
    let (status, _) = call(
        &setup.url,
        Method::POST,
        "/api/v1/users",
        Some(&setup.admin),
        Some(json!({"user_name": "ann", "password": PASSWORD, "role": "user"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (_, session) = call(
        &setup.url,
        Method::POST,
        "/api/v1/login",
        None,
        Some(json!({"user_name": "ann", "password": PASSWORD})),
    )
    .await;
    let ann = session["token"].as_str().unwrap();
    let (status, _) = call(
        &setup.url,
        Method::POST,
        "/api/v1/tokens",
        Some(ann),
        Some(json!({"name": "sync", "scope": "sync"})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Other users see no manifest either.
    let (status, _) = call(
        &setup.url,
        Method::GET,
        "/api/v1/sync/manifest",
        Some(ann),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_manifest_needs_the_right_to_sync() {
    let setup = setup().await;
    let (status, _) = call(&setup.url, Method::GET, "/api/v1/sync/manifest", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    for scope in ["read_only", "edit_bookmarks"] {
        let (_, created) = call(
            &setup.url,
            Method::POST,
            "/api/v1/tokens",
            Some(&setup.admin),
            Some(json!({"name": scope, "scope": scope})),
        )
        .await;
        let token = created["token"].as_str().unwrap();
        let (status, _) = call(
            &setup.url,
            Method::GET,
            "/api/v1/sync/manifest",
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{scope}");
    }
    // The admin may read it as well as the sync token.
    manifest(&setup, &setup.admin).await;
    manifest(&setup, &setup.sync_token).await;
}

#[tokio::test]
async fn a_sync_token_reaches_the_library_but_not_the_users_or_the_models() {
    let setup = setup().await;
    for path in ["/api/v1/users", "/api/v1/models"] {
        let (status, _) = call(&setup.url, Method::GET, path, Some(&setup.sync_token), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}");
    }
    // It may not make tokens either.
    let (status, _) = call(
        &setup.url,
        Method::POST,
        "/api/v1/tokens",
        Some(&setup.sync_token),
        Some(json!({"name": "more", "scope": "sync"})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn every_sync_endpoint_needs_the_right_to_sync() {
    let setup = setup().await;
    let (_, created) = call(
        &setup.url,
        Method::POST,
        "/api/v1/tokens",
        Some(&setup.admin),
        Some(json!({"name": "edit", "scope": "edit_bookmarks"})),
    )
    .await;
    let edit = created["token"].as_str().unwrap().to_owned();
    let hash = "0".repeat(64);
    let state = json!({
        "format_version": 1, "title": "x",
        "settings": {
            "speed": 1.0, "tuning_hz": 440.0, "key_shift_semitones": 0,
            "stems_enabled": false, "stem_channels": [], "selected_stems": null
        },
        "labels": {}, "regions": {}, "stem_sets": {}
    });
    let requests = [
        (Method::GET, format!("/api/v1/sync/audio/{hash}"), None),
        (
            Method::GET,
            format!("/api/v1/sync/stems/{hash}/imported"),
            None,
        ),
        (Method::GET, format!("/api/v1/sync/recordings/{hash}"), None),
        (
            Method::PUT,
            format!("/api/v1/sync/recordings/{hash}"),
            Some(json!({"expected": state, "desired": state})),
        ),
        (
            Method::POST,
            format!("/api/v1/sync/recordings/{hash}/delete"),
            Some(json!({"expected": state})),
        ),
    ];
    for (method, path, body) in requests {
        let (status, _) = call(&setup.url, method.clone(), &path, None, body.clone()).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}");
        let (status, _) = call(&setup.url, method.clone(), &path, Some(&edit), body.clone()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {path}");
        // With the right to sync, the request gets as far as the recording it names.
        let (status, _) = call(
            &setup.url,
            method.clone(),
            &path,
            Some(&setup.sync_token),
            body,
        )
        .await;
        // (This server has no stem store, so the stem endpoint says so first.)
        let expected = if path.contains("/sync/stems/") {
            StatusCode::SERVICE_UNAVAILABLE
        } else {
            StatusCode::NOT_FOUND
        };
        assert_eq!(status, expected, "{method} {path}");
    }
}

#[tokio::test]
async fn the_manifest_lists_recordings_with_their_state_times_and_deletions() {
    let setup = setup().await;
    let found = manifest(&setup, &setup.sync_token).await;
    assert_eq!(found.format_version, 1);
    assert_eq!(found.instance_id.len(), 32);
    assert!(found.server_time_ms > 1_700_000_000_000);

    let hashes: Vec<_> = found.recordings.iter().map(|r| r.hash.as_str()).collect();
    assert_eq!(hashes, ["hash-other", "hash-song"]);
    let song = found
        .recordings
        .iter()
        .find(|r| r.hash == "hash-song")
        .unwrap();
    assert_eq!(song.state.title, "Song");
    assert_eq!(song.state.settings.speed, 0.75);
    assert_eq!(song.state.labels.len(), 1);
    let (uid, label) = song.state.labels.iter().next().unwrap();
    assert_eq!(uid.len(), 32);
    assert_eq!((label.name.as_str(), label.position_ms), ("Verse", 100));
    assert!(song.times.labels[uid] > 0);
    assert!(song.times.settings.unwrap() > 0);
    // The other one never changed a setting.
    let other = found
        .recordings
        .iter()
        .find(|r| r.hash == "hash-other")
        .unwrap();
    assert_eq!(other.times.settings, None);

    assert_eq!(found.deleted.len(), 1);
    assert_eq!(found.deleted[0].hash, "hash-gone");
    assert!(found.deleted[0].deleted_ms > 0);
}

#[tokio::test]
async fn a_finished_sync_makes_the_sender_a_known_counterpart() {
    let setup = setup().await;
    let first = manifest(&setup, &setup.sync_token).await;
    let (status, _) = call(
        &setup.url,
        Method::POST,
        "/api/v1/sync/done",
        Some(&setup.sync_token),
        Some(json!({
            "instance_id": "laptop", "name": "Laptop", "synced_until_ms": first.server_time_ms
        })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // The deletion lies before the time the sender has covered, so no tombstone is left.
    let after = manifest(&setup, &setup.sync_token).await;
    assert!(after.deleted.is_empty());

    for body in [
        json!({"instance_id": "", "name": "Laptop", "synced_until_ms": 1}),
        json!({"instance_id": "x", "name": "  ", "synced_until_ms": 1}),
        json!({"instance_id": after.instance_id, "name": "Itself", "synced_until_ms": 1}),
    ] {
        let (status, _) = call(
            &setup.url,
            Method::POST,
            "/api/v1/sync/done",
            Some(&setup.sync_token),
            Some(body),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
}

#[tokio::test]
async fn who_a_server_is_can_be_read_without_signing_in() {
    let setup = setup().await;
    let (status, identity) =
        call(&setup.url, Method::GET, "/api/v1/sync/identity", None, None).await;
    assert_eq!(status, StatusCode::OK);
    let manifest = manifest(&setup, &setup.admin).await;
    assert_eq!(identity["instance_id"], manifest.instance_id.as_str());
    assert_eq!(identity["format_version"], manifest.format_version);
    assert!(!identity["name"].as_str().unwrap().is_empty());
}

#[tokio::test]
async fn probing_a_server_needs_the_right_to_sync_and_refuses_the_server_itself() {
    let setup = setup().await;
    let body = json!({ "url": setup.url });
    let (status, _) = call(
        &setup.url,
        Method::POST,
        "/api/v1/sync/probe",
        None,
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, answer) = call(
        &setup.url,
        Method::POST,
        "/api/v1/sync/probe",
        Some(&setup.admin),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(answer["code"], "sync_with_itself");
}

#[tokio::test]
async fn probing_finds_another_server_over_plain_http() {
    let setup = setup().await;
    let other = secured_server_over(store()).await;
    let (status, answer) = call(
        &setup.url,
        Method::POST,
        "/api/v1/sync/probe",
        Some(&setup.admin),
        Some(json!({ "url": format!("{other}/") })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["url"], other.as_str());
    assert_eq!(answer["transport"]["kind"], "plain");
    assert!(
        !answer["identity"]["instance_id"]
            .as_str()
            .unwrap()
            .is_empty()
    );
}
