//! Trust in the connection to another server (ADR-020): the HTTP client for a peer, what a
//! failed certificate check means, the fingerprint of an authority, and the check of a server
//! before pairing with it.

use crate::peer_link::PeerError;
use reqwest::blocking::Client;
use rustls::pki_types::{CertificateDer, pem::PemObject};
use sha2::{Digest, Sha256};
use std::error::Error;
use std::time::Duration;
use veltrunox_protocol::{
    SYNC_FORMAT_VERSION, SYNC_IDENTITY_PATH, ServerIdentityDto, TLS_CA_PATH, TlsAuthorityDto,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// A probe asks for little; a server that takes longer is as good as unreachable.
const PROBE_TIMEOUT: Duration = Duration::from_secs(20);

/// The SHA-256 fingerprint of a certificate as people compare it: upper-case hex pairs
/// separated by `:`. Of the first certificate in `pem`.
pub fn certificate_fingerprint(pem: &str) -> Result<String, rustls::pki_types::pem::Error> {
    let der = CertificateDer::from_pem_slice(pem.as_bytes())?;
    Ok(hex_pairs(&Sha256::digest(&der)))
}

fn hex_pairs(bytes: &[u8]) -> String {
    let pairs: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
    pairs.join(":")
}

/// The common name of the certificate's subject, or the whole subject if it has none.
fn authority_name(pem: &str) -> Option<String> {
    let der = CertificateDer::from_pem_slice(pem.as_bytes()).ok()?;
    let (_, certificate) = x509_parser::parse_x509_certificate(&der).ok()?;
    let subject = certificate.subject();
    let common = subject
        .iter_common_name()
        .find_map(|name| name.as_str().ok().map(str::to_owned));
    Some(common.unwrap_or_else(|| subject.to_string()))
}

/// A client that trusts the system's authorities, or, with `authority`, that one only: a peer
/// whose authority was accepted must keep presenting certificates from it.
pub(crate) fn client(authority: Option<&str>, timeout: Duration) -> Result<Client, PeerError> {
    let mut builder = Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(timeout);
    if let Some(pem) = authority {
        let certificate = reqwest::Certificate::from_pem(pem.as_bytes()).map_err(|error| {
            PeerError::Config(format!("the certificate is not a certificate: {error}"))
        })?;
        builder = builder
            .tls_built_in_root_certs(false)
            .add_root_certificate(certificate);
    }
    builder
        .build()
        .map_err(|error| PeerError::Config(error.to_string()))
}

/// Turns a failed request into what it means for the person: the certificate does not carry
/// the name of the address, it comes from an authority that is not trusted (or, if one was
/// accepted for the peer, from another one), or the server is not reachable at all.
pub(crate) fn reached(error: &reqwest::Error, authority_accepted: bool) -> PeerError {
    match rustls_error(error) {
        Some(rustls::Error::InvalidCertificate(problem)) => match problem {
            rustls::CertificateError::NotValidForName
            | rustls::CertificateError::NotValidForNameContext { .. } => {
                PeerError::CertificateWrongName
            }
            rustls::CertificateError::UnknownIssuer
            | rustls::CertificateError::BadSignature
            | rustls::CertificateError::UnhandledCriticalExtension
                if authority_accepted =>
            {
                PeerError::CertificateChanged
            }
            other => PeerError::CertificateUntrusted(format!("{other:?}")),
        },
        Some(other) => PeerError::CertificateUntrusted(other.to_string()),
        None => PeerError::Unreachable(chain_text(error)),
    }
}

/// The TLS error somewhere in the causes of `error`. An I/O error hides the error it wraps from
/// `source()`, so it is looked into as well.
fn rustls_error<'a>(error: &'a (dyn Error + 'static)) -> Option<&'a rustls::Error> {
    let mut current = Some(error);
    while let Some(cause) = current {
        if let Some(found) = cause.downcast_ref::<rustls::Error>() {
            return Some(found);
        }
        if let Some(wrapped) = cause
            .downcast_ref::<std::io::Error>()
            .and_then(std::io::Error::get_ref)
            && let Some(found) = rustls_error(wrapped)
        {
            return Some(found);
        }
        current = cause.source();
    }
    None
}

fn chain_text(error: &reqwest::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(inner) = source {
        text = format!("{text}: {inner}");
        source = inner.source();
    }
    text
}

/// A certificate authority a server offers, with the fingerprint computed here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedAuthority {
    pub name: String,
    pub fingerprint: String,
    pub certificate_pem: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Transport {
    Plain,
    SystemTrusted,
    /// The server's own authority, which the person has to compare and accept.
    Untrusted(OfferedAuthority),
}

/// What a check of a server found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub url: String,
    pub identity: ServerIdentityDto,
    pub transport: Transport,
}

/// The address as a base URL: trimmed, without a trailing `/`, HTTPS unless it says `http://`.
pub fn normalise_address(address: &str) -> Result<String, PeerError> {
    let address = address.trim();
    let (scheme, host) = match address.split_once("://") {
        Some(("https", host)) => ("https", host),
        Some(("http", host)) => ("http", host),
        Some(_) => {
            return Err(PeerError::Config(
                "the address starts with http:// or https://".to_owned(),
            ));
        }
        None => ("https", address),
    };
    let host = host.trim_end_matches('/');
    if host.is_empty() || host.contains(['/', '?', '#', ' ']) {
        return Err(PeerError::Config(
            "the address is a host name or an IP address with an optional port".to_owned(),
        ));
    }
    Ok(format!("{scheme}://{host}"))
}

/// Checks a server before pairing: whether it answers, who it is, and how far its certificate
/// can be trusted. An untrusted certificate is followed up by fetching the authority the server
/// offers over an unverified connection and checking that the certificate really comes from it;
/// trusting it is then up to the person, who compares the fingerprint (ADR-020).
pub fn probe(address: &str) -> Result<Probe, PeerError> {
    let url = normalise_address(address)?;
    let system = client(None, PROBE_TIMEOUT)?;
    if url.starts_with("http://") {
        let identity = identity(&system, &url, false)?;
        return Ok(Probe {
            url,
            identity,
            transport: Transport::Plain,
        });
    }
    match identity(&system, &url, false) {
        Ok(identity) => {
            return Ok(Probe {
                url,
                identity,
                transport: Transport::SystemTrusted,
            });
        }
        Err(PeerError::CertificateUntrusted(_)) => {}
        Err(other) => return Err(other),
    }
    let authority = offered_authority(&url)?;
    let identity = identity(
        &client(Some(&authority.certificate_pem), PROBE_TIMEOUT)?,
        &url,
        false,
    )
    .map_err(|error| match error {
        // The certificate does not come from the authority the server offers.
        PeerError::CertificateChanged => PeerError::CertificateUntrusted(
            "the certificate is not issued by the authority the server offers".to_owned(),
        ),
        other => other,
    })?;
    Ok(Probe {
        url,
        identity,
        transport: Transport::Untrusted(authority),
    })
}

/// Who the server at `url` is. A server without the sync does not know the path.
pub(crate) fn identity(
    client: &Client,
    url: &str,
    authority_accepted: bool,
) -> Result<ServerIdentityDto, PeerError> {
    let response = client
        .get(format!("{url}{SYNC_IDENTITY_PATH}"))
        .send()
        .map_err(|error| reached(&error, authority_accepted))?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(PeerError::TooOld);
    }
    if !response.status().is_success() {
        return Err(PeerError::Refused {
            status: response.status().as_u16(),
            code: String::new(),
        });
    }
    let identity: ServerIdentityDto = response
        .json()
        .map_err(|error| PeerError::BadAnswer(error.to_string()))?;
    if identity.format_version != SYNC_FORMAT_VERSION {
        return Err(PeerError::OtherVersion(
            identity.format_version,
            SYNC_FORMAT_VERSION,
        ));
    }
    Ok(identity)
}

/// The authority the server offers, read without checking the connection: nothing in it is
/// believed except what the person confirms by the fingerprint computed here.
fn offered_authority(url: &str) -> Result<OfferedAuthority, PeerError> {
    let unverified = Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(PROBE_TIMEOUT)
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|error| PeerError::Config(error.to_string()))?;
    let response = unverified
        .get(format!("{url}{TLS_CA_PATH}"))
        .send()
        .map_err(|error| PeerError::Unreachable(chain_text(&error)))?;
    if !response.status().is_success() {
        return Err(PeerError::CertificateUntrusted(
            "the server offers no certificate authority of its own".to_owned(),
        ));
    }
    let offered: TlsAuthorityDto = response
        .json()
        .map_err(|error| PeerError::BadAnswer(error.to_string()))?;
    let pem = offered.certificate_pem;
    let fingerprint = certificate_fingerprint(&pem)
        .map_err(|error| PeerError::BadAnswer(format!("the authority is unreadable: {error}")))?;
    Ok(OfferedAuthority {
        name: authority_name(&pem).unwrap_or_default(),
        fingerprint,
        certificate_pem: pem,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_without_a_scheme_is_https() {
        assert_eq!(
            normalise_address(" pinsplayer.local:8443/ ").unwrap(),
            "https://pinsplayer.local:8443"
        );
        assert_eq!(
            normalise_address("http://10.0.0.5:8080").unwrap(),
            "http://10.0.0.5:8080"
        );
    }

    #[test]
    fn an_address_with_a_path_or_another_scheme_is_refused() {
        for address in ["ftp://host", "https://host/api", "", "https://"] {
            assert!(
                matches!(normalise_address(address), Err(PeerError::Config(_))),
                "{address}"
            );
        }
    }

    #[test]
    fn the_fingerprint_is_the_sha256_of_the_der_bytes_in_pairs() {
        // "MAMCAQE=" is the DER sequence 30 03 02 01 01.
        let pem = "-----BEGIN CERTIFICATE-----\nMAMCAQE=\n-----END CERTIFICATE-----\n";
        let expected = hex_pairs(&Sha256::digest([0x30_u8, 0x03, 0x02, 0x01, 0x01]));
        let fingerprint = certificate_fingerprint(pem).unwrap();
        assert_eq!(fingerprint, expected);
        assert_eq!(fingerprint.len(), 32 * 3 - 1);
        assert!(
            fingerprint
                .chars()
                .all(|c| c == ':' || c.is_ascii_hexdigit() && !c.is_ascii_lowercase())
        );
    }

    #[test]
    fn text_without_a_certificate_has_no_fingerprint() {
        assert!(certificate_fingerprint("no certificate").is_err());
    }
}
