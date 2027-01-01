//! How decker uses the network: `https` only, with the certificates of this computer, and only when the person asked.
//!
//! Two things go through here: the record of a DOI (`lookup.rs`), and decker's own Python, fetched by `decker-host`.

use std::io::Read;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use ureq::tls::{Certificate, RootCerts, TlsConfig, TlsProvider};

/// How the program names itself. No version, no person, no address.
const PROGRAM: &str = "decker";

/// Whether an address is of a server of this computer, `http://127.0.0.1:4000/`, as the tests start.
#[must_use]
pub fn is_on_this_computer(address: &str) -> bool {
    let Some(host) = address.strip_prefix("http://").and_then(|rest| rest.split('/').next()) else { return false };
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    name.parse::<IpAddr>().is_ok_and(|address| address.is_loopback())
}

/// The client: `https` only (but for a test), the certificates of this computer, a limited time.
///
/// # Errors
///
/// Why no safe connection can be made.
pub(crate) fn agent(is_local: bool, patience: Duration) -> Result<ureq::Agent, String> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(patience))
        .user_agent(PROGRAM)
        .https_only(!is_local)
        .max_redirects(6);
    if is_local {
        return Ok(config.proxy(None).build().into());
    }
    let found = rustls_native_certs::load_native_certs();
    if found.certs.is_empty() {
        return Err("this computer has no list of trusted certificates".to_string());
    }
    let certificates: Vec<Certificate<'static>> =
        found.certs.iter().map(|one| Certificate::from_der(one.as_ref()).to_owned()).collect();
    // `rustls` would rather have a larger library, which needs CMake to be built, for the keys of
    // a future with quantum computers. What travels here is public: a DOI, a file anybody can have.
    #[allow(deprecated)]
    let cryptography = rustls::crypto::ring::default_provider();
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(cryptography))
        .root_certs(RootCerts::Specific(Arc::new(certificates)))
        .build();
    Ok(config.tls_config(tls).build().into())
}

/// Asks for a file and gives its bytes as they come. Whoever calls it checks that they are the ones expected.
///
/// # Errors
///
/// Why it cannot be had, as a sentence for the person.
pub fn download(address: &str, patience: Duration) -> Result<impl Read + use<>, String> {
    let agent = agent(is_on_this_computer(address), patience).map_err(|why| not_secure(&why))?;
    let answer = agent.get(address).call().map_err(|error| match error {
        ureq::Error::StatusCode(code) => format!("the server refused it (answer {code}). Try again later."),
        ureq::Error::Timeout(_) => String::from("the server took too long to answer. Try again later."),
        ureq::Error::Tls(why) => not_secure(why),
        ureq::Error::Rustls(why) => not_secure(&why.to_string()),
        ureq::Error::ConnectProxyFailed(why) => {
            log::warn!("the proxy refused a download: {why}");
            String::from("the proxy of your network refused the connection. Try another network.")
        }
        _ => String::from("the server could not be reached. Check the network connection, then try again."),
    })?;
    Ok(answer.into_body().into_reader())
}

/// The sentence for a connection that is not safe.
fn not_secure(why: &str) -> String {
    format!("the connection is not secure ({why}).")
}
