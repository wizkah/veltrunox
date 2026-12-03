//! Being found on the local network and finding others (ADR-020): the server announces itself
//! while its network endpoint is on and it is visible, and looks for others only when asked.

use crate::ports::{
    Announcement, DiscoveryError, FoundServer, PeerDiscovery, PeerRepository, StorageError,
    SyncStateRepository,
};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum PresenceError {
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Discovery(#[from] DiscoveryError),
}

/// The network endpoint while it is on.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Endpoint {
    port: u16,
    tls: bool,
    /// Of its own certificate authority, if it has one.
    fingerprint: Option<String>,
}

#[derive(Debug, Default)]
struct State {
    endpoint: Option<Endpoint>,
    /// The last announcement succeeded and has not been withdrawn.
    announcing: bool,
}

/// Discovery that announces nothing and finds nothing, for a server without a network.
pub struct NoDiscovery;

impl PeerDiscovery for NoDiscovery {
    fn announce(&self, _: &Announcement) -> Result<(), DiscoveryError> {
        Ok(())
    }

    fn withdraw(&self) {}

    fn search(&self, _: Duration) -> Result<Vec<FoundServer>, DiscoveryError> {
        Ok(Vec::new())
    }
}

pub struct NetworkPresence {
    discovery: Arc<dyn PeerDiscovery>,
    peers: Arc<dyn PeerRepository>,
    identity: Arc<dyn SyncStateRepository>,
    name: String,
    sync_version: u32,
    state: Mutex<State>,
}

impl NetworkPresence {
    /// `name` and `sync_version` are announced with the instance id of the server.
    pub fn new(
        discovery: Arc<dyn PeerDiscovery>,
        peers: Arc<dyn PeerRepository>,
        identity: Arc<dyn SyncStateRepository>,
        name: String,
        sync_version: u32,
    ) -> Self {
        Self {
            discovery,
            peers,
            identity,
            name,
            sync_version,
            state: Mutex::default(),
        }
    }

    /// The network endpoint is on; announces it unless the server is not visible. `fingerprint`
    /// is that of its own certificate authority, if it has one.
    pub fn endpoint_opened(
        &self,
        port: u16,
        tls: bool,
        fingerprint: Option<String>,
    ) -> Result<(), PresenceError> {
        let mut state = self.lock();
        state.endpoint = Some(Endpoint {
            port,
            tls,
            fingerprint,
        });
        self.refresh(&mut state)
    }

    /// The network endpoint is off; nothing is announced any more.
    pub fn endpoint_closed(&self) {
        let mut state = self.lock();
        state.endpoint = None;
        state.announcing = false;
        self.discovery.withdraw();
    }

    pub fn visible(&self) -> Result<bool, StorageError> {
        self.peers.network_visible()
    }

    /// Keeps the choice and announces or withdraws at once.
    pub fn set_visible(&self, visible: bool) -> Result<(), PresenceError> {
        let mut state = self.lock();
        self.peers.set_network_visible(visible)?;
        self.refresh(&mut state)
    }

    /// The fingerprint of the certificate authority of the network endpoint while it is on.
    pub fn fingerprint(&self) -> Option<String> {
        self.lock()
            .endpoint
            .as_ref()
            .and_then(|endpoint| endpoint.fingerprint.clone())
    }

    /// Whether the server announces itself now.
    pub fn announced(&self) -> bool {
        self.lock().announcing
    }

    /// The servers found within the time, without this one and without those already paired.
    /// Every search starts afresh, so a server that has gone is not listed any more.
    pub fn search(&self, within: Duration) -> Result<Vec<FoundServer>, PresenceError> {
        let own = self.identity.instance_id()?;
        let paired: Vec<String> = self
            .peers
            .peers()?
            .into_iter()
            .filter_map(|peer| peer.instance_id)
            .collect();
        let mut found: Vec<FoundServer> = self
            .discovery
            .search(within)?
            .into_iter()
            .filter(|server| server.instance_id != own && !paired.contains(&server.instance_id))
            .collect();
        found.sort_by(|a, b| {
            (a.name.as_str(), a.instance_id.as_str(), a.url.as_str()).cmp(&(
                b.name.as_str(),
                b.instance_id.as_str(),
                b.url.as_str(),
            ))
        });
        found.dedup_by(|a, b| a.instance_id == b.instance_id);
        Ok(found)
    }

    fn refresh(&self, state: &mut State) -> Result<(), PresenceError> {
        state.announcing = false;
        let endpoint = match &state.endpoint {
            Some(endpoint) if self.visible()? => endpoint.clone(),
            _ => {
                self.discovery.withdraw();
                return Ok(());
            }
        };
        let announcement = Announcement {
            instance_id: self.identity.instance_id()?,
            name: self.name.clone(),
            sync_version: self.sync_version,
            port: endpoint.port,
            tls: endpoint.tls,
        };
        self.discovery.announce(&announcement)?;
        state.announcing = true;
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
