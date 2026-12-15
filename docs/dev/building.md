# Building and testing

Everything here is run in the folder `kit/`.

## What you need

- **Rust**, installed with [rustup](https://rustup.rs). `cargo` is Rust's build tool: it
  downloads dependencies, compiles, runs tests and builds the documentation.
- **Node** (version 22 or later), for the front end of the apps. `npm` is its build tool,
  the counterpart of `cargo`. Run `npm ci` once in `kit/apps/` to download what the front
  end depends on (`check.sh` does it when it has not been done).
- On Linux, the libraries Tauri builds a window with: `libwebkit2gtk-4.1-dev`,
  `libgtk-3-dev`, `librsvg2-dev`. Windows and macOS have what is needed.

## Everyday commands

| Command | What it does |
|---|---|
| `cargo build` | Compiles everything |
| `cargo run -p decker-cli` | Compiles and runs the command line (`-p` picks one crate) |
| `cargo test` | Runs every test |
| `cargo test -p decker-corpus` | Runs the tests of one crate |
| `cargo test fraction` | Runs the tests whose name contains `fraction` |
| `cargo fmt --all` | Formats the code; never format by hand |
| `cargo clippy --workspace --all-targets` | Runs the linter |
| `cargo doc --workspace --no-deps --open` | Builds the reference and opens it |
| `./check.sh` | Everything CI checks; run it before each commit |

## Running decker Write while working on it

The front end of an app is a web page (Svelte, in `kit/apps/`), shown in a window by
Tauri. There are two ways to run it.

**In the app**, as a person will use it. In `kit/apps/write/`:

```text
npm run tauri dev
```

This compiles the Rust side, starts the page and opens the window. A change to a Svelte
file shows at once; a change to Rust code restarts the app.

**In a browser**, which is quicker to start and has the browser's developer tools. The
page then talks to the command line instead of the app. In two terminals:

```text
cargo run -p decker-cli -- serve          (in kit/)
npm run dev                               (in kit/apps/write/)
```

Then open `http://localhost:1420/?open=/path/to/a/document/folder`. Everything but the
file dialogs of the system works the same (a path is asked with a prompt instead).

| Command (in `kit/apps/`) | What it does |
|---|---|
| `npm run check` | Checks the types of the front end (TypeScript, Svelte) |
| `npm test` | Runs its unit tests |
| `npm run e2e` | Drives decker Write in a browser, from key presses to the file on disk |
| `npm run tauri build` (in `write/`) | Builds the installer of the app |
| `npm run installers` (in `kit/apps/`) | Builds the installers of the three apps, one after the other |

`npm run e2e` needs `cargo build -p decker-cli` first, and a browser for Playwright
(`npx playwright install chromium`, once).

`npm run smoke` (in `write/`, `stage/` or `talk/`) starts the real app in its own window,
with the web view of the system, and drives it through WebDriver
(`apps/ui/smoke/driver.mjs`, shared). Each checks that the page loads without an error
in the console, that a sample document or presentation shows its pages (pushed by the
session), that edits, saves and the system dialog work through Tauri's commands and its
capabilities; Stage also the clipboard; Talk the two windows (the audience's follows the
presenter) and a video played from the presentation's folder only (asset scope).
`DECKER_SHOTS=<folder>` keeps pictures. It needs:

- the apps built with their pages inside: `npm run build` in `kit/apps`, then in `kit`
  `cargo build -p decker-write -p decker-stage -p decker-talk --features
  decker-write/custom-protocol,decker-stage/custom-protocol,decker-talk/custom-protocol`;
- `tauri-driver` (`cargo install tauri-driver`), `WebKitWebDriver` (package
  `webkit2gtk-driver`), `xdotool` and `xvfb-run`; without a screen the script starts
  itself under `xvfb-run`. Talk's script also needs `ffmpeg` to make its video.

The smoke runs are not part of `check.sh`: they need a screen and the system web view.

## The kinds of test

1. **Unit tests** sit at the bottom of the file they test, in a `mod tests` block marked
   `#[cfg(test)]` (compiled only for tests). A test is a function marked `#[test]`; it
   fails when it panics, which is what `assert_eq!(left, right)` does when the two differ.
2. **Examples in doc comments** (a code block inside `///` comments) are compiled and run
   by `cargo test` too, so the documentation cannot go stale.
3. **Corpus cases** are data, one case per file under `tests/corpus/`. See below.
4. **Front-end unit tests** sit beside the file they test, as `name.test.ts`. They cover
   the logic that needs no window (which key means what, how pages are merged).
5. **End-to-end tests**, in `kit/apps/{write,stage,talk}/e2e/`, start the real program and a browser,
   and do what a person does: click, type, save. They check the window and the file.

## The corpus

A case is a small text file: a description, then named parts.

```text
A fraction is written with a slash.

=== latex
\frac{a}{b}
=== typst
a/b
```

To add a case, add a file to the right folder; no Rust is needed. The folders and the parts
each expects are listed in [`kit/tests/corpus/README.md`](../../kit/tests/corpus/README.md).
The format is documented in the `decker-corpus` crate.

A case the code does not pass yet carries a part `=== pending` saying why. It is counted,
not failed; when it starts passing, the test asks for the mark to be removed.

## Reading a failing test

`cargo test` prints, for each failing test, its name and the message of the panic. For
`assert_eq!` that is the two values, `left` (what the code gave) and `right` (what was
expected). A corpus test lists every failing case by its file name, with its description.
To see what a test prints while it passes, run `cargo test name -- --nocapture`.

## When the linter refuses code

The Kit's lints are stricter than Rust's defaults, on purpose (see [the rules](style.md)).
The usual messages:

| Message | What to do |
|---|---|
| `missing documentation for …` | Add a `///` comment above the item |
| `this function has too many lines` | Split it; name the parts for what they do |
| `used unwrap() on a Result/Option` | Return the error with `?`, or handle the empty case |
