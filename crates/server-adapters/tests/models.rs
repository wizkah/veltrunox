//! Downloading, offering and deleting the models of the analysis (ADR-018), from a source
//! of the test's own, through the client adapter.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::{Router, body::Body, routing::get};
use sha2::{Digest, Sha256};
use std::{convert::Infallible, path::Path, sync::Arc, time::Duration};
use veltrunox_client_adapters::HttpServerLink;
use veltrunox_client_app::{
    Credentials, LinkError, ModelLink, ModelState, NewUser, ServerLink, StemLink,
};
use veltrunox_core::{
    CatalogueModel, ModelEntry, ModelFile, ModelTerms, RecordingId, RecordingTitle, Role,
    SplitModel,
};
use veltrunox_server_adapters::{
    AppState, Argon2Hasher, ChosenSeparator, MODEL_FILE, RandomTokens, SqliteStore, StemStore,
    SystemClock, SystemWallClock, router,
};
use veltrunox_server_app::{
    AccountService, MediaCatalog, RecordingRepository, SeparationError, SessionTokens,
    StemSeparator,
};

const SPLIT: SplitModel = SplitModel::DemucsFour;
const MODEL: CatalogueModel = CatalogueModel::Split(SPLIT);
const CONTENT: &[u8] = b"stands for the weights of a model";

async fn serve(routes: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
    format!("http://{address}")
}

/// A source with the file, and one that goes on sending a piece of it for ever.
async fn source() -> String {
    let endless = || async {
        Body::from_stream(futures_util::stream::unfold((), |()| async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            Some((Ok::<_, Infallible>(vec![0u8; 1]), ()))
        }))
    };
    serve(
        Router::new()
            .route("/model", get(|| async { CONTENT }))
            .route("/endless", get(endless)),
    )
    .await
}

fn entry(url: String, bytes: u64) -> ModelEntry {
    ModelEntry {
        model: MODEL,
        url: url.clone(),
        files: vec![ModelFile {
            name: MODEL_FILE,
            url,
            bytes,
            sha256: Sha256::digest(CONTENT)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
        }],
        terms: ModelTerms::ResearchOnly,
    }
}

struct Server {
    link: HttpServerLink,
    data: tempfile::TempDir,
}

impl Server {
    fn model_folder(&self) -> std::path::PathBuf {
        self.data.path().join("models").join(MODEL.id())
    }
}

/// A server without sign-in whose analysis program comes with the graph of one model.
async fn server(offered: ModelEntry) -> Server {
    let data = tempfile::tempdir().unwrap();
    let models = data.path().join("models");
    let program = data.path().join("analyzer");
    let graphs = data.path().join("graphs").join(MODEL.id());
    std::fs::create_dir_all(&graphs).unwrap();
    std::fs::write(graphs.join("graph.onnx"), b"graph").unwrap();
    let app = app_with_recording()
        .with_stems(
            StemStore::open(
                &data.path().join("stems"),
                1 << 20,
                &SqliteStore::in_memory().unwrap(),
            )
            .unwrap(),
        )
        .with_stem_analysis(Arc::new(ChosenSeparator::new(
            Some((program.as_path(), models.as_path())),
            None,
        )))
        .with_models(vec![offered], &models, false);
    let url = serve(router(app)).await;
    Server {
        link: HttpServerLink::with_token(&url, None),
        data,
    }
}

fn app_with_recording() -> AppState {
    let store = Arc::new(SqliteStore::in_memory().unwrap());
    store.add(RecordingTitle::new("Song").unwrap()).unwrap();
    AppState::new(store, Arc::new(SystemClock::new()))
}

async fn state_once(link: &HttpServerLink, wanted: impl Fn(&ModelState) -> bool) -> ModelState {
    for _ in 0..200 {
        let state = link.fetch_models().await.unwrap().models[0].state.clone();
        if wanted(&state) {
            return state;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the model did not get there");
}

async fn splittable(link: &HttpServerLink) -> Vec<String> {
    link.fetch_stems(RecordingId::new(1))
        .await
        .unwrap()
        .split_models
}

fn files_in(folder: &Path) -> usize {
    std::fs::read_dir(folder).map_or(0, Iterator::count)
}

#[tokio::test]
async fn a_downloaded_model_can_be_split_with_until_it_is_deleted() {
    let source = source().await;
    let server = server(entry(format!("{source}/model"), CONTENT.len() as u64)).await;
    let link = &server.link;
    let list = link.fetch_models().await.unwrap();
    assert!(list.available);
    assert_eq!(list.models[0].state, ModelState::NotInstalled);
    assert!(splittable(link).await.is_empty());
    let refused = link.request_stem_analysis(RecordingId::new(1), SPLIT).await;
    assert!(
        matches!(&refused, Err(LinkError::Refused(reason)) if reason.code == "stems_model_not_installed"),
        "{refused:?}"
    );

    link.request_model_download(MODEL).await.unwrap();
    state_once(link, |state| *state == ModelState::Installed).await;

    assert_eq!(files_in(&server.model_folder()), 1);
    assert_eq!(splittable(link).await, [MODEL.id()]);

    link.remove_model(MODEL).await.unwrap();

    assert!(!server.model_folder().exists());
    assert!(splittable(link).await.is_empty());
}

#[tokio::test]
async fn a_file_with_another_checksum_is_not_kept() {
    let source = source().await;
    let mut offered = entry(format!("{source}/model"), CONTENT.len() as u64);
    offered.files[0].sha256 = "0".repeat(64);
    let server = server(offered).await;

    server.link.request_model_download(MODEL).await.unwrap();
    let state = state_once(&server.link, |state| matches!(state, ModelState::Failed(_))).await;

    assert_eq!(state, ModelState::Failed("model_checksum_wrong".to_owned()));
    assert!(!server.model_folder().exists());
}

#[tokio::test]
async fn a_source_that_refuses_is_a_failed_download() {
    let source = source().await;
    let server = server(entry(format!("{source}/nothing"), 5)).await;

    server.link.request_model_download(MODEL).await.unwrap();
    let state = state_once(&server.link, |state| matches!(state, ModelState::Failed(_))).await;

    assert_eq!(
        state,
        ModelState::Failed("model_download_failed".to_owned())
    );
    assert!(!server.model_folder().exists());
}

#[tokio::test]
async fn a_cancelled_download_leaves_nothing() {
    let source = source().await;
    let server = server(entry(format!("{source}/endless"), 1 << 20)).await;
    let link = &server.link;
    link.request_model_download(MODEL).await.unwrap();
    state_once(
        link,
        |state| matches!(state, ModelState::Downloading { received } if *received > 0),
    )
    .await;
    // Neither a second download nor deleting while it runs.
    assert!(link.request_model_download(MODEL).await.is_err());
    assert!(link.remove_model(MODEL).await.is_err());

    link.cancel_model_download(MODEL).await.unwrap();
    state_once(link, |state| *state == ModelState::NotInstalled).await;

    assert!(!server.model_folder().exists());
}

/// Splits until it is told to stop.
struct Busy(std::sync::Mutex<std::sync::mpsc::Receiver<()>>);

impl StemSeparator for Busy {
    fn splittable(&self) -> Vec<SplitModel> {
        vec![SPLIT]
    }

    fn finds_structure(&self) -> bool {
        false
    }

    fn separate(
        &self,
        _audio: &Path,
        _title: &str,
        _model: SplitModel,
        _package: &Path,
        _report: &dyn Fn(u8),
    ) -> Result<(), SeparationError> {
        let _ = self.0.lock().unwrap().recv_timeout(Duration::from_secs(20));
        Err("stopped".into())
    }

    fn find_structure(
        &self,
        _stems: &[(&str, &Path)],
        _output: &Path,
        _report: &dyn Fn(u8),
    ) -> Result<(), SeparationError> {
        Err("not asked".into())
    }
}

#[tokio::test]
async fn a_model_that_a_splitting_job_needs_is_not_deleted() {
    let data = tempfile::tempdir().unwrap();
    let models = data.path().join("models");
    std::fs::create_dir_all(models.join(MODEL.id())).unwrap();
    std::fs::write(models.join(MODEL.id()).join(MODEL_FILE), b"x").unwrap();
    let audio = data.path().join("song.wav");
    std::fs::write(&audio, b"x").unwrap();
    let store = Arc::new(SqliteStore::in_memory().unwrap());
    store
        .add_media(RecordingTitle::new("Song").unwrap(), &audio, "hash")
        .unwrap();
    let (stop, waiting) = std::sync::mpsc::channel();
    let app = AppState::new(store, Arc::new(SystemClock::new()))
        .with_stems(
            StemStore::open(
                &data.path().join("stems"),
                1 << 20,
                &SqliteStore::in_memory().unwrap(),
            )
            .unwrap(),
        )
        .with_stem_analysis(Arc::new(Busy(std::sync::Mutex::new(waiting))))
        .with_models(
            vec![entry("http://127.0.0.1:9".to_owned(), 1)],
            &models,
            false,
        );
    let link = HttpServerLink::with_token(&serve(router(app)).await, None);
    link.request_stem_analysis(RecordingId::new(1), SPLIT)
        .await
        .unwrap();

    let refused = link.remove_model(MODEL).await;

    assert!(
        matches!(&refused, Err(LinkError::Refused(reason)) if reason.code == "model_in_use"),
        "{refused:?}"
    );
    stop.send(()).unwrap();
}

#[tokio::test]
async fn a_server_without_a_program_for_them_has_no_models() {
    let url = serve(router(app_with_recording())).await;
    let link = HttpServerLink::with_token(&url, None);

    assert!(!link.fetch_models().await.unwrap().available);
    assert!(link.request_model_download(MODEL).await.is_err());
}

#[tokio::test]
async fn only_the_admin_sees_and_changes_the_models() {
    let store = Arc::new(SqliteStore::in_memory().unwrap());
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
    let url = serve(router(
        AppState::new(store, Arc::new(SystemClock::new())).with_accounts(accounts),
    ))
    .await;
    // Made up for this run.
    let password = RandomTokens.issue();
    let nobody = HttpServerLink::with_token(&url, None);
    assert!(matches!(
        nobody.fetch_models().await,
        Err(LinkError::Unauthorized)
    ));
    let admin = nobody
        .setup_first_admin(&Credentials {
            user_name: "root".to_owned(),
            password: password.clone(),
        })
        .await
        .unwrap();
    let admin = HttpServerLink::with_token(&url, Some(admin.token));
    admin
        .create_user(&NewUser {
            user_name: "ann".to_owned(),
            password: password.clone(),
            role: Role::User,
        })
        .await
        .unwrap();
    let user = nobody
        .sign_in(&Credentials {
            user_name: "ann".to_owned(),
            password,
        })
        .await
        .unwrap();
    let user = HttpServerLink::with_token(&url, Some(user.token));

    assert!(admin.fetch_models().await.is_ok());
    assert!(matches!(
        user.fetch_models().await,
        Err(LinkError::Forbidden)
    ));
    assert!(matches!(
        user.request_model_download(MODEL).await,
        Err(LinkError::Forbidden)
    ));
    assert!(matches!(
        user.cancel_model_download(MODEL).await,
        Err(LinkError::Forbidden)
    ));
    assert!(matches!(
        user.remove_model(MODEL).await,
        Err(LinkError::Forbidden)
    ));
}
