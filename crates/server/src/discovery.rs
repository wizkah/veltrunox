//! Discovery on the local network (ADR-020) for this machine.

use crate::tls;
use std::sync::Arc;
use veltrunox_server_adapters::MdnsDiscovery;

/// Announces under the name of this machine, the one its certificate carries as `<name>.local`.
pub fn network_discovery() -> Arc<MdnsDiscovery> {
    Arc::new(MdnsDiscovery::new(&tls::hostname()))
}
