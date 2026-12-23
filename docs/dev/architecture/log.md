# The log and the diagnostics

How decker says what it does. How to use it is in [finding a problem](../diagnosing.md).

There is one mechanism, for Rust and the windows, the apps and the command line
(`decker-host/src/diagnosis/`, whose `mod.rs` lists its files; [how to use it](../diagnosing.md)).

- **`log`, not `tracing`.** Every crate says what it does through the macros of the `log` crate, and one
  writer of our own (`journal.rs`) puts the lines in the files. `tracing` offers spans (which session,
  which call) and filters by module; but a session is one thread here, so the thread says which
  session a line is about, and a call is timed in one place (`watch.rs`). In exchange `log` is one small crate
  that our dependencies already bring, and the subscriber `tracing` needs is several more; the files, their limits and the privacy rules would have been ours to write either way.
- **The windows write in the same files**, through the backend: `ui/src/diagnosis/` watches the errors, the
  calls and the keys of a window. `startDiagnosis` is the first thing each `main.ts` does.
- **Privacy is held in one place** (`private.rs`), which every line passes, not at each log point.
- **Off, it costs nearly nothing**: a `debug!` reads one number. In a window, keys and calls are counted,
  and nothing is written.
- **Panics.** Those of a call or of a session are caught (`watched`, `guarded` in the workers): the
  person is told, with the path of the report, and goes on; the session offers what was not saved.
  One on the thread that draws ends the app, which `failure.rs` of the program starts again once. An app that
  vanished left its mark in `logs/running`, a file it holds locked while it runs: the next start sees it.
- **`shell.rs`** (`kit/crates/decker/src`) holds what the apps share around their windows: starting the log,
  the inspector in debug mode, the events of the windows, the proper end. A new app calls
  `shell::start` and `shell::run`.
