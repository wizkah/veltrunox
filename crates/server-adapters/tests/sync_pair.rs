//! Pairing with another server by an admin sign-in there (ADR-020), between two real servers.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use reqwest::{Client, Method, StatusCode};
use serde_json::{Value, json};
use std::sync::Arc;
use support::{secured_server_over, store_with_recording};
use tempfile::TempDir;
use veltrunox_server_adapters::SqliteStore;

const ADMIN_PASSWORD: &str = "pairing secret 4711";
const USER_PASSWORD: &str = "correct horse battery";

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

/// A server with its first admin "root"; returns its URL and the admin's session.
async fn server_over(store: Arc<SqliteStore>) -> (String, String) {
    let url = secured_server_over(store).await;
    let (status, session) = call(
        &url,
        Method::POST,
        "/api/v1/setup",
        None,
        Some(json!({"user_name": "root", "password": ADMIN_PASSWORD})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    (url, session["token"].as_str().unwrap().to_owned())
}

struct Pair {
    /// The server that pairs; its database lies in `data`.
    local: String,
    local_admin: String,
    data: TempDir,
    peer: String,
    peer_admin: String,
}

async fn two_servers() -> Pair {
    let data = TempDir::new().unwrap();
    let store = Arc::new(SqliteStore::open(&data.path().join("local.db")).unwrap());
    let (local, local_admin) = server_over(store).await;
    let (peer, peer_admin) = server_over(store_with_recording()).await;
    Pair {
        local,
        local_admin,
        data,
        peer,
        peer_admin,
    }
}

impl Pair {
    async fn pair(
        &self,
        user_name: &str,
        password: &str,
        allow_plain: bool,
    ) -> (StatusCode, Value) {
        call(
            &self.local,
            Method::POST,
            "/api/v1/sync/pair",
            Some(&self.local_admin),
            Some(json!({
                "url": self.peer,
                "allow_plain": allow_plain,
                "user_name": user_name,
                "password": password,
            })),
        )
        .await
    }

    async fn kept_peer(&self) -> Value {
        let (status, answer) = call(
            &self.local,
            Method::GET,
            "/api/v1/sync/peer",
            Some(&self.local_admin),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        answer["peer"].clone()
    }

    async fn peer_tokens(&self) -> Vec<Value> {
        let (status, answer) = call(
            &self.peer,
            Method::GET,
            "/api/v1/tokens",
            Some(&self.peer_admin),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        answer["tokens"].as_array().unwrap().clone()
    }

    async fn preview(&self) -> (StatusCode, Value) {
        call(
            &self.local,
            Method::POST,
            "/api/v1/sync/preview",
            Some(&self.local_admin),
            None,
        )
        .await
    }
}

#[tokio::test]
async fn pairing_makes_a_sync_token_on_the_peer_and_keeps_only_that() {
    let pair = two_servers().await;
    let (status, peer) = pair.pair("root", ADMIN_PASSWORD, true).await;
    assert_eq!(status, StatusCode::OK, "{peer}");
    assert_eq!(peer["url"], pair.peer.as_str());
    assert_eq!(pair.kept_peer().await["url"], pair.peer.as_str());

    let tokens = pair.peer_tokens().await;
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0]["scope"], "sync");
    assert!(
        tokens[0]["name"]
            .as_str()
            .unwrap()
            .starts_with("Sync from "),
        "{}",
        tokens[0]["name"]
    );

    let (status, preview) = pair.preview().await;
    assert_eq!(status, StatusCode::OK, "{preview}");

    // The password is nowhere in the database of the server that paired.
    for entry in std::fs::read_dir(pair.data.path()).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        assert!(
            !bytes
                .windows(ADMIN_PASSWORD.len())
                .any(|window| window == ADMIN_PASSWORD.as_bytes()),
            "the password was stored"
        );
    }
}

#[tokio::test]
async fn plain_http_needs_the_confirmation() {
    let pair = two_servers().await;
    let (status, answer) = pair.pair("root", ADMIN_PASSWORD, false).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(answer["code"], "peer_plain_not_confirmed");
    assert!(pair.kept_peer().await.is_null());
    assert!(pair.peer_tokens().await.is_empty());
}

#[tokio::test]
async fn a_wrong_password_and_an_account_that_is_no_admin_are_told_apart() {
    let pair = two_servers().await;
    let (status, _) = call(
        &pair.peer,
        Method::POST,
        "/api/v1/users",
        Some(&pair.peer_admin),
        Some(json!({"user_name": "ann", "password": USER_PASSWORD, "role": "user"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, answer) = pair.pair("root", "not the password", true).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(answer["code"], "peer_password_refused");

    let (status, answer) = pair.pair("ann", USER_PASSWORD, true).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(answer["code"], "peer_not_admin");

    assert!(pair.kept_peer().await.is_null());
    assert!(pair.peer_tokens().await.is_empty());
}

#[tokio::test]
async fn a_revoked_token_asks_for_a_new_pairing() {
    let pair = two_servers().await;
    let (status, _) = pair.pair("root", ADMIN_PASSWORD, true).await;
    assert_eq!(status, StatusCode::OK);
    let id = pair.peer_tokens().await[0]["id"].as_u64().unwrap();
    let (status, _) = call(
        &pair.peer,
        Method::DELETE,
        &format!("/api/v1/tokens/{id}"),
        Some(&pair.peer_admin),
        None,
    )
    .await;
    assert!(status.is_success(), "{status}");

    let (status, answer) = pair.preview().await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(answer["code"], "peer_sign_in_refused");

    // Pairing again restores the peer.
    let (status, _) = pair.pair("root", ADMIN_PASSWORD, true).await;
    assert_eq!(status, StatusCode::OK);
    let (status, preview) = pair.preview().await;
    assert_eq!(status, StatusCode::OK, "{preview}");
}

#[tokio::test]
async fn pairing_needs_the_right_to_sync() {
    let pair = two_servers().await;
    let (status, _) = call(
        &pair.local,
        Method::POST,
        "/api/v1/sync/pair",
        None,
        Some(json!({"url": pair.peer, "allow_plain": true, "user_name": "root", "password": ADMIN_PASSWORD})),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(pair.peer_tokens().await.is_empty());
}
