//! Setting a recording to a state and deleting it on a server, as a sync does (ADR-019).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::sync::Arc;
use veltrunox_protocol::{
    RangeDto, RecordingStateDto, SyncApplyDto, SyncDeleteDto, SyncLabelDto, SyncManifestDto,
    SyncRecordingDto, SyncRegionDto,
};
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

async fn server(name: &str) -> Server {
    let root = std::env::temp_dir().join(format!("veltrunox-apply-{name}-{}", std::process::id()));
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

impl Server {
    fn path(&self) -> String {
        format!("{}/api/v1/sync/recordings/{}", self.url, self.hash)
    }

    async fn state(&self) -> RecordingStateDto {
        let found: SyncRecordingDto = Client::new()
            .get(self.path())
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        found.state
    }

    async fn apply(
        &self,
        expected: &RecordingStateDto,
        desired: &RecordingStateDto,
    ) -> (StatusCode, Value) {
        let response = Client::new()
            .put(self.path())
            .json(&SyncApplyDto {
                expected: expected.clone(),
                desired: desired.clone(),
            })
            .send()
            .await
            .unwrap();
        let status = response.status();
        (status, response.json().await.unwrap_or(Value::Null))
    }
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
        "analysis": {"downbeats_ms": [0, 1000], "sections": []},
    });
    writer.start_file("manifest.json", options).unwrap();
    writer.write_all(manifest.to_string().as_bytes()).unwrap();
    writer.finish().unwrap().into_inner()
}

#[tokio::test]
async fn a_recording_is_set_to_the_state_the_sender_wants() {
    let server = server("set").await;
    let before = server.state().await;
    assert_eq!(before.title, "song");

    let mut wanted = before.clone();
    wanted.title = "Renamed".into();
    wanted.settings.speed = 0.8;
    wanted.settings.key_shift_semitones = -2;
    wanted.labels.insert(
        "label-a".into(),
        SyncLabelDto {
            name: "Verse".into(),
            position_ms: 100,
        },
    );
    wanted.regions.insert(
        "region-a".into(),
        SyncRegionDto {
            name: "Chorus".into(),
            range: RangeDto {
                start_ms: 200,
                end_ms: 900,
            },
        },
    );
    let (status, body) = server.apply(&before, &wanted).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(server.state().await, wanted);

    // The bookmarks kept the identity the sender gave them.
    let bookmarks: Value = Client::new()
        .get(format!("{}/api/v1/recordings/1/bookmarks", server.url))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(bookmarks["labels"][0]["uid"], "label-a");
    assert_eq!(bookmarks["regions"][0]["uid"], "region-a");

    // The same state again changes nothing, and is accepted.
    let (status, _) = server.apply(&wanted, &wanted).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let _ = std::fs::remove_dir_all(server.root);
}

#[tokio::test]
async fn a_recording_that_changed_meanwhile_is_left_as_it_is() {
    let server = server("stale").await;
    let seen = server.state().await;
    let mut other = seen.clone();
    other.settings.speed = 0.6;
    assert_eq!(server.apply(&seen, &other).await.0, StatusCode::NO_CONTENT);

    let mut wanted = seen.clone();
    wanted.title = "Late".into();
    let (status, body) = server.apply(&seen, &wanted).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "sync_changed_meanwhile");
    assert_eq!(server.state().await, other);
    let _ = std::fs::remove_dir_all(server.root);
}

#[tokio::test]
async fn a_state_with_stem_sets_the_recording_does_not_have_is_refused() {
    let server = server("invalid").await;
    let seen = server.state().await;
    let mut invented = seen.clone();
    invented.stem_sets.insert("demucs".into(), "abc".into());
    invented.settings.selected_stems = Some("demucs".into());
    let (status, body) = server.apply(&seen, &invented).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "sync_state_invalid");

    let mut bad_uid = seen.clone();
    bad_uid.labels.insert(
        "no good".into(),
        SyncLabelDto {
            name: "x".into(),
            position_ms: 1,
        },
    );
    assert_eq!(
        server.apply(&seen, &bad_uid).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(server.state().await, seen);
    let _ = std::fs::remove_dir_all(server.root);
}

#[tokio::test]
async fn a_stem_set_goes_away_with_the_state_that_leaves_it_out() {
    let server = server("stems").await;
    let imported = Client::new()
        .post(format!("{}/api/v1/stem-packages", server.url))
        .body(package(&server.hash))
        .send()
        .await
        .unwrap();
    assert_eq!(imported.status(), StatusCode::OK);
    let seen = server.state().await;
    assert_eq!(seen.stem_sets.len(), 1);
    assert_eq!(seen.settings.selected_stems.as_deref(), Some("imported"));

    // A set is only taken out, and one that is left in must be selected.
    let mut unselected = seen.clone();
    unselected.settings.selected_stems = None;
    assert_eq!(
        server.apply(&seen, &unselected).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let mut without = seen.clone();
    without.stem_sets.clear();
    without.settings.selected_stems = None;
    let (status, body) = server.apply(&seen, &without).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    let after = server.state().await;
    assert!(after.stem_sets.is_empty());
    assert_eq!(after.settings.selected_stems, None);
    let _ = std::fs::remove_dir_all(server.root);
}

#[tokio::test]
async fn a_recording_is_deleted_only_as_the_sender_saw_it() {
    let server = server("delete").await;
    let seen = server.state().await;
    let mut changed = seen.clone();
    changed.settings.speed = 0.7;
    server.apply(&seen, &changed).await;

    let delete = |expected: RecordingStateDto| {
        Client::new()
            .post(format!("{}/delete", server.path()))
            .json(&SyncDeleteDto { expected })
            .send()
    };
    assert_eq!(delete(seen).await.unwrap().status(), StatusCode::CONFLICT);
    assert_eq!(manifest(&server.url).await.recordings.len(), 1);

    assert_eq!(
        delete(changed.clone()).await.unwrap().status(),
        StatusCode::NO_CONTENT
    );
    let after = manifest(&server.url).await;
    assert!(after.recordings.is_empty());
    assert_eq!(after.deleted[0].hash, server.hash);
    // Deleting what is gone is a miss.
    assert_eq!(
        delete(changed).await.unwrap().status(),
        StatusCode::NOT_FOUND
    );
    let _ = std::fs::remove_dir_all(server.root);
}
