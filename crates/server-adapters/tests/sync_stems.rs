//! A stem set between two servers: written as a package by one, taken in by the other, and the
//! same afterwards.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use reqwest::{Client, StatusCode};
use serde_json::json;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::sync::Arc;
use veltrunox_protocol::{SyncManifestDto, SyncRecordingDto};
use veltrunox_server_adapters::{
    AppState, SqliteStore, StemStore, SystemClock, UploadStore, router,
};
use zip::{ZipWriter, write::SimpleFileOptions};

const LOW: &[u8] = include_bytes!("fixtures/stem-110.ogg");
const HIGH: &[u8] = include_bytes!("fixtures/stem-880.ogg");
const RATE: u32 = 22_050;

/// Two seconds of silence as mono 16-bit WAV: the recording the stems belong to.
fn recording() -> Vec<u8> {
    let data = RATE * 2 * 2;
    let mut bytes = Vec::new();
    bytes.extend(b"RIFF");
    bytes.extend((36 + data).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(RATE.to_le_bytes());
    bytes.extend((RATE * 2).to_le_bytes());
    bytes.extend(2_u16.to_le_bytes());
    bytes.extend(16_u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(data.to_le_bytes());
    bytes.resize(bytes.len() + data as usize, 0);
    bytes
}

struct Server {
    url: String,
    root: PathBuf,
    hash: String,
}

/// A server with stems set up, holding the recording of `recording()`.
async fn server(name: &str) -> Server {
    let root = std::env::temp_dir().join(format!("veltrunox-syncst-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let store = Arc::new(SqliteStore::in_memory().unwrap());
    let app = AppState::new(store.clone(), Arc::new(SystemClock::new()))
        .with_uploads(UploadStore::open(&root.join("media"), 1 << 20, store.as_ref()).unwrap())
        .with_stems(StemStore::open(&root.join("stems"), 1 << 20, store.as_ref()).unwrap());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router(app)).await.unwrap() });
    let response = Client::new()
        .post(format!("{url}/api/v1/recordings"))
        .header("x-file-name", "song.wav")
        .body(recording())
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let hash = manifest(&url).await.recordings[0].hash.clone();
    Server { url, root, hash }
}

async fn manifest(url: &str) -> SyncManifestDto {
    Client::new()
        .get(format!("{url}/api/v1/sync/manifest"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap()
}

fn package(hash: &str) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for (file, bytes) in [("stems/a.ogg", LOW), ("stems/b.ogg", HIGH)] {
        writer.start_file(file, options).unwrap();
        writer.write_all(bytes).unwrap();
    }
    let manifest = json!({
        "format_version": 1,
        "recording": {"content_hash": hash, "title": "song"},
        "stems": [
            {"name": "bass", "file": "stems/a.ogg"},
            {"name": "other", "file": "stems/b.ogg"},
        ],
        "analysis": {
            "downbeats_ms": [0, 1000],
            "sections": [{"start_ms": 0, "end_ms": 900, "label": "intro"}],
        },
    });
    writer.start_file("manifest.json", options).unwrap();
    writer.write_all(manifest.to_string().as_bytes()).unwrap();
    writer.finish().unwrap().into_inner()
}

async fn import(url: &str, bytes: Vec<u8>) -> StatusCode {
    Client::new()
        .post(format!("{url}/api/v1/stem-packages"))
        .body(bytes)
        .send()
        .await
        .unwrap()
        .status()
}

#[tokio::test]
async fn a_stem_set_is_read_as_a_package_and_is_the_same_on_the_other_server() {
    let one = server("one").await;
    let two = server("two").await;
    assert_eq!(one.hash, two.hash, "the same audio is the same recording");
    assert_eq!(import(&one.url, package(&one.hash)).await, StatusCode::OK);

    let fingerprint = |found: &SyncManifestDto| found.recordings[0].state.stem_sets.clone();
    let before = fingerprint(&manifest(&one.url).await);
    assert_eq!(before.keys().collect::<Vec<_>>(), ["imported"]);
    assert!(fingerprint(&manifest(&two.url).await).is_empty());

    let response = Client::new()
        .get(format!(
            "{}/api/v1/sync/stems/{}/imported",
            one.url, one.hash
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "application/zip");
    let bytes = response.bytes().await.unwrap().to_vec();
    assert_eq!(import(&two.url, bytes).await, StatusCode::OK);

    assert_eq!(fingerprint(&manifest(&two.url).await), before);
    // Whatever the package brings along, the first server is unchanged.
    assert_eq!(fingerprint(&manifest(&one.url).await), before);

    let _ = std::fs::remove_dir_all(one.root);
    let _ = std::fs::remove_dir_all(two.root);
}

#[tokio::test]
async fn a_set_the_recording_does_not_have_is_not_found() {
    let one = server("none").await;
    for path in [
        format!("/api/v1/sync/stems/{}/imported", one.hash),
        format!("/api/v1/sync/stems/{}/demucs", one.hash),
        "/api/v1/sync/stems/xyz/imported".to_owned(),
    ] {
        let response = Client::new()
            .get(format!("{}{path}", one.url))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
    }
    let _ = std::fs::remove_dir_all(one.root);
}

#[tokio::test]
async fn one_recording_is_read_by_its_hash() {
    let one = server("single").await;
    let found: SyncRecordingDto = Client::new()
        .get(format!("{}/api/v1/sync/recordings/{}", one.url, one.hash))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(found.hash, one.hash);
    assert_eq!(found.state.title, "song");
    let missing = Client::new()
        .get(format!("{}/api/v1/sync/recordings/nope", one.url))
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    let _ = std::fs::remove_dir_all(one.root);
}
