//! Pairing with another server (ADR-020): a single sign-in with an admin account of the peer
//! makes a sync token there; only the token is kept, the password is used once and forgotten.

use crate::peer_link::PeerError;
use crate::peer_trust::{self, Probe, Transport};
use reqwest::{StatusCode, blocking::Client};
use std::time::Duration;
use veltrunox_core::MAX_TOKEN_NAME_CHARS;
use veltrunox_protocol::{
    CreatedApiTokenDto, CredentialsDto, LOGIN_PATH, LOGOUT_PATH, NewApiTokenDto, SessionDto,
    TOKENS_PATH, TokenScopeDto,
};
use veltrunox_server_app::PeerConfig;

const PAIRING_TIMEOUT: Duration = Duration::from_secs(30);

/// What the person confirmed about the connection after the probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Consent<'a> {
    /// The fingerprint of the authority the person compared and accepted.
    pub fingerprint: Option<&'a str>,
    /// The person confirmed that everything travels readable over plain HTTP.
    pub plain: bool,
}

/// The sign-in of an admin of the peer. Not `Debug`, so that the password cannot end up in a log.
pub struct AdminSignIn<'a> {
    pub user_name: &'a str,
    pub password: &'a str,
}

/// Pairs with the server `found` by the probe: checks that the person accepted what the probe
/// found, signs in, makes a sync token named after this server, signs out again and returns
/// what to keep. Whatever fails, a session that was opened is closed.
pub fn pair(
    found: &Probe,
    consent: Consent<'_>,
    admin: &AdminSignIn<'_>,
    own_name: &str,
) -> Result<PeerConfig, PeerError> {
    let authority = accepted_authority(found, consent)?;
    let client = peer_trust::client(authority.as_deref(), PAIRING_TIMEOUT)?;
    let accepted = authority.is_some();
    let session = sign_in(&client, &found.url, admin, accepted)?;
    let made = make_sync_token(&client, &found.url, &session, own_name, accepted);
    sign_out(&client, &found.url, &session);
    Ok(PeerConfig {
        name: found.identity.name.clone(),
        url: found.url.clone(),
        token: made?,
        ca_pem: authority,
        allow_plain: found.transport == Transport::Plain,
    })
}

/// The authority to keep for the peer, after checking the consent against what was found.
pub(crate) fn accepted_authority(
    found: &Probe,
    consent: Consent<'_>,
) -> Result<Option<String>, PeerError> {
    match &found.transport {
        Transport::Plain if consent.plain => Ok(None),
        Transport::Plain => Err(PeerError::PlainNotConfirmed),
        Transport::SystemTrusted => Ok(None),
        Transport::Untrusted(offered) => match consent.fingerprint {
            Some(accepted) if same_fingerprint(accepted, &offered.fingerprint) => {
                Ok(Some(offered.certificate_pem.clone()))
            }
            // The server offers another authority than the one the person compared.
            Some(_) => Err(PeerError::CertificateChanged),
            None => Err(PeerError::CertificateUntrusted(
                "the certificate authority was not accepted".to_owned(),
            )),
        },
    }
}

/// Compares two fingerprints regardless of case and separators.
fn same_fingerprint(left: &str, right: &str) -> bool {
    let digits = |text: &str| -> String {
        text.chars()
            .filter(char::is_ascii_hexdigit)
            .map(|c| c.to_ascii_uppercase())
            .collect()
    };
    let left = digits(left);
    !left.is_empty() && left == digits(right)
}

fn sign_in(
    client: &Client,
    url: &str,
    admin: &AdminSignIn<'_>,
    accepted: bool,
) -> Result<String, PeerError> {
    let credentials = CredentialsDto {
        user_name: admin.user_name.trim().to_owned(),
        password: admin.password.to_owned(),
    };
    let response = client
        .post(format!("{url}{LOGIN_PATH}"))
        .json(&credentials)
        .send()
        .map_err(|error| peer_trust::reached(&error, accepted))?;
    match response.status() {
        status if status.is_success() => response
            .json::<SessionDto>()
            .map(|session| session.token)
            .map_err(|error| PeerError::BadAnswer(error.to_string())),
        StatusCode::UNAUTHORIZED | StatusCode::BAD_REQUEST => Err(PeerError::PasswordRefused),
        StatusCode::TOO_MANY_REQUESTS => Err(PeerError::TooManyAttempts(retry_after(&response))),
        status => Err(PeerError::Refused {
            status: status.as_u16(),
            code: "sign_in".to_owned(),
        }),
    }
}

fn retry_after(response: &reqwest::blocking::Response) -> u64 {
    response
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

fn make_sync_token(
    client: &Client,
    url: &str,
    session: &str,
    own_name: &str,
    accepted: bool,
) -> Result<String, PeerError> {
    let request = NewApiTokenDto {
        name: token_name(own_name),
        scope: TokenScopeDto::Sync,
    };
    let response = client
        .post(format!("{url}{TOKENS_PATH}"))
        .bearer_auth(session)
        .json(&request)
        .send()
        .map_err(|error| peer_trust::reached(&error, accepted))?;
    match response.status() {
        status if status.is_success() => response
            .json::<CreatedApiTokenDto>()
            .map(|created| created.token)
            .map_err(|error| PeerError::BadAnswer(error.to_string())),
        StatusCode::FORBIDDEN => Err(PeerError::NotAdmin),
        status => Err(PeerError::Refused {
            status: status.as_u16(),
            code: "make_token".to_owned(),
        }),
    }
}

/// Ends the session at the peer. A failure leaves a session that expires on its own; the pairing
/// does not depend on it.
fn sign_out(client: &Client, url: &str, session: &str) {
    let _ = client
        .post(format!("{url}{LOGOUT_PATH}"))
        .bearer_auth(session)
        .send();
}

/// How the token is listed on the peer: after this server, within the length a name may have.
fn token_name(own_name: &str) -> String {
    format!("Sync from {}", own_name.trim())
        .chars()
        .take(MAX_TOKEN_NAME_CHARS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::peer_trust::OfferedAuthority;
    use veltrunox_protocol::{SYNC_FORMAT_VERSION, ServerIdentityDto};

    fn found(transport: Transport) -> Probe {
        Probe {
            url: "https://pi.local:8080".to_owned(),
            identity: ServerIdentityDto {
                instance_id: "pi".to_owned(),
                name: "pi".to_owned(),
                format_version: SYNC_FORMAT_VERSION,
            },
            transport,
        }
    }

    fn untrusted() -> Probe {
        found(Transport::Untrusted(OfferedAuthority {
            name: "Veltrunox local CA (pi)".to_owned(),
            fingerprint: "AB:CD:01".to_owned(),
            certificate_pem: "pem".to_owned(),
        }))
    }

    fn consent(fingerprint: Option<&str>, plain: bool) -> Consent<'_> {
        Consent { fingerprint, plain }
    }

    #[test]
    fn plain_http_needs_the_confirmation() {
        let plain = found(Transport::Plain);
        assert!(matches!(
            accepted_authority(&plain, consent(None, false)),
            Err(PeerError::PlainNotConfirmed)
        ));
        assert_eq!(
            accepted_authority(&plain, consent(None, true)).unwrap(),
            None
        );
    }

    #[test]
    fn an_untrusted_authority_needs_its_fingerprint() {
        let found = untrusted();
        assert!(matches!(
            accepted_authority(&found, consent(None, false)),
            Err(PeerError::CertificateUntrusted(_))
        ));
        assert!(matches!(
            accepted_authority(&found, consent(Some("AB:CD:02"), false)),
            Err(PeerError::CertificateChanged)
        ));
        assert_eq!(
            accepted_authority(&found, consent(Some("abcd01"), false)).unwrap(),
            Some("pem".to_owned())
        );
    }

    #[test]
    fn a_system_trusted_server_keeps_no_authority() {
        let found = found(Transport::SystemTrusted);
        assert_eq!(
            accepted_authority(&found, consent(None, false)).unwrap(),
            None
        );
    }

    #[test]
    fn the_token_name_fits_the_limit() {
        assert_eq!(token_name(" Studio-PC "), "Sync from Studio-PC");
        assert_eq!(
            token_name(&"x".repeat(100)).chars().count(),
            MAX_TOKEN_NAME_CHARS
        );
    }
}
