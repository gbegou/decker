//! A document opened to change it, as an app opens it: with a host, in a session.

use std::path::{Path, PathBuf};

use decker_history::{Access, Signer};
use decker_host::{Call, Host, OpenedKind, Reply, SessionId};
use decker_session::{Done, OpenDocument};

/// Where a person gives the access token of a shared place: on a command line, others would see it.
const TOKEN: &str = "DECKER_TOKEN";

/// Who runs the command, and what opens the shared place.
#[derive(clap::Args)]
pub struct Who {
    /// The name that signs what you do [default: `DECKER_AUTHOR`, or your login name]
    #[arg(long, value_name = "NAME")]
    author: Option<String>,
}

impl Who {
    /// The name.
    fn name(&self) -> String {
        let known = ["DECKER_AUTHOR", "USER", "USERNAME"].into_iter().filter_map(|name| std::env::var(name).ok());
        self.author.clone().into_iter().chain(known).find(|name| !name.trim().is_empty()).unwrap_or_default()
    }

    /// The same, as versions are signed.
    pub fn signer(&self) -> Signer {
        Signer { name: self.name(), email: String::new() }
    }
}

/// What opens a shared place that asks who is there.
#[derive(clap::Args)]
pub struct Key {
    /// Your user name, if the repository asks you to sign in. Put your access token in the environment variable
    /// `DECKER_TOKEN`
    #[arg(long, value_name = "NAME")]
    user: Option<String>,
}

impl Key {
    /// The user name and the token.
    pub fn access(&self) -> Access {
        Access { name: self.user.clone().unwrap_or_default(), secret: std::env::var(TOKEN).unwrap_or_default() }
    }
}

/// A document or a presentation that is open; closed when this goes.
pub struct Opened {
    /// The host that has it.
    host: Host,
    /// Its session.
    pub session: SessionId,
    /// Whether it is a presentation.
    is_presentation: bool,
}

/// A host with the settings of the person: the places they share through are known in the apps too.
#[cfg(not(test))]
pub fn host() -> Host {
    Host::new(|_| {})
}

/// A host for the tests, with the settings and the working folders of nobody.
#[cfg(test)]
pub fn host() -> Host {
    std::thread_local! {
        /// The folder they are in, for one test.
        static AWAY: tempfile::TempDir = tempfile::tempdir().expect("a folder");
    }
    AWAY.with(|home| {
        let host = Host::new(|_| {});
        host.set_macro_settings(decker_session::Settings::at(Some(home.path().join("settings"))));
        host.with_area(decker_host::Area::at(&home.path().join("open")))
    })
}

/// The answer of a host to a call, or why it did not do it.
///
/// # Errors
///
/// The sentence of the host.
pub fn answered(host: &Host, call: Call) -> Result<Reply, String> {
    match host.call(call) {
        Reply::Failed(why) => Err(why),
        Reply::NeedsKey => Err(format!(
            "The repository asks you to sign in, or refused your access token. Give your user name with `--user`, and \
             put your access token in {TOKEN}."
        )),
        reply => Ok(reply),
    }
}

impl Opened {
    /// Opens what a path names. What an earlier run left unsaved is for the person to judge, in the app.
    ///
    /// # Errors
    ///
    /// A message for the terminal when it cannot be opened, or has such work.
    pub fn at(path: &Path, who: &Who) -> Result<Opened, String> {
        let host = host();
        let full = full(path);
        let reply = answered(&host, Call::Open { path: full.display().to_string(), author: who.name() })?;
        let Reply::Opened { session, recovery, kind, .. } = reply else {
            return Err(format!("Could not open {}.", path.display()));
        };
        let opened = Opened { host, session, is_presentation: kind == OpenedKind::Presentation };
        if recovery {
            return Err(crate::place::unsaved(path));
        }
        if kind == OpenedKind::Project {
            return Err(String::from("This is a Typst project, not a document."));
        }
        Ok(opened)
    }

    /// The same, for a command that presentations do not have.
    ///
    /// # Errors
    ///
    /// As [`Opened::at`], and for a presentation.
    pub fn document(path: &Path, who: &Who) -> Result<Opened, String> {
        let opened = Opened::at(path, who)?;
        if opened.is_presentation {
            return Err(String::from("This is a presentation. The command is for documents only."));
        }
        Ok(opened)
    }

    /// Makes a call.
    ///
    /// # Errors
    ///
    /// The sentence of the host.
    pub fn call(&self, call: Call) -> Result<Reply, String> {
        answered(&self.host, call)
    }

    /// Reads or changes a document on its session.
    ///
    /// # Errors
    ///
    /// That it was closed, which no command does meanwhile.
    pub fn with<T: Send + 'static>(
        &self,
        session: SessionId,
        work: impl FnOnce(&mut OpenDocument) -> (T, Option<Done>) + Send + 'static,
    ) -> Result<T, String> {
        self.host.on_document(session, work).ok_or_else(|| String::from("The document was closed."))
    }

    /// Writes the document in its file.
    ///
    /// # Errors
    ///
    /// When it could not be written.
    pub fn save(&self) -> Result<(), String> {
        self.call(Call::Save { session: self.session })?;
        if self.with(self.session, |open| (open.is_modified(), None))? {
            return Err(String::from("Could not save the document. Its folder may be read-only."));
        }
        Ok(())
    }
}

impl Drop for Opened {
    /// Closes the session: a `.dkw` file is free again.
    fn drop(&mut self) {
        self.host.call(Call::Close { session: self.session });
    }
}

/// A path as seen from anywhere, whether something is there or not.
pub fn full(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}
