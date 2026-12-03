//! Discovery on the local network by DNS-SD over mDNS (ADR-020): this server as
//! `_veltrunox._tcp.local.` with the text records `id`, `name`, `v` and `tls`, and a search for
//! the others. The daemon starts at the first use, so a server that never announces or searches
//! opens no socket for it.

use mdns_sd::{ResolvedService, ServiceDaemon, ServiceEvent, ServiceInfo};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use veltrunox_server_app::{Announcement, DiscoveryError, FoundServer, PeerDiscovery};

pub const SERVICE_TYPE: &str = "_veltrunox._tcp.local.";

/// A text record holds at most 255 bytes with its key; the name is cut well below that.
const NAME_LIMIT: usize = 200;

#[derive(Default)]
struct Running {
    daemon: Option<ServiceDaemon>,
    /// The full name of what is announced now.
    announced: Option<String>,
}

pub struct MdnsDiscovery {
    /// The name of this machine without `.local`; the certificate of the server carries
    /// `<host>.local`, so an address made of it matches.
    host: String,
    running: Mutex<Running>,
}

impl MdnsDiscovery {
    pub fn new(host: &str) -> Self {
        Self {
            host: host.trim().trim_end_matches('.').to_owned(),
            running: Mutex::new(Running::default()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Running> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn failed(error: impl std::fmt::Display) -> DiscoveryError {
    DiscoveryError(error.to_string())
}

impl Running {
    fn daemon(&mut self) -> Result<ServiceDaemon, DiscoveryError> {
        if let Some(daemon) = &self.daemon {
            return Ok(daemon.clone());
        }
        let daemon = ServiceDaemon::new().map_err(failed)?;
        self.daemon = Some(daemon.clone());
        Ok(daemon)
    }

    fn withdraw(&mut self) {
        if let (Some(daemon), Some(fullname)) = (&self.daemon, self.announced.take()) {
            // The goodbye is sent by the daemon; nothing waits for it.
            let _ = daemon.unregister(&fullname);
        }
    }
}

impl PeerDiscovery for MdnsDiscovery {
    fn announce(&self, announcement: &Announcement) -> Result<(), DiscoveryError> {
        let mut running = self.lock();
        running.withdraw();
        let daemon = running.daemon()?;
        let properties = [
            ("id", announcement.instance_id.clone()),
            ("name", cut(&announcement.name, NAME_LIMIT).to_owned()),
            ("v", announcement.sync_version.to_string()),
            ("tls", if announcement.tls { "1" } else { "0" }.to_owned()),
        ];
        let service = ServiceInfo::new(
            SERVICE_TYPE,
            &announcement.instance_id,
            &format!("{}.local.", self.host),
            "",
            announcement.port,
            &properties[..],
        )
        .map_err(failed)?
        .enable_addr_auto();
        let fullname = service.get_fullname().to_owned();
        daemon.register(service).map_err(failed)?;
        running.announced = Some(fullname);
        Ok(())
    }

    fn withdraw(&self) {
        self.lock().withdraw();
    }

    fn search(&self, within: Duration) -> Result<Vec<FoundServer>, DiscoveryError> {
        let daemon = self.lock().daemon()?;
        let events = daemon.browse(SERVICE_TYPE).map_err(failed)?;
        let deadline = Instant::now() + within;
        let mut found = Vec::new();
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            match events.recv_timeout(left) {
                Ok(ServiceEvent::ServiceResolved(service)) => {
                    found.extend(found_server(&service));
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        let _ = daemon.stop_browse(SERVICE_TYPE);
        Ok(found)
    }
}

impl Drop for MdnsDiscovery {
    fn drop(&mut self) {
        let mut running = self.lock();
        running.withdraw();
        if let Some(daemon) = running.daemon.take() {
            let _ = daemon.shutdown();
        }
    }
}

/// What an answer says; `None` without an identity or a way to reach it.
fn found_server(service: &ResolvedService) -> Option<FoundServer> {
    let instance_id = service.get_property_val_str("id")?.trim().to_owned();
    if instance_id.is_empty() {
        return None;
    }
    let host = service.get_hostname().trim_end_matches('.');
    let host = if host.is_empty() {
        let mut addresses: Vec<_> = service.get_addresses_v4().into_iter().collect();
        addresses.sort();
        addresses.first()?.to_string()
    } else {
        host.to_owned()
    };
    let scheme = if service.get_property_val_str("tls") == Some("1") {
        "https"
    } else {
        "http"
    };
    Some(FoundServer {
        name: service
            .get_property_val_str("name")
            .filter(|name| !name.trim().is_empty())
            .unwrap_or(&host)
            .to_owned(),
        instance_id,
        sync_version: service
            .get_property_val_str("v")
            .and_then(|version| version.parse().ok())
            .unwrap_or(0),
        url: format!("{scheme}://{host}:{}", service.get_port()),
    })
}

/// The longest start of `text` within `limit` bytes that ends at a character boundary.
fn cut(text: &str, limit: usize) -> &str {
    let mut end = text.len().min(limit);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_is_cut_at_a_character_boundary() {
        assert_eq!(cut("Müller", 2), "M");
        assert_eq!(cut("Müller", 3), "Mü");
        assert_eq!(cut("Pi", 200), "Pi");
    }

    /// Announces and finds over the real network of this machine; needs multicast, which a CI
    /// runner or a firewall may block. Run with `--ignored`.
    #[test]
    #[ignore = "needs multicast on the local network"]
    fn an_announced_server_is_found_and_gone_after_it_withdraws() {
        let announcer = MdnsDiscovery::new(&gethostname());
        let announcement = Announcement {
            instance_id: format!("test-{}", std::process::id()),
            name: "Test server".to_owned(),
            sync_version: 1,
            port: 18443,
            tls: true,
        };
        announcer.announce(&announcement).unwrap();
        let searcher = MdnsDiscovery::new("searcher");
        let found = searcher.search(Duration::from_secs(3)).unwrap();
        let ours = found
            .iter()
            .find(|server| server.instance_id == announcement.instance_id)
            .unwrap_or_else(|| panic!("not found among {found:?}"));
        assert_eq!(ours.name, "Test server");
        assert_eq!(ours.sync_version, 1);
        assert!(ours.url.starts_with("https://"), "{}", ours.url);
        assert!(ours.url.ends_with(":18443"), "{}", ours.url);

        announcer.withdraw();
        std::thread::sleep(Duration::from_millis(500));
        let later = MdnsDiscovery::new("later")
            .search(Duration::from_secs(2))
            .unwrap();
        assert!(
            later
                .iter()
                .all(|server| server.instance_id != announcement.instance_id),
            "{later:?}"
        );
    }

    fn gethostname() -> String {
        ["COMPUTERNAME", "HOSTNAME"]
            .iter()
            .find_map(|name| std::env::var(name).ok())
            .unwrap_or_else(|| "veltrunox-test".to_owned())
    }
}
