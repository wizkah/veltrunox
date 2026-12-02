//! Shared helpers: a real server on a free port and clients that collect events.

// Helper module of integration tests: not every test file uses every helper.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, mpsc};
use std::time::Duration;
use veltrunox_client_adapters::{EventConnection, connect_events};
use veltrunox_client_app::{ChannelEvent, LinkEvent, ServerEvent};
use veltrunox_core::{PlaybackState, RecordingTitle};
use veltrunox_server_adapters::{
    AppState, Argon2Hasher, RandomTokens, SqliteStore, SystemClock, SystemWallClock, router,
    watch_end,
};
use veltrunox_server_app::{AccountService, ApiTokenService, RecordingRepository, WallClock};

pub const WAIT: Duration = Duration::from_secs(5);

/// Starts the server on a free local port over `store`; returns its base URL.
pub async fn start_server(store: Arc<SqliteStore>) -> String {
    let app = AppState::new(store, Arc::new(SystemClock::new()));
    watch_end(&app);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router(app)).await.unwrap() });
    format!("http://{address}")
}

/// A wall clock that stands still, so that a wait the server imposes cannot run out
/// between two requests of a test.
struct StoppedClock(u64);

impl WallClock for StoppedClock {
    fn unix_seconds(&self) -> u64 {
        self.0
    }
}

/// Like `start_server`, but with sign-in and rights checks switched on, at a time that
/// does not pass.
pub async fn secured_server() -> String {
    secured_server_over(store_with_recording()).await
}

/// Like `secured_server`, over a store of the test's own.
pub async fn secured_server_over(store: Arc<SqliteStore>) -> String {
    serve(secured_app(store)).await.0
}

/// The state of a server with sign-in and rights checks, at a time that does not pass.
pub fn secured_app(store: Arc<SqliteStore>) -> AppState {
    let wall_clock = Arc::new(StoppedClock(SystemWallClock.unix_seconds()));
    let accounts = Arc::new(
        AccountService::new(
            store.clone(),
            store.clone(),
            Arc::new(Argon2Hasher::new()),
            Arc::new(RandomTokens),
            wall_clock.clone(),
        )
        .unwrap(),
    );
    let api_tokens = Arc::new(ApiTokenService::new(
        store.clone(),
        Arc::new(RandomTokens),
        wall_clock,
    ));
    AppState::new(store, Arc::new(SystemClock::new()))
        .with_accounts(accounts)
        .with_api_tokens(api_tokens)
}

/// Serves the state on a free local port; returns its base URL and the port.
pub async fn serve(app: AppState) -> (String, u16) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router(app)).await.unwrap() });
    (format!("http://{address}"), address.port())
}

pub fn store_with_recording() -> Arc<SqliteStore> {
    let store = Arc::new(SqliteStore::in_memory().unwrap());
    store
        .add(RecordingTitle::new("Soundcheck").unwrap())
        .unwrap();
    store
}

/// A client on the real-time channel whose events can be waited for.
pub struct TestClient {
    pub connection: EventConnection,
    events: mpsc::Receiver<ChannelEvent>,
}

impl TestClient {
    /// Connects and waits for the greeting.
    pub fn connect(base_url: &str) -> Self {
        let (sender, events) = mpsc::channel();
        let connection = connect_events(base_url, move |event| {
            let _ = sender.send(event);
        })
        .unwrap();
        let mut client = Self { connection, events };
        client.next_matching(|event| {
            matches!(event, ChannelEvent::Link(LinkEvent::Greeted)).then_some(())
        });
        client
    }

    /// Waits for the first event `pick` accepts; earlier ones are skipped.
    pub fn next_matching<T>(&mut self, pick: impl Fn(&ChannelEvent) -> Option<T>) -> T {
        loop {
            let event = self.events.recv_timeout(WAIT).expect("event in time");
            if let Some(found) = pick(&event) {
                return found;
            }
        }
    }

    /// Waits for a state that satisfies `wanted`.
    pub fn state_where(&mut self, wanted: impl Fn(&PlaybackState) -> bool) -> PlaybackState {
        self.next_matching(|event| match event {
            ChannelEvent::Server(ServerEvent::State(state)) if wanted(state) => Some(*state),
            _ => None,
        })
    }
}
