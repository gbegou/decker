//! The one question decker may ask over the network: what is the record of this DOI?
//!
//! The question goes to `https://doi.org/`, which sends it on to the agency the DOI is
//! registered with (Crossref for most journals, DataCite for arXiv and data); the answer is
//! the record in CSL-JSON, which the bibliography reads like a file exported from a reference
//! manager. What is sent is the DOI, and a name of the program that says nothing of the person.
//!
//! [`fetch`] is only called for a command of the person who allowed it: whoever calls it checks
//! that first. It never tries twice, and gives up after `PATIENCE`.

use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use ureq::tls::{Certificate, RootCerts, TlsConfig, TlsProvider};

use crate::identifier::Identifier;

/// Where the records are asked.
const REGISTRY: &str = "https://doi.org/";

/// The variable that names another place, for the tests: only an address of this computer is
/// taken (see [`Registry::standard`]).
const TEST_REGISTRY: &str = "DECKER_DOI_REGISTRY";

/// How long the whole question may take.
const PATIENCE: Duration = Duration::from_secs(20);

/// The longest record read: a thousand times a usual one.
const LARGEST: u64 = 4 << 20;

/// How the program names itself. No version, no person, no address.
const PROGRAM: &str = "decker";

/// The form of the record asked for.
const RECORD: &str = "application/vnd.citationstyles.csl+json";

/// Why there is no record. The sentences are for the person.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LookupError {
    /// The registry does not know the DOI.
    #[error("No record found for {0}. Check the DOI.")]
    Unknown(String),
    /// Nothing answered: no network, a name not found, a refused connection.
    #[error("Could not reach doi.org. Check the network connection, then try again.")]
    Offline,
    /// It took too long.
    #[error("doi.org took too long to answer. Try again later.")]
    Slow,
    /// The connection is not safe: a certificate this computer does not trust.
    #[error("The connection to doi.org is not secure ({0}). Nothing was read.")]
    Insecure(String),
    /// It answered something else.
    #[error("doi.org could not give the record ({0}). Try again later.")]
    Refused(String),
}

/// Where to ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registry {
    /// The start of the address, to which the DOI is added.
    address: String,
}

impl Registry {
    /// The registry of all DOIs, `https://doi.org/`. A test names a server of its own on this
    /// computer in the environment; any other address there is ignored, so that no setting can
    /// send the question elsewhere.
    #[must_use]
    pub fn standard() -> Registry {
        let named = std::env::var(TEST_REGISTRY).ok().and_then(|address| Registry::on_this_computer(&address));
        named.unwrap_or_else(|| Registry { address: REGISTRY.to_string() })
    }

    /// A server of a test: `http://127.0.0.1:4000/`. `None` for an address that is not of this
    /// computer.
    #[must_use]
    pub fn on_this_computer(address: &str) -> Option<Registry> {
        let host = address.strip_prefix("http://")?.split('/').next()?;
        let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
        let local = name.parse::<IpAddr>().is_ok_and(|address| address.is_loopback());
        local.then(|| Registry { address: format!("{}/", address.trim_end_matches('/')) })
    }

    /// Whether it is a test's.
    fn is_local(&self) -> bool {
        self.address.starts_with("http://")
    }
}

/// Asks for the record of a paper. The answer is CSL-JSON, as the registry wrote it.
///
/// # Errors
///
/// [`LookupError`]: why there is none.
pub fn fetch(registry: &Registry, paper: &Identifier) -> Result<String, LookupError> {
    let doi = paper.doi();
    let agent = agent(registry)?;
    let asked = agent.get(format!("{}{}", registry.address, in_an_address(&doi))).header("Accept", RECORD).call();
    let mut answer = asked.map_err(|error| told(&doi, error))?;
    let kind = answer.headers().get("content-type").and_then(|kind| kind.to_str().ok()).unwrap_or_default().to_string();
    // A registry without records of this form sends the page of the paper instead.
    if !kind.contains("json") {
        return Err(LookupError::Unknown(doi));
    }
    answer.body_mut().with_config().limit(LARGEST).read_to_string().map_err(|error| told(&doi, error))
}

/// The client: `https` only (but for a test), the certificates of this computer, a limited
/// time.
fn agent(registry: &Registry) -> Result<ureq::Agent, LookupError> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(PATIENCE))
        .user_agent(PROGRAM)
        .https_only(!registry.is_local())
        .max_redirects(6);
    if registry.is_local() {
        return Ok(config.proxy(None).build().into());
    }
    let found = rustls_native_certs::load_native_certs();
    if found.certs.is_empty() {
        return Err(LookupError::Insecure("this computer has no list of trusted certificates".to_string()));
    }
    let certificates: Vec<Certificate<'static>> =
        found.certs.iter().map(|one| Certificate::from_der(one.as_ref()).to_owned()).collect();
    // `rustls` would rather have a larger library, which needs CMake to be built, for the keys of
    // a future with quantum computers. What travels here is the DOI of a published paper.
    #[allow(deprecated)]
    let cryptography = rustls::crypto::ring::default_provider();
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(cryptography))
        .root_certs(RootCerts::Specific(Arc::new(certificates)))
        .build();
    Ok(config.tls_config(tls).build().into())
}

/// The sentence for what went wrong.
fn told(doi: &str, error: ureq::Error) -> LookupError {
    match error {
        ureq::Error::StatusCode(404 | 410) => LookupError::Unknown(doi.to_string()),
        ureq::Error::StatusCode(406) => LookupError::Unknown(doi.to_string()),
        ureq::Error::StatusCode(code) => LookupError::Refused(format!("answer {code}")),
        ureq::Error::Timeout(_) => LookupError::Slow,
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed | ureq::Error::Io(_) => LookupError::Offline,
        ureq::Error::Tls(why) => LookupError::Insecure(why.to_string()),
        ureq::Error::Rustls(why) => LookupError::Insecure(why.to_string()),
        other => LookupError::Refused(other.to_string()),
    }
}

/// A DOI as part of an address: what an address keeps for itself is written `%23`.
fn in_an_address(doi: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~/()!$&'*+,;=:@".contains(&byte);
    doi.bytes().map(|byte| if plain(byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_server_of_this_computer_can_take_the_place_of_the_registry() {
        assert!(Registry::on_this_computer("http://127.0.0.1:4000").is_some());
        for elsewhere in ["https://example.org/", "http://example.org/", "http://127.0.0.1.example.org/", "127.0.0.1"] {
            assert_eq!(Registry::on_this_computer(elsewhere), None, "{elsewhere}");
        }
    }

    #[test]
    fn a_doi_with_odd_characters_stays_one_address() {
        assert_eq!(in_an_address("10.1000/a<b>#c d?e"), "10.1000/a%3Cb%3E%23c%20d%3Fe");
        assert_eq!(in_an_address("10.1000/s(1)/x"), "10.1000/s(1)/x");
    }
}
