//! How a paired peer can be used now (ADR-020), and accepting its certificate authority again
//! after it changed. Blocking: both ask the peer.

use crate::peer_link::{PeerError, PeerLink};
use crate::peer_pairing::{self, Consent};
use crate::peer_trust;
use veltrunox_server_app::{Peer, PeerConfig};

/// The state of a peer as the interface names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeerState {
    Ready,
    Unreachable(String),
    /// Its token was revoked or refused.
    PairAgain,
    /// It takes no part in a sync, or speaks another version of it.
    TooOld,
    /// Its authority is not the accepted one any more; it has to be compared and accepted.
    CertificateChanged,
    /// The address does not match the names in its certificate.
    NameMismatch,
    /// Another server than the paired one answers at the address.
    OtherServer,
}

/// Asks the peer who it is (without the token) and then whether it takes the token.
pub fn check(peer: &Peer) -> PeerState {
    match reach(peer) {
        Ok(()) => PeerState::Ready,
        Err(Checked::OtherServer) => PeerState::OtherServer,
        Err(Checked::Peer(error)) => state_of(&error),
    }
}

enum Checked {
    OtherServer,
    Peer(PeerError),
}

impl From<PeerError> for Checked {
    fn from(error: PeerError) -> Self {
        Self::Peer(error)
    }
}

fn reach(peer: &Peer) -> Result<(), Checked> {
    let link = PeerLink::new(&peer.config)?;
    let identity = link.identity()?;
    if peer
        .instance_id
        .as_ref()
        .is_some_and(|paired| *paired != identity.instance_id)
    {
        return Err(Checked::OtherServer);
    }
    link.check_token()?;
    Ok(())
}

fn state_of(error: &PeerError) -> PeerState {
    match error {
        PeerError::SignInRefused | PeerError::NotAllowed => PeerState::PairAgain,
        PeerError::TooOld | PeerError::OtherVersion(..) => PeerState::TooOld,
        // No authority kept, and the system does not trust it either: as good as changed.
        PeerError::CertificateChanged | PeerError::CertificateUntrusted(_) => {
            PeerState::CertificateChanged
        }
        PeerError::CertificateWrongName => PeerState::NameMismatch,
        other => PeerState::Unreachable(other.to_string()),
    }
}

/// Why accepting the authority again failed.
#[derive(Debug, thiserror::Error)]
pub enum TrustError {
    #[error(transparent)]
    Peer(#[from] PeerError),
    #[error("another server than the paired one answers at the address")]
    OtherServer,
}

/// Checks the peer again and keeps the authority it offers now if it has the fingerprint the
/// person compared. The token and everything else of the peer stay. Returns the identity of the
/// peer with what to keep.
pub fn trust_again(peer: &Peer, fingerprint: &str) -> Result<(String, PeerConfig), TrustError> {
    let found = peer_trust::probe(&peer.config.url)?;
    if peer
        .instance_id
        .as_ref()
        .is_some_and(|paired| *paired != found.identity.instance_id)
    {
        return Err(TrustError::OtherServer);
    }
    let consent = Consent {
        fingerprint: Some(fingerprint),
        plain: peer.config.allow_plain,
    };
    let ca_pem = peer_pairing::accepted_authority(&found, consent)?;
    Ok((
        found.identity.instance_id,
        PeerConfig {
            ca_pem,
            ..peer.config.clone()
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_failure_gets_the_state_that_says_what_to_do() {
        assert_eq!(state_of(&PeerError::SignInRefused), PeerState::PairAgain);
        assert_eq!(state_of(&PeerError::NotAllowed), PeerState::PairAgain);
        assert_eq!(state_of(&PeerError::TooOld), PeerState::TooOld);
        assert_eq!(state_of(&PeerError::OtherVersion(2, 1)), PeerState::TooOld);
        assert_eq!(
            state_of(&PeerError::CertificateChanged),
            PeerState::CertificateChanged
        );
        assert_eq!(
            state_of(&PeerError::CertificateWrongName),
            PeerState::NameMismatch
        );
        assert!(matches!(
            state_of(&PeerError::Unreachable("refused".into())),
            PeerState::Unreachable(_)
        ));
    }
}
