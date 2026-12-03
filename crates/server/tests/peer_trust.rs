//! Trust in the connection to another server (ADR-020) against real servers: one with its own
//! certificate authority, one with certificate files, one over plain HTTP.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair};
use std::path::Path;
use std::sync::Arc;
use tempfile::TempDir;
use veltrunox_server::config::{Config, TlsMode};
use veltrunox_server::{listen, open_store, prepare_tls};
use veltrunox_server_adapters::{
    AdminSignIn, AppState, Argon2Hasher, Consent, PeerError, PeerLink, PeerState, RandomTokens,
    SystemClock, SystemWallClock, Transport, TrustError, certificate_fingerprint, check_peer, pair,
    probe, router, trust_again,
};
use veltrunox_server_app::{AccountService, ApiTokenService, Peer, PeerConfig};

/// A running server; it stops when this is dropped.
struct Running {
    port: u16,
    data: TempDir,
    _runtime: tokio::runtime::Runtime,
}

impl Running {
    fn url(&self, scheme: &str, host: &str) -> String {
        format!("{scheme}://{host}:{}", self.port)
    }

    fn authority_pem(&self) -> String {
        std::fs::read_to_string(self.data.path().join("tls").join("ca.pem")).unwrap()
    }
}

fn start(data: TempDir, tls: TlsMode, files: Option<(&Path, &Path)>) -> Running {
    start_with(data, tls, files, false)
}

/// With `accounts`, the server asks for sign-in and checks rights.
fn start_with(
    data: TempDir,
    tls: TlsMode,
    files: Option<(&Path, &Path)>,
    accounts: bool,
) -> Running {
    let config = Config {
        data_dir: data.path().to_owned(),
        tls,
        tls_cert_file: files.map(|(cert, _)| cert.to_owned()),
        tls_key_file: files.map(|(_, key)| key.to_owned()),
        ..Config::default()
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let store = open_store(&config).unwrap();
    let app = runtime.block_on(async {
        let app = AppState::new(store.clone(), Arc::new(SystemClock::new()));
        if !accounts {
            return app;
        }
        let wall_clock = Arc::new(SystemWallClock);
        let account_service = AccountService::new(
            store.clone(),
            store.clone(),
            Arc::new(Argon2Hasher::new()),
            Arc::new(RandomTokens),
            wall_clock.clone(),
        )
        .unwrap();
        let tokens = ApiTokenService::new(store, Arc::new(RandomTokens), wall_clock);
        app.with_accounts(Arc::new(account_service))
            .with_api_tokens(Arc::new(tokens))
    });
    let tls = prepare_tls(&config).unwrap();
    let entered = runtime.enter();
    let (address, serving) = listen("127.0.0.1:0", router(app), tls).unwrap();
    runtime.spawn(serving);
    drop(entered);
    Running {
        port: address.port(),
        data,
        _runtime: runtime,
    }
}

fn with_own_authority() -> Running {
    start(TempDir::new().unwrap(), TlsMode::LocalCa, None)
}

/// A server with certificate files for `name`, issued by an authority of the test; returns the
/// authority as PEM as well.
fn with_files(name: &str) -> (Running, String) {
    let data = TempDir::new().unwrap();
    let ca_key = KeyPair::generate().unwrap();
    let mut ca_params = CertificateParams::new(Vec::new()).unwrap();
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca_params
        .distinguished_name
        .push(DnType::CommonName, "Test authority");
    let ca = ca_params.self_signed(&ca_key).unwrap();
    let issuer = Issuer::new(ca_params, ca_key);
    let key = KeyPair::generate().unwrap();
    let leaf = CertificateParams::new(vec![name.to_owned()])
        .unwrap()
        .signed_by(&key, &issuer)
        .unwrap();
    let cert_file = data.path().join("server.pem");
    let key_file = data.path().join("server.key");
    std::fs::write(&cert_file, leaf.pem() + &ca.pem()).unwrap();
    std::fs::write(&key_file, key.serialize_pem()).unwrap();
    let running = start(data, TlsMode::Files, Some((&cert_file, &key_file)));
    (running, ca.pem())
}

fn link(url: &str, authority: Option<String>) -> PeerLink {
    PeerLink::new(&PeerConfig {
        name: "peer".to_owned(),
        url: url.to_owned(),
        token: "unused".to_owned(),
        ca_pem: authority,
        allow_plain: false,
    })
    .unwrap()
}

#[test]
fn a_server_with_its_own_authority_offers_it_for_comparison() {
    let server = with_own_authority();
    let found = probe(&format!("localhost:{}", server.port)).unwrap();
    assert_eq!(found.url, server.url("https", "localhost"));
    assert!(!found.identity.instance_id.is_empty());
    let Transport::Untrusted(authority) = found.transport else {
        panic!("expected an untrusted authority, got {:?}", found.transport);
    };
    let pem = server.authority_pem();
    assert_eq!(
        authority.fingerprint,
        certificate_fingerprint(&pem).unwrap()
    );
    assert!(
        authority.name.starts_with("Veltrunox local CA"),
        "{}",
        authority.name
    );
    assert_eq!(authority.certificate_pem.trim(), pem.trim());
}

#[test]
fn the_accepted_authority_is_the_only_one_trusted_for_a_peer() {
    let first = with_own_authority();
    let second = with_own_authority();
    let accepted = first.authority_pem();

    let identity = link(&first.url("https", "localhost"), Some(accepted.clone()))
        .identity()
        .unwrap();
    assert!(!identity.instance_id.is_empty());

    let changed = link(&second.url("https", "localhost"), Some(accepted)).identity();
    assert!(
        matches!(changed, Err(PeerError::CertificateChanged)),
        "{changed:?}"
    );
    let unknown = link(&first.url("https", "localhost"), None).identity();
    assert!(
        matches!(unknown, Err(PeerError::CertificateUntrusted(_))),
        "{unknown:?}"
    );
}

#[test]
fn certificate_files_from_the_accepted_authority_are_reached() {
    let (server, authority) = with_files("localhost");
    let url = server.url("https", "localhost");
    link(&url, Some(authority)).identity().unwrap();
    // Without an authority of its own there is nothing to offer for comparison.
    let found = probe(&url);
    assert!(
        matches!(found, Err(PeerError::CertificateUntrusted(_))),
        "{found:?}"
    );
}

#[test]
fn a_name_the_certificate_does_not_carry_is_told_apart() {
    let (server, authority) = with_files("other.test");
    let answer = link(&server.url("https", "localhost"), Some(authority)).identity();
    assert!(
        matches!(answer, Err(PeerError::CertificateWrongName)),
        "{answer:?}"
    );
}

#[test]
fn a_server_over_plain_http_is_reported_as_such() {
    let server = start(TempDir::new().unwrap(), TlsMode::Off, None);
    let found = probe(&server.url("http", "127.0.0.1")).unwrap();
    assert_eq!(found.transport, Transport::Plain);
}

#[test]
fn nobody_listening_is_unreachable() {
    let server = start(TempDir::new().unwrap(), TlsMode::Off, None);
    let url = server.url("https", "127.0.0.1");
    drop(server);
    let found = probe(&url);
    assert!(matches!(found, Err(PeerError::Unreachable(_))), "{found:?}");
}

const ADMIN_PASSWORD: &str = "pairing over https";

/// A server with its own authority, sign-in and a first admin "root".
fn with_own_authority_and_admin() -> Running {
    let server = start_with(TempDir::new().unwrap(), TlsMode::LocalCa, None, true);
    let client = reqwest::blocking::Client::builder()
        .add_root_certificate(
            reqwest::Certificate::from_pem(server.authority_pem().as_bytes()).unwrap(),
        )
        .build()
        .unwrap();
    let response = client
        .post(format!("{}/api/v1/setup", server.url("https", "localhost")))
        .json(&serde_json::json!({"user_name": "root", "password": ADMIN_PASSWORD}))
        .send()
        .unwrap();
    assert_eq!(response.status(), reqwest::StatusCode::CREATED);
    server
}

const ROOT: AdminSignIn<'static> = AdminSignIn {
    user_name: "root",
    password: ADMIN_PASSWORD,
};

#[test]
fn pairing_keeps_the_accepted_authority_and_a_token_that_works() {
    let server = with_own_authority_and_admin();
    let found = probe(&server.url("https", "localhost")).unwrap();
    let Transport::Untrusted(offered) = &found.transport else {
        panic!("expected an untrusted authority");
    };
    let consent = Consent {
        fingerprint: Some(&offered.fingerprint.to_lowercase()),
        plain: false,
    };
    let config = pair(&found, consent, &ROOT, "test").unwrap();
    assert_eq!(
        config.ca_pem.as_deref().map(str::trim),
        Some(server.authority_pem().trim())
    );
    assert_eq!(config.url, server.url("https", "localhost"));
    let manifest = PeerLink::new(&config).unwrap().manifest().unwrap();
    assert_eq!(manifest.instance_id, found.identity.instance_id);
}

#[test]
fn a_changed_authority_is_told_and_accepted_again_after_comparing() {
    let first = with_own_authority();
    let accepted = first.authority_pem();
    let url = first.url("https", "localhost");
    let instance_id = link(&url, Some(accepted.clone()))
        .identity()
        .unwrap()
        .instance_id;
    // The same server with the same data, but a new authority.
    let Running { data, .. } = first;
    std::fs::remove_dir_all(data.path().join("tls")).unwrap();
    let again = start(data, TlsMode::LocalCa, None);
    let peer = Peer {
        id: 1,
        instance_id: Some(instance_id.clone()),
        config: PeerConfig {
            name: "peer".to_owned(),
            url: again.url("https", "localhost"),
            token: "unused".to_owned(),
            ca_pem: Some(accepted),
            allow_plain: false,
        },
        last_sync_ms: None,
    };
    assert_eq!(check_peer(&peer), PeerState::CertificateChanged);

    let other = with_own_authority();
    let wrong = certificate_fingerprint(&other.authority_pem()).unwrap();
    let refused = trust_again(&peer, &wrong);
    assert!(
        matches!(
            refused,
            Err(TrustError::Peer(PeerError::CertificateChanged))
        ),
        "{refused:?}"
    );
    let offered = certificate_fingerprint(&again.authority_pem()).unwrap();
    let (kept_instance, config) = trust_again(&peer, &offered).unwrap();
    assert_eq!(kept_instance, instance_id);
    assert_eq!(config.token, "unused");
    assert_eq!(
        config.ca_pem.as_deref().map(str::trim),
        Some(again.authority_pem().trim())
    );
    // Reached again (this server has no accounts and takes any token).
    let trusted = Peer { config, ..peer };
    assert_eq!(check_peer(&trusted), PeerState::Ready);
}

#[test]
fn pairing_with_another_fingerprint_than_the_one_offered_is_refused() {
    let server = with_own_authority_and_admin();
    let other = with_own_authority();
    let found = probe(&server.url("https", "localhost")).unwrap();
    let wrong = certificate_fingerprint(&other.authority_pem()).unwrap();
    let consent = Consent {
        fingerprint: Some(&wrong),
        plain: false,
    };
    let refused = pair(&found, consent, &ROOT, "test");
    assert!(
        matches!(refused, Err(PeerError::CertificateChanged)),
        "{refused:?}"
    );
}
