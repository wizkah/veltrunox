//! What the bridge hands the interface about the models of the analysis, against a stand-in
//! for the server.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::{
    Router,
    http::{StatusCode, header},
    routing::{delete, get, post},
};
use veltrunox_client_bridge::api::{
    ModelItem, analysis_models, cancel_model_download, delete_model, download_model,
};

const LIST: &str = r#"{"available":true,"models":[
    {"id":"demucs4","bytes":10,"source":"s","terms":"t","state":{"state":"not_installed"}},
    {"id":"demucs6","bytes":20,"source":"s","terms":"t","state":{"state":"downloading","received":5}},
    {"id":"bs4","bytes":30,"source":"s","terms":"t","state":{"state":"installed"}},
    {"id":"sw6","bytes":40,"source":"s","terms":"t","state":{"state":"failed","code":"model_checksum_wrong"}}
]}"#;

async fn server() -> String {
    let list = || async { ([(header::CONTENT_TYPE, "application/json")], LIST) };
    let routes = Router::new()
        .route("/api/v1/models", get(list))
        .route(
            "/api/v1/models/{id}",
            delete(|| async { StatusCode::NO_CONTENT }),
        )
        .route(
            "/api/v1/models/{id}/download",
            post(|| async { StatusCode::ACCEPTED }).delete(|| async { StatusCode::ACCEPTED }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
    format!("http://{address}")
}

fn state(model: &ModelItem) -> (bool, bool, u64, Option<&str>) {
    (
        model.installed,
        model.downloading,
        model.received,
        model.failure_code.as_deref(),
    )
}

#[tokio::test]
async fn every_state_of_a_model_reaches_the_interface() {
    let list = analysis_models(server().await).await.ok().unwrap();

    assert!(list.available);
    assert_eq!(list.models[0].id, "demucs4");
    assert_eq!(list.models[0].bytes, 10);
    let states: Vec<_> = list.models.iter().map(state).collect();
    assert_eq!(
        states,
        [
            (false, false, 0, None),
            (false, true, 5, None),
            (true, false, 0, None),
            (false, false, 0, Some("model_checksum_wrong")),
        ]
    );
}

#[tokio::test]
async fn requests_about_a_model_reach_the_server_and_unknown_names_do_not() {
    let url = server().await;
    let name = || "demucs4".to_owned();

    assert!(download_model(url.clone(), name()).await.is_ok());
    assert!(cancel_model_download(url.clone(), name()).await.is_ok());
    assert!(delete_model(url.clone(), name()).await.is_ok());

    let unknown = || "nothing".to_owned();
    assert!(download_model(url.clone(), unknown()).await.is_err());
    assert!(cancel_model_download(url.clone(), unknown()).await.is_err());
    assert!(delete_model(url, unknown()).await.is_err());
}

#[tokio::test]
async fn a_server_that_cannot_be_reached_is_an_error() {
    // Nothing listens on the discard port of this machine.
    let url = "http://127.0.0.1:9".to_owned();
    assert!(analysis_models(url).await.is_err());
}
