//! Being found on the local network and finding others (ADR-020), with a stand-in for the
//! network that every server of a test shares.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use reqwest::{Client, Method, StatusCode};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use support::{secured_app, serve, store_with_recording};
use veltrunox_server_adapters::{AppState, SqliteStore};
use veltrunox_server_app::{
    Announcement, DiscoveryError, FoundServer, PeerDiscovery, PeerRepository,
};

const ADMIN_PASSWORD: &str = "discovery secret 4711";

/// The announcements on the stand-in network, by instance id.
type Network = Arc<Mutex<BTreeMap<String, Announcement>>>;

struct FakeDiscovery {
    network: Network,
    own: Mutex<Option<String>>,
    /// Multicast does not get through.
    blocked: bool,
}

impl PeerDiscovery for FakeDiscovery {
    fn announce(&self, announcement: &Announcement) -> Result<(), DiscoveryError> {
        if self.blocked {
            return Err(DiscoveryError("blocked".to_owned()));
        }
        self.withdraw();
        let id = announcement.instance_id.clone();
        self.network
            .lock()
            .unwrap()
            .insert(id.clone(), announcement.clone());
        *self.own.lock().unwrap() = Some(id);
        Ok(())
    }

    fn withdraw(&self) {
        if let Some(id) = self.own.lock().unwrap().take() {
            self.network.lock().unwrap().remove(&id);
        }
    }

    fn search(&self, _: Duration) -> Result<Vec<FoundServer>, DiscoveryError> {
        if self.blocked {
            return Err(DiscoveryError("blocked".to_owned()));
        }
        Ok(self
            .network
            .lock()
            .unwrap()
            .values()
            .map(|announced| FoundServer {
                instance_id: announced.instance_id.clone(),
                name: announced.name.clone(),
                sync_version: announced.sync_version,
                url: format!("http://127.0.0.1:{}", announced.port),
            })
            .collect())
    }
}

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

/// A server on the network with its network endpoint on and a first admin "root".
struct Server {
    url: String,
    admin: String,
    app: AppState,
    store: Arc<SqliteStore>,
}

async fn on(network: &Network, blocked: bool) -> Server {
    let store = store_with_recording();
    let app = secured_app(store.clone()).with_discovery(Arc::new(FakeDiscovery {
        network: network.clone(),
        own: Mutex::default(),
        blocked,
    }));
    let (url, port) = serve(app.clone()).await;
    // The stand-in network cannot fail to announce unless it is blocked.
    let opened = app.presence.endpoint_opened(port, false, None);
    assert_eq!(opened.is_ok(), !blocked);
    let (status, session) = call(
        &url,
        Method::POST,
        "/api/v1/setup",
        None,
        Some(json!({"user_name": "root", "password": ADMIN_PASSWORD})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    Server {
        url,
        admin: session["token"].as_str().unwrap().to_owned(),
        app,
        store,
    }
}

impl Server {
    async fn search(&self) -> Vec<Value> {
        let (status, answer) = call(
            &self.url,
            Method::POST,
            "/api/v1/sync/search",
            Some(&self.admin),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        answer["servers"].as_array().unwrap().clone()
    }

    async fn set_visible(&self, token: &str, visible: bool) -> (StatusCode, Value) {
        call(
            &self.url,
            Method::PUT,
            "/api/v1/sync/visibility",
            Some(token),
            Some(json!({"visible": visible})),
        )
        .await
    }

    async fn identity(&self) -> Value {
        call(&self.url, Method::GET, "/api/v1/sync/identity", None, None)
            .await
            .1
    }
}

fn ids(found: &[Value]) -> Vec<&str> {
    found
        .iter()
        .map(|server| server["instance_id"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn a_search_finds_the_others_but_not_itself_nor_a_paired_one() {
    let network = Network::default();
    let local = on(&network, false).await;
    let first = on(&network, false).await;
    let second = on(&network, false).await;
    let first_id = first.identity().await["instance_id"].clone();
    let second_id = second.identity().await["instance_id"].clone();

    let found = local.search().await;
    let mut expected = vec![first_id.as_str().unwrap(), second_id.as_str().unwrap()];
    expected.sort_unstable();
    let mut listed = ids(&found);
    listed.sort_unstable();
    assert_eq!(listed, expected);
    let entry = found
        .iter()
        .find(|server| server["instance_id"] == first_id)
        .unwrap();
    assert_eq!(entry["url"], first.url.as_str());
    assert_eq!(entry["format_version"], 1);
    assert!(!entry["name"].as_str().unwrap().is_empty());

    // What is found leads to the probe and the pairing; a paired server is not offered again.
    let (status, answer) = call(
        &local.url,
        Method::POST,
        "/api/v1/sync/pair",
        Some(&local.admin),
        Some(json!({
            "url": entry["url"],
            "allow_plain": true,
            "user_name": "root",
            "password": ADMIN_PASSWORD,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(
        ids(&local.search().await),
        vec![second_id.as_str().unwrap()]
    );
}

#[tokio::test]
async fn an_invisible_server_or_one_without_network_endpoint_is_not_found() {
    let network = Network::default();
    let local = on(&network, false).await;
    let other = on(&network, false).await;
    assert_eq!(local.search().await.len(), 1);

    let (status, answer) = call(
        &other.url,
        Method::GET,
        "/api/v1/sync/visibility",
        Some(&other.admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        answer,
        json!({"visible": true, "announced": true, "fingerprint": null})
    );

    let (status, answer) = other.set_visible(&other.admin, false).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        answer,
        json!({"visible": false, "announced": false, "fingerprint": null})
    );
    assert!(local.search().await.is_empty());
    assert!(!other.store.network_visible().unwrap());

    other.set_visible(&other.admin, true).await;
    assert_eq!(local.search().await.len(), 1);

    other.app.presence.endpoint_closed();
    assert!(local.search().await.is_empty());
    assert!(!other.app.presence.announced());
}

#[tokio::test]
async fn only_an_admin_switches_the_visibility() {
    let network = Network::default();
    let local = on(&network, false).await;
    let other = on(&network, false).await;
    let (status, _) = call(
        &local.url,
        Method::POST,
        "/api/v1/sync/pair",
        Some(&local.admin),
        Some(json!({
            "url": other.url,
            "allow_plain": true,
            "user_name": "root",
            "password": ADMIN_PASSWORD,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    // The sync token the pairing made on the other server.
    let token = local.store.peers().unwrap()[0].config.token.clone();

    let (status, _) = other.set_visible(&token, false).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = call(&other.url, Method::POST, "/api/v1/sync/search", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(other.app.presence.announced());
}

#[tokio::test]
async fn a_network_without_multicast_is_told_and_the_choice_is_kept() {
    let network = Network::default();
    let local = on(&network, true).await;
    let (status, answer) = call(
        &local.url,
        Method::POST,
        "/api/v1/sync/search",
        Some(&local.admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(answer["code"], "discovery_unavailable");

    let (status, answer) = local.set_visible(&local.admin, true).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        answer,
        json!({"visible": true, "announced": false, "fingerprint": null})
    );
}
