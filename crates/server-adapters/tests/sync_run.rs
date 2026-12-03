//! A library sync between two real servers (ADR-019): the one that runs it and its peer.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use reqwest::{Client, Method, StatusCode};
use serde_json::{Value, json};
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::sync::Arc;
use veltrunox_protocol::{SyncManifestDto, SyncRecordingDto};
use veltrunox_server_adapters::{
    AppState, Argon2Hasher, Outcome, RandomTokens, RunControl, SqliteStore, StemStore, SystemClock,
    SystemWallClock, UploadStore, preview, router, run,
};
use veltrunox_server_app::{
    AccountService, ApiTokenService, PeerConfig, PeerRepository, SyncStateRepository,
};
use zip::{ZipWriter, write::SimpleFileOptions};

const LOW: &[u8] = include_bytes!("fixtures/stem-110.ogg");
const HIGH: &[u8] = include_bytes!("fixtures/stem-880.ogg");
const RATE: u32 = 22_050;
const PASSWORD: &str = "correct horse battery";

/// Two seconds of a tone as mono 16-bit WAV; `hertz` makes the audio, and so the recording, differ.
fn wav(hertz: f64) -> Vec<u8> {
    let frames = RATE * 2;
    let data = frames * 2;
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
    for frame in 0..frames {
        let time = f64::from(frame) / f64::from(RATE);
        let sample = (0.3 * (2.0 * std::f64::consts::PI * hertz * time).sin() * 32767.0) as i16;
        bytes.extend(sample.to_le_bytes());
    }
    bytes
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

struct Node {
    url: String,
    app: AppState,
    store: Arc<SqliteStore>,
    root: PathBuf,
    /// The admin's token on a server that asks for one.
    token: Option<String>,
}

async fn node(name: &str, secured: bool) -> Node {
    let root = std::env::temp_dir().join(format!("veltrunox-run-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let store = Arc::new(SqliteStore::in_memory().unwrap());
    let mut app = AppState::new(store.clone(), Arc::new(SystemClock::new()))
        .with_uploads(UploadStore::open(&root.join("media"), 8 << 20, store.as_ref()).unwrap())
        .with_stems(StemStore::open(&root.join("stems"), 8 << 20, store.as_ref()).unwrap());
    if secured {
        let accounts = Arc::new(
            AccountService::new(
                store.clone(),
                store.clone(),
                Arc::new(Argon2Hasher::new()),
                Arc::new(RandomTokens),
                Arc::new(SystemWallClock),
            )
            .unwrap(),
        );
        let tokens = Arc::new(ApiTokenService::new(
            store.clone(),
            Arc::new(RandomTokens),
            Arc::new(SystemWallClock),
        ));
        app = app.with_accounts(accounts).with_api_tokens(tokens);
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let served = app.clone();
    tokio::spawn(async move { axum::serve(listener, router(served)).await.unwrap() });
    let mut node = Node {
        url,
        app,
        store,
        root,
        token: None,
    };
    if secured {
        let session = node
            .call(
                Method::POST,
                "/api/v1/setup",
                json!({"user_name": "root", "password": PASSWORD}),
            )
            .await
            .1;
        node.token = Some(session["token"].as_str().unwrap().to_owned());
    }
    node
}

impl Node {
    async fn call(&self, method: Method, path: &str, body: Value) -> (StatusCode, Value) {
        let mut request = Client::new().request(method, format!("{}{path}", self.url));
        if let Some(token) = &self.token {
            request = request.bearer_auth(token);
        }
        let response = if body.is_null() {
            request.send().await
        } else {
            request.json(&body).send().await
        }
        .unwrap();
        let status = response.status();
        let text = response.text().await.unwrap();
        (status, serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    async fn upload(&self, title: &str, audio: Vec<u8>) -> u64 {
        let mut request = Client::new()
            .post(format!("{}/api/v1/recordings", self.url))
            .header("x-file-name", format!("{title}.wav"))
            .body(audio);
        if let Some(token) = &self.token {
            request = request.bearer_auth(token);
        }
        let response = request.send().await.unwrap();
        assert!(response.status().is_success());
        let body: Value = response.json().await.unwrap();
        body["id"].as_u64().unwrap()
    }

    async fn import_stems(&self, hash: &str) {
        let mut request = Client::new()
            .post(format!("{}/api/v1/stem-packages", self.url))
            .body(package(hash));
        if let Some(token) = &self.token {
            request = request.bearer_auth(token);
        }
        assert_eq!(request.send().await.unwrap().status(), StatusCode::OK);
    }

    /// The library as the manifest shows it: what the sync compares.
    async fn manifest(&self) -> SyncManifestDto {
        let mut request = Client::new().get(format!("{}/api/v1/sync/manifest", self.url));
        if let Some(token) = &self.token {
            request = request.bearer_auth(token);
        }
        request.send().await.unwrap().json().await.unwrap()
    }

    async fn recording(&self, hash: &str) -> Option<SyncRecordingDto> {
        self.manifest()
            .await
            .recordings
            .into_iter()
            .find(|recording| recording.hash == hash)
    }

    fn hashes(manifest: &SyncManifestDto) -> Vec<String> {
        manifest.recordings.iter().map(|r| r.hash.clone()).collect()
    }

    async fn bookmarks(&self, id: u64) -> Value {
        self.call(
            Method::GET,
            &format!("/api/v1/recordings/{id}/bookmarks"),
            Value::Null,
        )
        .await
        .1
    }
}

/// A peer that asks for a sync token, and an initiator that has it. Returns the two.
async fn pair(name: &str) -> (Node, Node) {
    let local = node(&format!("{name}-local"), false).await;
    let peer = node(&format!("{name}-peer"), true).await;
    let (_, created) = peer
        .call(
            Method::POST,
            "/api/v1/tokens",
            json!({"name": "sync", "scope": "sync"}),
        )
        .await;
    local
        .store
        .save_peer(
            None,
            &PeerConfig {
                name: "Peer".into(),
                url: peer.url.clone(),
                token: created["token"].as_str().unwrap().to_owned(),
                ca_pem: None,
                allow_plain: true,
            },
        )
        .unwrap();
    (local, peer)
}

/// Runs a sync with the conflicts as the preview preselects them.
async fn sync(local: &Node) -> (veltrunox_server_adapters::Report, usize) {
    let app = local.app.clone();
    tokio::task::spawn_blocking(move || {
        let found = preview(&app, first_peer(&app)).unwrap();
        let count = found.items.len();
        (run(&app, &found, &RunControl::default()).unwrap(), count)
    })
    .await
    .unwrap()
}

/// The first peer the initiator knows.
fn first_peer(app: &AppState) -> u64 {
    app.peers.peers().unwrap()[0].id
}

fn assert_done(report: &veltrunox_server_adapters::Report) {
    for item in &report.items {
        assert_eq!(item.outcome, Outcome::Done, "{}", item.title);
    }
    assert!(report.completed, "{report:?}");
}

#[tokio::test]
async fn two_libraries_become_one_and_stay_so() {
    let (local, peer) = pair("first").await;
    let mine = wav(440.0);
    let yours = wav(220.0);
    let mine_id = local.upload("Mine", mine).await;
    let yours_id = peer.upload("Yours", yours).await;
    let mine_hash = local.manifest().await.recordings[0].hash.clone();
    let yours_hash = peer.manifest().await.recordings[0].hash.clone();
    local.import_stems(&mine_hash).await;
    local
        .call(
            Method::POST,
            &format!("/api/v1/recordings/{mine_id}/labels"),
            json!({"name": "Verse", "position_ms": 300}),
        )
        .await;
    peer.call(
        Method::POST,
        &format!("/api/v1/recordings/{yours_id}/regions"),
        json!({"name": "Chorus", "range": {"start_ms": 100, "end_ms": 900}}),
    )
    .await;

    let (report, count) = sync(&local).await;
    assert_eq!(count, 2);
    assert_done(&report);

    // Both have both recordings, in the same state, with the same identities.
    let (here, there) = (local.manifest().await, peer.manifest().await);
    let mut hashes = Node::hashes(&here);
    hashes.sort();
    let mut expected = vec![mine_hash.clone(), yours_hash.clone()];
    expected.sort();
    assert_eq!(hashes, expected);
    assert_eq!(Node::hashes(&there).len(), 2);
    for hash in [&mine_hash, &yours_hash] {
        let (a, b) = (
            local.recording(hash).await.unwrap(),
            peer.recording(hash).await.unwrap(),
        );
        assert_eq!(a.state, b.state, "{hash}");
    }
    let state = local.recording(&mine_hash).await.unwrap().state;
    assert_eq!(state.labels.len(), 1);
    assert_eq!(state.stem_sets.len(), 1, "the stems came along");
    assert_eq!(state.settings.selected_stems.as_deref(), Some("imported"));

    // Each side knows the other now, and nothing is left to do.
    assert_eq!(local.store.counterparts().unwrap().len(), 1);
    assert_eq!(peer.store.counterparts().unwrap().len(), 1);
    let (report, count) = sync(&local).await;
    assert_eq!(count, 0, "{report:?}");
    assert_done(&report);

    let _ = std::fs::remove_dir_all(&local.root);
    let _ = std::fs::remove_dir_all(&peer.root);
}

#[tokio::test]
async fn later_changes_and_deletions_travel_both_ways() {
    let (local, peer) = pair("later").await;
    let a = local.upload("A", wav(300.0)).await;
    let b = peer.upload("B", wav(500.0)).await;
    let a_hash = local.manifest().await.recordings[0].hash.clone();
    let b_hash = peer.manifest().await.recordings[0].hash.clone();
    let (_, label) = local
        .call(
            Method::POST,
            &format!("/api/v1/recordings/{a}/labels"),
            json!({"name": "One", "position_ms": 100}),
        )
        .await;
    assert_done(&sync(&local).await.0);

    // The label is renamed here; the other recording is deleted on the peer and its title changed
    // here, which counts as a change and cancels the deletion.
    local
        .call(
            Method::PUT,
            &format!("/api/v1/labels/{}", label["id"]),
            json!({"expected_version": label["version"], "name": "Uno", "position_ms": 100}),
        )
        .await;
    let (report, count) = sync(&local).await;
    assert_eq!(count, 1, "{report:?}");
    assert_done(&report);
    let named = |node: &Node| {
        let hash = a_hash.clone();
        let node_url = node.url.clone();
        let token = node.token.clone();
        async move {
            let mut request = Client::new().get(format!("{node_url}/api/v1/sync/manifest"));
            if let Some(token) = token {
                request = request.bearer_auth(token);
            }
            let manifest: SyncManifestDto = request.send().await.unwrap().json().await.unwrap();
            manifest
                .recordings
                .into_iter()
                .find(|recording| recording.hash == hash)
                .unwrap()
                .state
                .labels
                .values()
                .map(|label| label.name.clone())
                .collect::<Vec<_>>()
        }
    };
    assert_eq!(named(&peer).await, ["Uno"]);
    assert_eq!(named(&local).await, ["Uno"]);

    // A deletion that nobody changed in the meantime is carried over.
    let (status, _) = peer
        .call(
            Method::DELETE,
            &format!("/api/v1/recordings/{b}"),
            Value::Null,
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (report, count) = sync(&local).await;
    assert_eq!(count, 1, "{report:?}");
    assert_done(&report);
    assert!(local.recording(&b_hash).await.is_none());
    assert!(peer.recording(&b_hash).await.is_none());
    assert_eq!(local.recording(&a_hash).await.unwrap().state.title, "A");

    let _ = std::fs::remove_dir_all(&local.root);
    let _ = std::fs::remove_dir_all(&peer.root);
}

#[tokio::test]
async fn a_change_on_each_side_to_the_same_item_is_left_for_the_person_to_decide() {
    let (local, peer) = pair("conflict").await;
    let id = local.upload("C", wav(350.0)).await;
    let hash = local.manifest().await.recordings[0].hash.clone();
    let (_, label) = local
        .call(
            Method::POST,
            &format!("/api/v1/recordings/{id}/labels"),
            json!({"name": "Start", "position_ms": 100}),
        )
        .await;
    assert_done(&sync(&local).await.0);

    // Both rename the label within the uncertainty of the clocks.
    local
        .call(
            Method::PUT,
            &format!("/api/v1/labels/{}", label["id"]),
            json!({"expected_version": label["version"], "name": "Here", "position_ms": 100}),
        )
        .await;
    let on_peer = peer.bookmarks(1).await;
    peer.call(
        Method::PUT,
        &format!("/api/v1/labels/{}", on_peer["labels"][0]["id"]),
        json!({
            "expected_version": on_peer["labels"][0]["version"],
            "name": "There", "position_ms": 100
        }),
    )
    .await;

    let app = local.app.clone();
    let (undecided, report) = tokio::task::spawn_blocking(move || {
        let mut found = preview(&app, first_peer(&app)).unwrap();
        let undecided = found.undecided_count();
        // Left as it is, the sync changes nothing about the label.
        let report = run(&app, &found, &RunControl::default()).unwrap();
        // Choosing this server's name makes the second run carry it over.
        for item in &mut found.items {
            if let veltrunox_core::RecordingAction::Merge(plan) = &mut item.action {
                plan.for_each_conflict(|conflict| {
                    if let veltrunox_core::ConflictRef::Label(_, conflict) = conflict {
                        conflict.choose(veltrunox_core::Side::Local);
                    }
                });
            }
        }
        (undecided, (report, found))
    })
    .await
    .unwrap();
    assert_eq!(undecided, 1);
    let (first_report, decided) = report;
    assert_done(&first_report);
    let label_of = |dto: &SyncRecordingDto| dto.state.labels.values().next().unwrap().name.clone();
    assert_eq!(label_of(&local.recording(&hash).await.unwrap()), "Here");
    assert_eq!(label_of(&peer.recording(&hash).await.unwrap()), "There");

    let app = local.app.clone();
    let second = tokio::task::spawn_blocking(move || {
        // The state the preview saw is still the state, so the decided plan applies.
        run(&app, &decided, &RunControl::default()).unwrap()
    })
    .await
    .unwrap();
    assert_done(&second);
    assert_eq!(label_of(&peer.recording(&hash).await.unwrap()), "Here");

    let _ = std::fs::remove_dir_all(&local.root);
    let _ = std::fs::remove_dir_all(&peer.root);
}

#[tokio::test]
async fn a_sync_that_is_stopped_is_not_complete_and_a_peer_that_is_not_there_is_reported() {
    let (local, peer) = pair("stop").await;
    local.upload("S", wav(330.0)).await;
    let app = local.app.clone();
    let report = tokio::task::spawn_blocking(move || {
        let found = preview(&app, first_peer(&app)).unwrap();
        let control = RunControl::default();
        control.cancel();
        run(&app, &found, &control).unwrap()
    })
    .await
    .unwrap();
    assert!(report.cancelled);
    assert!(!report.completed);
    assert!(matches!(report.items[0].outcome, Outcome::Skipped(_)));
    assert!(peer.manifest().await.recordings.is_empty());
    // The peer is known, but nothing is covered yet.
    assert!(
        local
            .store
            .counterparts()
            .unwrap()
            .iter()
            .all(|counterpart| counterpart.synced_until_ms == 0)
    );

    // A peer that has gone away is an error of the preview.
    let gone = local
        .store
        .save_peer(
            None,
            &PeerConfig {
                name: "Gone".into(),
                url: "http://127.0.0.1:1".into(),
                token: "vxt_x".into(),
                ca_pem: None,
                allow_plain: true,
            },
        )
        .unwrap();
    let app = local.app.clone();
    let error = tokio::task::spawn_blocking(move || preview(&app, gone).unwrap_err())
        .await
        .unwrap();
    assert!(error.to_string().contains("cannot be reached"), "{error}");

    let _ = std::fs::remove_dir_all(&local.root);
    let _ = std::fs::remove_dir_all(&peer.root);
}

#[tokio::test]
async fn the_session_keeps_one_preview_and_runs_one_sync_at_a_time() {
    use veltrunox_server_adapters::SyncError;
    let (local, peer) = pair("session").await;
    local.upload("Sess", wav(410.0)).await;
    let app = local.app.clone();
    let status = tokio::task::spawn_blocking(move || {
        let session = app.sync_session.clone();
        assert!(matches!(session.start(&app), Err(SyncError::NoPreview)));
        session.preview(&app, first_peer(&app)).unwrap();
        assert!(session.status().has_preview);
        assert_eq!(session.with_preview(|found| found.items.len()), Some(1));

        session.start(&app).unwrap();
        // While it runs, neither another preview nor another run is taken.
        assert!(matches!(
            session.preview(&app, first_peer(&app)),
            Err(SyncError::Busy)
        ));
        assert!(matches!(session.start(&app), Err(SyncError::Busy)));
        let started = std::time::Instant::now();
        loop {
            let status = session.status();
            if !status.running && status.last.is_some() {
                break status;
            }
            assert!(started.elapsed().as_secs() < 30, "the sync does not end");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    })
    .await
    .unwrap();
    assert!(!status.has_preview);
    let report = status.last.unwrap().unwrap();
    assert_done(&report);
    assert_eq!(status.progress.total, 0, "nothing is running any more");
    assert_eq!(peer.manifest().await.recordings.len(), 1);

    let _ = std::fs::remove_dir_all(&local.root);
    let _ = std::fs::remove_dir_all(&peer.root);
}

/// A peer and an initiator that does not know it yet; returns the sync token of the peer too.
async fn unconfigured(name: &str) -> (Node, Node, String) {
    let local = node(&format!("{name}-local"), false).await;
    let peer = node(&format!("{name}-peer"), true).await;
    let (_, created) = peer
        .call(
            Method::POST,
            "/api/v1/tokens",
            json!({"name": "sync", "scope": "sync"}),
        )
        .await;
    let token = created["token"].as_str().unwrap().to_owned();
    (local, peer, token)
}

fn code(answer: &(StatusCode, Value)) -> (StatusCode, Option<&str>) {
    (answer.0, answer.1["code"].as_str())
}

/// Keeps a peer as a pairing would and returns its id.
fn keep_peer(local: &Node, url: &str, token: &str) -> u64 {
    local
        .store
        .save_peer(
            None,
            &PeerConfig {
                name: "Pi".into(),
                url: url.into(),
                token: token.into(),
                ca_pem: None,
                allow_plain: true,
            },
        )
        .unwrap()
}

#[tokio::test]
async fn a_peer_check_names_what_to_do_and_the_token_is_never_shown() {
    let (local, peer, token) = unconfigured("peer").await;
    let check = |id: u64| {
        let path = format!("/api/v1/sync/peers/{id}/check");
        let local = &local;
        async move { local.call(Method::POST, &path, Value::Null).await.1 }
    };
    let ready = keep_peer(&local, &peer.url, &token);
    let revoked = keep_peer(&local, &peer.url, "vxt_wrong");
    let gone = keep_peer(&local, "http://127.0.0.1:1", &token);
    assert_eq!(check(ready).await["state"], "ready");
    assert_eq!(check(revoked).await["state"], "pair_again");
    let unreachable = check(gone).await;
    assert_eq!(unreachable["state"], "unreachable");
    assert!(unreachable["detail"].is_string());
    assert_eq!(
        code(
            &local
                .call(Method::POST, "/api/v1/sync/peers/999/check", Value::Null)
                .await
        ),
        (StatusCode::NOT_FOUND, Some("sync_unknown_peer"))
    );

    let (_, listed) = local
        .call(Method::GET, "/api/v1/sync/peers", Value::Null)
        .await;
    assert_eq!(listed["peers"].as_array().unwrap().len(), 3);
    assert!(!listed.to_string().contains(&token));

    let (status, _) = local
        .call(
            Method::DELETE,
            &format!("/api/v1/sync/peers/{gone}"),
            Value::Null,
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    // The single-peer path of the first interface is gone.
    let (status, _) = local
        .call(Method::GET, "/api/v1/sync/peer", Value::Null)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let _ = std::fs::remove_dir_all(&local.root);
    let _ = std::fs::remove_dir_all(&peer.root);
}

async fn wait_until_done(local: &Node) -> Value {
    for _ in 0..600 {
        let (_, status) = local
            .call(Method::GET, "/api/v1/sync/status", Value::Null)
            .await;
        if status["running"] == false && !status["last"].is_null() {
            return status;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the sync does not end");
}

#[tokio::test]
async fn a_sync_is_run_through_the_endpoints_with_a_conflict_decided_on_the_way() {
    let (local, peer) = pair("endpoints").await;
    let id = local.upload("E", wav(360.0)).await;
    let (_, label) = local
        .call(
            Method::POST,
            &format!("/api/v1/recordings/{id}/labels"),
            json!({"name": "Start", "position_ms": 100}),
        )
        .await;
    let nothing = local
        .call(Method::GET, "/api/v1/sync/preview", Value::Null)
        .await;
    assert_eq!(
        code(&nothing),
        (StatusCode::CONFLICT, Some("sync_no_preview"))
    );
    let nothing = local
        .call(Method::POST, "/api/v1/sync/run", Value::Null)
        .await;
    assert_eq!(
        code(&nothing),
        (StatusCode::CONFLICT, Some("sync_no_preview"))
    );

    // The first sync brings the recording over.
    let (status, first) = local
        .call(Method::POST, "/api/v1/sync/preview", Value::Null)
        .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["first_sync"], true);
    assert_eq!(first["items"][0]["kind"], "to_peer");
    assert_eq!(first["removals_here"], 0);
    let run = local
        .call(Method::POST, "/api/v1/sync/run", Value::Null)
        .await;
    assert_eq!(run.0, StatusCode::ACCEPTED);
    let done = wait_until_done(&local).await;
    assert_eq!(done["last"]["report"]["completed"], true, "{done}");

    // Both rename the label; the times cannot tell which came later.
    local
        .call(
            Method::PUT,
            &format!("/api/v1/labels/{}", label["id"]),
            json!({"expected_version": label["version"], "name": "Here", "position_ms": 100}),
        )
        .await;
    let on_peer = peer.bookmarks(1).await;
    peer.call(
        Method::PUT,
        &format!("/api/v1/labels/{}", on_peer["labels"][0]["id"]),
        json!({
            "expected_version": on_peer["labels"][0]["version"],
            "name": "There", "position_ms": 100
        }),
    )
    .await;

    let (_, preview) = local
        .call(Method::POST, "/api/v1/sync/preview", Value::Null)
        .await;
    assert_eq!(preview["first_sync"], false);
    assert_eq!(preview["undecided"], 1);
    let conflict = &preview["items"][0]["conflicts"][0];
    assert_eq!(conflict["kind"], "label");
    assert!(conflict["chosen"].is_null());
    assert!(conflict["local"].as_str().unwrap().starts_with("Here"));
    assert!(conflict["remote"].as_str().unwrap().starts_with("There"));

    let unknown = local
        .call(
            Method::PUT,
            "/api/v1/sync/preview/choices",
            json!({"choices": [{"hash": "x", "kind": "title", "side": "local"}]}),
        )
        .await;
    assert_eq!(
        code(&unknown),
        (StatusCode::NOT_FOUND, Some("sync_conflict_unknown"))
    );
    let (status, decided) = local
        .call(
            Method::PUT,
            "/api/v1/sync/preview/choices",
            json!({"choices": [{
                "hash": preview["items"][0]["hash"], "kind": "label",
                "uid": conflict["uid"], "side": "local"
            }]}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{decided}");
    assert_eq!(decided["undecided"], 0);
    assert_eq!(decided["items"][0]["to_peer"], 1);

    let run = local
        .call(Method::POST, "/api/v1/sync/run", Value::Null)
        .await;
    assert_eq!(run.0, StatusCode::ACCEPTED);
    let done = wait_until_done(&local).await;
    assert_eq!(done["last"]["report"]["completed"], true, "{done}");
    assert_eq!(peer.bookmarks(1).await["labels"][0]["name"], "Here");
    // The kept preview is used up.
    let (status, _) = local
        .call(Method::POST, "/api/v1/sync/run", Value::Null)
        .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // The peer is a known counterpart until it is forgotten.
    let (_, listed) = local
        .call(Method::GET, "/api/v1/sync/counterparts", Value::Null)
        .await;
    let known = listed["counterparts"][0]["instance_id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        listed["counterparts"][0]["synced_until_ms"]
            .as_u64()
            .unwrap()
            > 0
    );
    let path = format!("/api/v1/sync/counterparts/{known}");
    let (status, _) = local.call(Method::DELETE, &path, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = local.call(Method::DELETE, &path, Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let _ = std::fs::remove_dir_all(&local.root);
    let _ = std::fs::remove_dir_all(&peer.root);
}

#[tokio::test]
async fn the_client_core_pairs_with_a_peer_and_runs_a_sync() {
    use veltrunox_client_adapters::HttpServerLink;
    use veltrunox_client_app::{
        LinkError, PairRequest, PeerState, PreviewKind, SyncLink, Transport,
    };

    let (local, peer, _) = unconfigured("client").await;
    local.upload("Client", wav(380.0)).await;
    let link = HttpServerLink::new(&local.url);
    assert!(link.fetch_peers().await.unwrap().is_empty());

    let probed = link.probe_server(&peer.url).await.unwrap();
    assert_eq!(probed.transport, Transport::Plain);
    assert_eq!(probed.url, peer.url);

    // A refusal arrives with the code the interface words.
    let request = PairRequest {
        url: probed.url.clone(),
        fingerprint: None,
        allow_plain: true,
        user_name: "root".into(),
        password: "not the password".into(),
    };
    match link.pair(&request).await {
        Err(LinkError::Refused(reason)) => assert_eq!(reason.code, "peer_password_refused"),
        other => panic!("a refusal was expected, got {other:?}"),
    }
    let unconfirmed = PairRequest {
        allow_plain: false,
        password: PASSWORD.into(),
        ..request.clone()
    };
    match link.pair(&unconfirmed).await {
        Err(LinkError::Refused(reason)) => assert_eq!(reason.code, "peer_plain_not_confirmed"),
        other => panic!("a refusal was expected, got {other:?}"),
    }
    assert!(link.fetch_peers().await.unwrap().is_empty(), "nothing kept");

    let paired = link
        .pair(&PairRequest {
            password: PASSWORD.into(),
            ..request
        })
        .await
        .unwrap();
    assert!(paired.allow_plain);
    assert_eq!(link.fetch_peers().await.unwrap(), vec![paired.clone()]);
    assert_eq!(link.check_peer(paired.id).await.unwrap(), PeerState::Ready);
    let visibility = link.fetch_visibility().await.unwrap();
    assert!(visibility.visible);
    assert!(!link.set_visibility(false).await.unwrap().visible);

    let preview = link.make_sync_preview(paired.id).await.unwrap();
    assert!(preview.first_sync);
    assert_eq!(preview.items[0].kind, PreviewKind::ToPeer);
    assert_eq!(preview.undecided, 0);
    link.start_sync().await.unwrap();
    let report = loop {
        let status = link.fetch_sync_status().await.unwrap();
        if !status.running
            && let Some(last) = status.last
        {
            break last.report.unwrap();
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    };
    assert!(report.completed);
    assert_eq!(peer.manifest().await.recordings.len(), 1);

    let known = link.fetch_counterparts().await.unwrap();
    assert_eq!(known.len(), 1);
    link.forget_counterpart(&known[0].instance_id)
        .await
        .unwrap();
    assert!(link.fetch_counterparts().await.unwrap().is_empty());
    link.remove_peer(paired.id).await.unwrap();
    assert!(link.fetch_peers().await.unwrap().is_empty());

    let _ = std::fs::remove_dir_all(&local.root);
    let _ = std::fs::remove_dir_all(&peer.root);
}
