//! The question decker may ask over the network: what is the record of this DOI?
//!
//! The question goes to `https://doi.org/`, which sends it on to the agency the DOI is
//! registered with (Crossref for most journals, DataCite for arXiv and data); the answer is
//! the record in CSL-JSON, which the bibliography reads like a file exported from a reference
//! manager. What is sent is the DOI, and a name of the program that says nothing of the person.
//!
//! [`fetch`] is only called for a command of the person who allowed it: whoever calls it checks
//! that first. It never tries twice, and gives up after `PATIENCE`.

use std::time::Duration;

use crate::identifier::Identifier;
use crate::network::{agent, is_on_this_computer};

/// Where the records are asked.
const REGISTRY: &str = "https://doi.org/";

/// The variable that names another place, for the tests: only an address of this computer is
/// taken (see [`Registry::standard`]).
const TEST_REGISTRY: &str = "DECKER_DOI_REGISTRY";

/// How long the whole question may take.
const PATIENCE: Duration = Duration::from_secs(20);

/// The longest record read: a thousand times a usual one.
const LARGEST: u64 = 4 << 20;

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
    /// The network goes through a proxy, which does not let decker through.
    #[error(
        "The proxy of your network refused the connection to doi.org. Ask the person who runs the network to allow \
         doi.org, or try another network."
    )]
    Proxy,
    /// It took too long.
    #[error("doi.org took too long to answer. Try again later.")]
    Slow,
    /// The connection is not safe: a certificate this computer does not trust.
    #[error("The connection to doi.org is not secure ({0}). Nothing was read.")]
    Insecure(String),
    /// It answered something else.
    #[error("doi.org could not give the record ({0}). Try again later.")]
    Refused(String),
    /// What came is no answer of a registry. The details are in the log: they say nothing to the person.
    #[error("decker could not read the answer from doi.org. Try again later, or fill in the entry by hand.")]
    Unreadable,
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
        is_on_this_computer(address).then(|| Registry { address: format!("{}/", address.trim_end_matches('/')) })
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
    let agent = agent(registry.is_local(), PATIENCE).map_err(LookupError::Insecure)?;
    let asked = agent.get(format!("{}{}", registry.address, in_an_address(&doi))).header("Accept", RECORD).call();
    let mut answer = asked.map_err(|error| told(&doi, error))?;
    let kind = answer.headers().get("content-type").and_then(|kind| kind.to_str().ok()).unwrap_or_default().to_string();
    // A registry without records of this form sends the page of the paper instead.
    if !kind.contains("json") {
        return Err(LookupError::Unknown(doi));
    }
    answer.body_mut().with_config().limit(LARGEST).read_to_string().map_err(|error| told(&doi, error))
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
        ureq::Error::ConnectProxyFailed(why) => {
            log::warn!("the proxy refused doi.org: {why}");
            LookupError::Proxy
        }
        other => {
            log::warn!("doi.org: {other}");
            LookupError::Unreadable
        }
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
    fn a_proxy_that_refuses_is_said_in_plain_words() {
        let why = told("10.5555/x", ureq::Error::ConnectProxyFailed("proxy server responded 403/403".to_string()));
        assert_eq!(why, LookupError::Proxy);
        assert!(!why.to_string().contains("403"), "{why}");
        // Nor does anything else the library says reach the person.
        let other = told("10.5555/x", ureq::Error::BadUri("no host".to_string())).to_string();
        assert!(other.contains("Try again later") && !other.contains("no host"), "{other}");
    }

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
