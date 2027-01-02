//! decker: one program that is every app and the command line.
//!
//! ```text
//! decker write [file]                          decker Write
//! decker stage [file]                          decker Stage
//! decker talk [file]                           decker Talk
//! decker library [bibliography|notations|pictures] [file]   decker Library
//! decker report.dkw                            the app of the file
//! decker export report.dkw --to word           the command line (the crate `decker-cli`)
//! ```
//!
//! So Typst, the fonts, the dictionaries and the pages of the apps are on the disk once. Each app
//! still runs on its own: started twice, the program is two processes, and one that fails takes no
//! other down. The crate `decker-mode` says which app a start is, `identity.rs` what makes the system see
//! different apps, `apps/` what each one does; `docs/dev/architecture/apps.md` tells the whole.

//! This is a library with a very small program around it (`main.rs`), because a Mac starts it as a
//! library: its four apps share one copy (the crate `decker-mac`).

#[cfg(feature = "apps")]
mod apps;
#[cfg(feature = "apps")]
mod dropped;
#[cfg(feature = "apps")]
mod failure;
#[cfg(feature = "apps")]
mod handed;
#[cfg(feature = "apps")]
mod identity;
#[cfg(feature = "apps")]
mod pasted;
#[cfg(feature = "apps")]
mod quitting;
#[cfg(feature = "apps")]
mod shell;
#[cfg(feature = "apps")]
mod unanswered;

#[cfg(feature = "apps")]
use decker_mode::App;
use decker_mode::Start;

/// Does what the program was started for, to its end, and says whether it went well.
#[must_use]
pub fn start() -> bool {
    let mut given = std::env::args_os();
    let name = given.next().unwrap_or_default();
    let arguments: Vec<_> = given.collect();
    // Not for a person: decker starts itself so (`typesetter.rs` of `decker-host`).
    if arguments.first().is_some_and(|word| word == decker_host::typesetter::MODE) {
        return decker_host::typesetter::work();
    }
    match Start::read(&name, &arguments) {
        Some(asked) => open(asked),
        None => decker_cli::run(cfg!(feature = "apps")),
    }
}

/// Runs an app until its last window closes.
#[cfg(feature = "apps")]
fn open(start: Start) -> bool {
    decker_words::speak(decker_session::Settings::standard().language().as_deref());
    match start.app {
        App::Write => apps::write::run(start),
        App::Stage => apps::stage::run(start),
        App::Talk => apps::talk::run(start),
        App::Library => apps::library::run(start),
    }
    true
}

/// A program built without the windows (the feature `apps`) has no app to run.
#[cfg(not(feature = "apps"))]
fn open(start: Start) -> bool {
    decker_words::speak(decker_session::Settings::standard().language().as_deref());
    eprintln!("decker: {}", decker_words::told(&start.app.not_in_this_version()));
    false
}
