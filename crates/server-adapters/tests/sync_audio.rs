//! The audio of a recording between two servers: read by its hash, written with a check of it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use reqwest::{Client, StatusCode};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::Arc;
use veltrunox_protocol::SyncManifestDto;
use veltrunox_server_adapters::{AppState, SqliteStore, SystemClock, UploadStore, router};

const RATE: u32 = 8_000;

/// Mono 16-bit WAV of a tone.
fn wav(seconds: u32, hertz: f64) -> Vec<u8> {
    let samples: Vec<i16> = (0..seconds * RATE)
        .map(|frame| {
            let time = f64::from(frame) / f64::from(RATE);
            (0.3 * (2.0 * std::f64::consts::PI * hertz * time).sin() * f64::from(i16::MAX)) as i16
        })
        .collect();
    let data_bytes = (samples.len() * 2) as u32;
    let mut bytes = Vec::new();
    bytes.extend(b"RIFF");
    bytes.extend((36 + data_bytes).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(RATE.to_le_bytes());
    bytes.extend((RATE * 2).to_le_bytes());
    bytes.extend(2_u16.to_le_bytes());
    bytes.extend(16_u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(data_bytes.to_le_bytes());
    for sample in samples {
        bytes.extend(sample.to_le_bytes());
    }
    bytes
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// An open server that takes uploads into a directory of its own.
async fn server(name: &str) -> (String, PathBuf) {
    let directory =
        std::env::temp_dir().join(format!("veltrunox-sync-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    let store = Arc::new(SqliteStore::in_memory().unwrap());
    let uploads = UploadStore::open(&directory, 50 << 20, store.as_ref()).unwrap();
    let app = AppState::new(store, Arc::new(SystemClock::new())).with_uploads(uploads);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router(app)).await.unwrap() });
    (format!("http://{address}"), directory)
}

async fn upload(url: &str, name: &str, bytes: Vec<u8>, hash: Option<&str>) -> reqwest::Response {
    let mut request = Client::new()
        .post(format!("{url}/api/v1/recordings"))
        .header("x-file-name", name)
        .body(bytes);
    if let Some(hash) = hash {
        request = request.header("x-content-sha256", hash);
    }
    request.send().await.unwrap()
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

#[tokio::test]
async fn audio_is_read_by_its_hash_and_written_to_another_server_with_a_check() {
    let (one, one_files) = server("one").await;
    let (two, two_files) = server("two").await;
    let bytes = wav(2, 440.0);
    let hash = sha256(&bytes);
    assert_eq!(
        upload(&one, "Tone.wav", bytes.clone(), None).await.status(),
        StatusCode::CREATED
    );
    assert_eq!(manifest(&one).await.recordings[0].hash, hash);

    let response = Client::new()
        .get(format!("{one}/api/v1/sync/audio/{hash}"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let name = response.headers()["x-file-name"]
        .to_str()
        .unwrap()
        .to_owned();
    assert_eq!(name, "Tone.wav");
    assert_eq!(
        response.headers()["content-length"],
        bytes.len().to_string()
    );
    let read = response.bytes().await.unwrap();
    assert_eq!(read.as_ref(), bytes.as_slice());

    // The other server refuses a file that is not the one meant, and keeps nothing of it.
    let wrong = sha256(b"something else");
    let refused = upload(&two, &name, read.to_vec(), Some(&wrong)).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(manifest(&two).await.recordings.is_empty());
    let bad = upload(&two, &name, read.to_vec(), Some("not a hash")).await;
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

    let stored = upload(&two, &name, read.to_vec(), Some(&hash)).await;
    assert_eq!(stored.status(), StatusCode::CREATED);
    let found = manifest(&two).await;
    assert_eq!(found.recordings.len(), 1);
    assert_eq!(found.recordings[0].hash, hash);
    assert_eq!(found.recordings[0].state.title, "Tone");

    // The same audio again is the recording it already is.
    let again = upload(&two, &name, read.to_vec(), Some(&hash)).await;
    assert_eq!(again.status(), StatusCode::OK);

    let _ = std::fs::remove_dir_all(one_files);
    let _ = std::fs::remove_dir_all(two_files);
}

#[tokio::test]
async fn audio_that_the_server_does_not_have_is_not_found() {
    let (url, files) = server("missing").await;
    for hash in [sha256(b"nothing"), "xyz".to_owned()] {
        let response = Client::new()
            .get(format!("{url}/api/v1/sync/audio/{hash}"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{hash}");
    }
    let _ = std::fs::remove_dir_all(files);
}
