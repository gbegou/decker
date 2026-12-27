//! The side of `decker mcp`: finding the app that has a document open, and running the tools
//! there.
//!
//! A document open in an app is changed there and nowhere else: the person sees each change as it
//! comes, and can undo it. Every app that runs is asked, and has a few seconds to answer: one that is
//! stuck must not hold up the work on other documents.

use std::collections::HashMap;
use std::io::{BufReader, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use decker_host::pipes::Remote;
use decker_host::random_word;
use serde_json::{json, Value};

use super::place::{self, Address};
use super::{Asked, End, Given, Greeting};
use crate::consent::Caller;
use crate::outcome::Outcome;

/// How long an app may take to say what it has open. One that is stuck must not hold up the
/// work on other documents.
const PATIENCE: Duration = Duration::from_secs(3);

/// The apps that are running, for one `decker mcp`.
pub struct Reach {
    /// What tells this assistant from others.
    id: String,
    /// The connections, by the name of the app's socket.
    apps: HashMap<String, Arc<Remote>>,
}

impl Default for Reach {
    fn default() -> Reach {
        Reach { id: random_word(), apps: HashMap::new() }
    }
}

impl Reach {
    /// The apps that are running now, connected to.
    pub fn apps(&mut self) -> Vec<Arc<Remote>> {
        self.connected(&place::running())
    }

    /// Connections to the apps at these addresses, those that answer.
    pub(super) fn connected(&mut self, addresses: &[Address]) -> Vec<Arc<Remote>> {
        self.apps.retain(|name, app| !app.is_over() && addresses.iter().any(|one| one.name == *name));
        for address in addresses {
            if self.apps.contains_key(&address.name) {
                continue;
            }
            let Ok(stream) = place::knock(address) else { continue };
            let mut to = End::of(stream);
            let from = to.clone();
            let greeting = json!(Greeting { token: address.token.clone(), id: self.id.clone() });
            if writeln!(to, "{greeting}").is_err() {
                continue;
            }
            // An app pushes nothing here, and nothing is to be done when it ends.
            let app = Remote::start(BufReader::new(from), to, |_| {}, || {});
            self.apps.insert(address.name.clone(), app);
        }
        self.apps.values().cloned().collect()
    }

    /// The apps that are running, but the one of this name.
    pub(super) fn apps_besides(&mut self, own: Option<&str>) -> Vec<Arc<Remote>> {
        let others: Vec<Address> = place::running().into_iter().filter(|one| Some(one.name.as_str()) != own).collect();
        self.connected(&others)
    }

    /// The app that has the document at a full path open.
    pub fn holding(&mut self, path: &Path) -> Option<Arc<Remote>> {
        self.apps().into_iter().find(|app| has(app, path))
    }
}

/// Whether an app has a document open.
pub(super) fn has(app: &Remote, path: &Path) -> bool {
    let since = Instant::now();
    let answer = app.call_while(json!(Asked::Has(path.to_path_buf())), || since.elapsed() < PATIENCE);
    matches!(answer.map(serde_json::from_value), Some(Ok(Given::Has(true))))
}

/// Runs a tool in an app. `None` when the call was given up.
pub fn run(app: &Remote, tool: &str, arguments: &Value, caller: &Caller, wanted: impl Fn() -> bool) -> Option<Outcome> {
    let asked = Asked::Run { tool: tool.to_string(), arguments: arguments.clone(), caller: caller.clone() };
    let answer = app.call_while(json!(asked), wanted)?;
    Some(match serde_json::from_value(answer) {
        Ok(Given::Ran(outcome)) => outcome,
        _ => Outcome::refusal(
            "decker was closed while it worked on this. Call the tool again to go on with the file itself.",
        ),
    })
}
