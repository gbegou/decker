# Building and testing

Everything here is run in the folder `kit/`.

## What you need

On **Windows without administrator rights and without Visual Studio**, follow
[the steps below](#windows-step-by-step); they bring all of this. Elsewhere:

- **Rust**, installed with [rustup](https://rustup.rs). `cargo` is Rust's build tool: it
  downloads dependencies, compiles, runs tests and builds the documentation.
- **Node** (version 22 or later), for the front end of the apps. `npm` is its build tool,
  the counterpart of `cargo`. Run `npm ci` once in `kit/apps/` to download what the front
  end depends on (`check.sh` does it when it has not been done).
- On Linux, the libraries Tauri builds a window with: `libwebkit2gtk-4.1-dev`,
  `libgtk-3-dev`, `librsvg2-dev`. On macOS, Apple's command line tools: `xcode-select --install`.
- **Python** 3.10 or later with `pytest`, `matplotlib` and `numpy`, for the tests of the Python package.

### Windows, step by step

For an **Anaconda PowerShell prompt**, without administrator rights and without Visual Studio. These are the commands that
CI runs at each push, on a fresh Windows (`.github/actions/windows-gnu`, `.github/workflows/kit.yml`), written out one by
one. They were compared with CI and **not tried by a person at a desk**. What CI does not run is marked.

The conda environment gives Node, Python, NSIS (which makes the installer) and gcc, the C compiler that a few of the
libraries need. Rust comes from rustup, with its **GNU** toolchain, the one that needs nothing of Microsoft's. The file
`.cargo/config.toml` of the repository joins the two: it names conda's gcc, so build with the environment active.

**Once.** Clone the repository in a folder with a short path, such as `C:\src\decker`, since the build makes deep folders.
Then, in that folder:

1. Make the environment. It takes some minutes.

   ```powershell
   conda env create -f conda/environment-windows.yml
   ```

2. Enter it. The prompt then starts with `(decker)`. Do this in each new prompt.

   ```powershell
   conda activate decker
   ```

3. Get Rust, unless `rustup --version` answers already (*not run by CI, whose machine has rustup*). Download
   `rustup-init.exe` from [rustup.rs](https://rustup.rs) and start it. It installs in your own folder. It says that the
   Visual Studio tools are missing: go on without them. Then open a new prompt and do step 2 again.

4. Add the GNU toolchain.

   ```powershell
   rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal --component clippy,rustfmt
   ```

5. Make it the one that is used.

   ```powershell
   rustup default stable-x86_64-pc-windows-gnu
   ```

6. Look at the result: the line `host` must end in `windows-gnu`.

   ```powershell
   rustc -vV
   ```

7. Look for the C compiler: a path in the environment must show.

   ```powershell
   Get-Command x86_64-w64-mingw32-gcc
   ```

8. Get what the tests of the Python package need.

   ```powershell
   python -m pip install pytest matplotlib numpy
   ```

9. Get what the front end needs.

   ```powershell
   cd kit\apps
   ```

   ```powershell
   npm ci
   ```

**Then**, whenever you want, in the same folder `kit\apps`:

- The installer. It is in `kit\target\installer` at the end; the first time takes 15 to 40 minutes.

  ```powershell
  npm run installer
  ```

- decker Write while you work on it (*not run by CI*).

  ```powershell
  cd write
  ```

  ```powershell
  npm run tauri dev
  ```

- Every check, from the folder of the repository.

  ```powershell
  node kit/check.mjs
  ```

If PowerShell refuses `npm` because "running scripts is disabled on this system", write `npm.cmd` in its place. Other
difficulties are in [the installer's page](installer.md#first-test-on-windows).

## Everyday commands

| Command | What it does |
|---|---|
| `cargo build` | Compiles everything |
| `cargo run -p decker` | Compiles and runs the command line (`-p` picks one crate) |
| `cargo test` | Runs every test |
| `cargo test -p decker-corpus` | Runs the tests of one crate |
| `cargo test fraction` | Runs the tests whose name contains `fraction` |
| `cargo fmt --all` | Formats the code; never format by hand |
| `cargo clippy --workspace --all-targets` | Runs the linter |
| `cargo doc --workspace --no-deps --open` | Builds the reference and opens it |
| `node check.mjs` (or `./check.sh`) | Everything CI checks; run it before each commit |

**The first build is the long one.** The dependencies (Typst, Tauri) are compiled with some optimization, so that the tests that
typeset take a fifth of the time afterwards. From nothing, that is 27 minutes of processor time instead of 11, shared by the cores: on four of
them, some 7 minutes instead of 3, and more on a slow laptop. It comes back when a dependency or Rust itself is updated, not when you change
decker. To do without it, put this line at the top of `.cargo/config.toml` in your home folder (`%USERPROFILE%\.cargo\config.toml` on
Windows); no environment variable does it:

```toml
profile.dev.package."*".opt-level = 0
```

## Running decker Write while working on it

The front end of an app is a web page (Svelte, in `kit/apps/`), shown in a window by
Tauri. There are two ways to run it.

**In the app**, as a person will use it. In `kit/apps/write/`:

```text
npm run tauri dev
```

This compiles the Rust side, starts the page and opens the window. A change to a Svelte
file shows at once; a change to Rust code restarts the app. With a file: `npm run tauri dev -- report.dkw`. The same in
`stage/`, `talk/` and `library/`: the apps are one program (`kit/crates/decker`), and `kit/apps/tauri.mjs` starts it as
the app of the folder. The page of the app is served while the others are not, so what opens another app ("Present")
needs a build with the pages inside (below).

**In a browser**, which is quicker to start and has the browser's developer tools. The
page then talks to the command line instead of the app. In two terminals:

```text
cargo run -p decker -- serve          (in kit/)
npm run dev                               (in kit/apps/write/)
```

Then open `http://localhost:1420/?open=/path/to/a/document/folder`. Everything but the
file dialogs of the system works the same (a path is asked with a prompt instead).

| Command (in `kit/apps/`) | What it does |
|---|---|
| `npm run check` | Checks the types of the front end (TypeScript, Svelte) |
| `npm test` | Runs its unit tests |
| `npm run e2e` (in `write/`, `stage/`, `talk/` or `library/`) | Drives the app of that folder in a browser, from key presses to the file on disk. After `--`, a file (`e2e/spelling.test.mjs`) or `--test-name-pattern "comma"` runs only these. The files run side by side, one for every two processors; the tests of a file, one after the other. `--test-concurrency=1` runs one file at a time, to find a test that another disturbs |
| `npm run trial:test` (in `kit/apps/`) | The verbs of a [trial](trials.md), by the tester who will use them: two people, a document, a picture, a box for files |
| `npm run e2e:coverage` (in `kit/apps/`) | The browser tests of the four apps, then how much of each source file they ran |
| `npm run installer` (in `kit/apps/`) | Builds **the** installer: one package with the four apps and the command line, for the platform it runs on (see [The installer](installer.md)) |

`npm run e2e` needs `cargo build -p decker` first, and a browser for Playwright
(`npx playwright install chromium`, once).

`npm run smoke` (in `write/`, `stage/`, `talk/` or `library/`) starts the real app in its own window,
with the web view of the system, and drives it through WebDriver
(`apps/ui/smoke/driver.mjs`, shared). Each checks that the page loads without an error
in the console, that a sample document or presentation shows its pages (pushed by the
session), that edits, saves and the system dialog work through Tauri's commands and its
capabilities, and the clipboard; Talk the two windows (the audience's follows the
presenter) and a video played from the presentation's folder only (asset scope), then a
Beamer PDF given on the command line (on one virtual screen Talk starts in its one-screen
mode; the script shows the presenter's view with V).
Stage's plays a build, and takes a slide and a file of layouts from another presentation, through
the system's dialogs. Write's and Stage's start `decker mcp` as an assistant would and check that it
lists what the window has open. Write's, Stage's and Talk's copy the diagnostics (`apps/ui/smoke/steps.mjs`).
A script finds things by what marks them (`[data-slide-item]`), never by their place in a list.
Write's also does what a person does, with the system's own mouse and keyboard rather than
WebDriver's (`apps/ui/smoke/desktop.mjs`): "New document…", a name typed in the system's save
box (in a folder whose name has a space and accents, without the ending), a click on the
page, words typed, Control+S; then it opens the `.dkw` file it made from the command line,
and on Windows with a double-click (the installer's association). WebDriver hands keys to
the page directly, so only this catches keys that the system does not give to the page.

On Linux, `npm run smoke` goes on with `e2e/person.smoke.mjs`, which does what only a real window can. Its tools are in
`apps/ui/smoke/person.mjs`:

- every file box is filled in with the keyboard: new, open, save as, export, a picture, the file of an entry, a Python program;
- files are dragged from a small GTK window (`drag_files.py`) onto Write, Stage, Talk and Library, there on a screen of twice the dots too;
- text, styles and pictures go through the clipboard with `xclip`;
- the program is killed with unsaved work, and the next start offers it; closing asks, and each answer is given;
- the web view alone is killed, in Write and in Stage: the close button brings a box of the system, and the unsaved work is offered at the next start;
- two decker Writes share a document, and decker Library works for Write and Stage at once;
- Talk presents on two screens (`xrandr --setmonitor` cuts the virtual one in two).

`node e2e/person.smoke.mjs recovery --times 5` runs one part five times, to see that it is steady. Wait there for what
shows that a step is done, never for a time. A step that waits in vain leaves a picture, `in-vain-….png`, in `DECKER_SHOTS`.
Three things stay for a person: a window that fills its screen (the virtual screen has no window manager, so only the
screen it is on is checked), printing (decker has no print box: one exports a PDF), and the notice that no Python was found
(decker looks in `/usr/bin` too, so the browser tests have it).

The apps run in debug mode, with settings and logs in a folder of their own.
`DECKER_SHOTS=<folder>` keeps pictures, and in `diagnostics/` what each run of an app says of
itself ([how to read it](diagnosing.md)). It needs:

- the program with the pages of the apps inside: `npm run build` in `kit/apps`, then in `kit`
  `cargo build -p decker --features custom-protocol`;
- `tauri-driver` (`cargo install tauri-driver`), `WebKitWebDriver` (package
  `webkit2gtk-driver`), `xdotool`, `xclip`, `xrandr` (package `x11-xserver-utils`) and `xvfb-run`; without a screen the script starts
  itself under `xvfb-run`. Talk's script also needs `ffmpeg` to make its video.
- on Windows: Microsoft's `msedgedriver.exe` of the same version as the
  WebView2 runtime (named by `DECKER_NATIVE_DRIVER`); the CI workflow shows how to get it.
  The real input goes through PowerShell.

The smoke runs are not part of `check.sh`: they need a screen and the system web view.

## Without the windows

`cargo build -p decker --no-default-features` makes the command line alone: every command, `decker serve`, `decker host`
and `decker mcp`, and no app. It needs no web view, to be built or to run, so it suits a server, a container or a script; it
also starts faster (the libraries of the web view are not loaded). Asked for an app, it says that it has none.

The feature `apps` of the crate `decker` is the difference, on unless you say otherwise. `check.sh` builds the program this
way too, runs the tests of the command line on it, and checks that nothing of Tauri is in it.

On Windows a release build has windows and shows nothing in a terminal (that is what the small `decker.exe` of the
[installer](installer.md) is for): use a development build, or this one.

The Python package starts `decker host` with the first `decker` it finds (`DECKER_BIN`, the PATH, `target/`:
`kit/python/decker_kit/_transport.py`); both kinds have that command.

## The kinds of test

1. **Unit tests** sit at the bottom of the file they test, in a `mod tests` block marked
   `#[cfg(test)]` (compiled only for tests). A test is a function marked `#[test]`; it
   fails when it panics, which is what `assert_eq!(left, right)` does when the two differ.
   The tests from outside a crate are in its folder `tests/`. In `decker-session`, `decker-host` and
   `decker-typeset` they are one program, `tests/all.rs`, which lists the files: a new file goes in that list, and
   a test says so when it does not. `cargo test -p decker-session --test all kept::` runs one file. What holds a
   time, or counts something for the whole program, is a program of its own, listed in `Cargo.toml`.
2. **Examples in doc comments** (a code block inside `///` comments) are compiled and run
   by `cargo test` too, so the documentation cannot go stale.
3. **Corpus cases** are data, one case per file under `tests/corpus/`. See below.
4. **Front-end unit tests** sit beside the file they test, as `name.test.ts`. They cover
   the logic that needs no window (which key means what, how pages are merged).
5. **End-to-end tests**, in `kit/apps/{write,stage,talk,library}/e2e/`, start the real program and a browser,
   and do what a person does: click, type, save. They check the window and the file.
   Three rules keep them steady on a busy machine. Wait for the result, never for a time:
   `until(check)` polls until the window or the file says so (a bar that closes, a count
   that changes). When a step reads a place on screen made by several keys (the caret after
   six arrows), wait for each key's effect before the next, not only for the first change.
   And nothing leaves the machine: the pages are opened with `addresses=keep`, so a link
   "opened" is only noted in `globalThis.deckerAddresses` (`addressOpener` in
   `ui/src/backend/socket.ts`), and no tab or network is involved.

## Which test for which change

`check.sh` runs nearly everything and takes long: it is for before a commit. While you work, run the few tests that look at what you
change. Rust commands are typed in `kit/`, `npm` ones in `kit/apps/`.

| You changed | Run | Then, if it passes |
|---|---|---|
| Rust in one crate | `cargo test -p decker-doc` (that crate) | the crates that use it, below |
| Text, blocks, an editing command (`decker-text`, `decker-doc`) | the same | `cargo test -p decker-session` |
| Slides, an element, a build (`decker-slides`) | `cargo test -p decker-slides` | `cargo test -p decker-session --test all slide`; `npm run e2e:stage` |
| The look of the pages (`decker-typeset`, `decker-layout`) | `cargo test -p decker-typeset` | look at a page: `cargo run -p decker -- typeset report.dkw -o out.pdf` |
| An importer or an exporter (`decker-convert`, `decker-tex`) | `cargo test -p decker-convert` | [the programs it is for](#what-other-programs-say): `tests/outside/run.sh openxml` (or `pandoc`, `typst`, `latex`) |
| The Typst code of a document, tried first in another process ([how](architecture/own-code.md)) | `cargo test -p decker-typeset -- own_code rehearsal && cargo test -p decker --test own_code` | code that takes all the time or the memory, two minutes and much memory: `cargo test -p decker --test own_code -- --ignored --test-threads=1`; `cargo fuzz run code` |
| What a PDF holds: its tags, its metadata, a standard (`decker-typeset`) | `cargo test -p decker-typeset --test all -- anonymous:: spoken::` | `tests/outside/run.sh verapdf`: veraPDF reads it in each standard |
| The format of `document.md` or `presentation.toml` | `cargo test -p decker-doc --test format_round_trip` (or `-p decker-slides`) | `cargo test -p decker-host --test all old_files::`: files of earlier months still open |
| Saving, the lock, the recovery copy | `cargo test -p decker-container`, `cargo test -p decker-session` | `cargo test -p decker-host --test all promise::`; `cargo test -p decker --test killed`, which ends the real program by force |
| A message between the window and the host | [write the types again](recipes.md#change-a-type-that-travels-to-a-window), `cargo test -p decker-host` | `npm run check`; the tests of Python |
| The command line, `decker mcp` | `cargo test -p decker --no-default-features`, `cargo test -p decker-cli -p decker-mcp` | the command itself, in a terminal; `tests/outside/run.sh mcp` for the assistants |
| TypeScript or Svelte | `npm run check`, `npm test` | the browser tests of that app: `npm run e2e:write`, `e2e:stage`, `e2e:talk`, `e2e:library` |
| `kit/apps/ui`, which the four apps share | the same | the browser tests of the four: `npm run e2e` |
| The window itself: how an app starts, menus of the system, opening a file | the app, by hand: `npm run tauri dev` in its folder | [`npm run smoke`](#running-decker-write-while-working-on-it), then CI for the two other systems |
| A label, a message | `npm run words:check` | `npm run manual:keys` if a command or a shortcut changed |
| Something that could be slower | the budgets in [Speed](speed.md) | |
| The Python package | `python3 -m pytest -q` in `kit/python/` | |
| The documentation | `node check-docs.mjs` | `cargo doc -p decker-doc --no-deps` for the comments of a crate |
| The installer | `npm run installer`, then its script `verify-…` in `kit/installer/` | CI |

The browser tests drive the program that is there: after a change in Rust, `cargo build -p decker` first, and after a change of a
page, `npm run build -w write`. Those of Python need the program too.

Before a commit: `node check.mjs`. **It does not run the browser tests, the smoke tests, nor the outside programs**: run those
of what you touched. CI runs all of them on each push to `rebuild`.

### What other programs say

decker's own tests read an export with decker's eyes. `kit/tests/outside/run.sh` gives it to the programs it is for: the
validator of Office's files, pandoc, Typst, veraPDF, LaTeX, an MCP client. Each check is named by itself:

```bash
cargo build -p decker --no-default-features
tests/outside/run.sh typst verapdf
```

The top of the script says what each one needs. A program that is not installed fails its check, so name those you
have; CI has them all, on Linux. The script is for bash: on Windows, let CI run it.

### Real papers, by hand

Fifty-five papers of arXiv, of every field and class, are the widest test of the LaTeX importer and of the typesetter.
No machine runs them: they belong to their authors, so they are downloaded and never committed. Run them after a change
of `decker-tex`, of the LaTeX importer or of the typesetter's template (about 20 minutes, 1 GB):

```bash
tests/arxiv/fetch.sh                      # once: the sources, in tests/arxiv/papers/
cargo build --release -p decker
tests/arxiv/run.sh
```

It ends with two lines, `before` (the old converter) and `now`. **Every paper must typeset** (`52 of 52`), and the
other numbers must not be worse than those of the last run in [the history](history.md). `results/results.tsv` has a line for each paper,
and `results/<paper>.errors` what the typesetter said. More is in `tests/arxiv/README.md`.

A paper that fails is first made small: a few lines of your own that fail the same way go in
`tests/outside/papers/<shape>.tex`. Two checks read that folder at each push: `cargo test -p decker-convert --test papers`
imports each file and looks at its pages, and `tests/outside/run.sh papers` exports it and gives it to LaTeX.

### Files damaged on purpose

`kit/fuzz/` calls each reader of files from anybody with files it damages, for as long as it is left to
(`cargo install cargo-fuzz` once, and `rustup toolchain install nightly`; the first build takes about 20 minutes and 5 GB, in
`fuzz/target`). After a change of a reader, some minutes of it:

```bash
cd kit/fuzz
mkdir -p corpus/word
cargo +nightly fuzz run -s none word corpus/word seeds/word -- -max_total_time=600 -timeout=10 -rss_limit_mb=2048
```

The names are those of `READERS` in `fuzz/src/lib.rs`. A file that fails is written in `artifacts/`; once corrected, copy it to `seeds/word/` under a
name that says what it is: `cargo test -p decker-convert --test hostile` reads all of `seeds/` at each push. One target reads no file: `code` compiles Typst code that
[is let through](architecture/own-code.md) without a trial in another process, which must end soon.

## What the tests cover

- **Rust, by crate and by file**: `cargo llvm-cov --workspace --html` in `kit/`
  (`cargo install cargo-llvm-cov` once). It builds everything a second time, in `target/llvm-cov-target` (some
  gigabytes: remove it afterwards). The page is `target/llvm-cov/html/index.html`.
- **The windows**: `npm run e2e:coverage` in `kit/apps/`; `npm run e2e:coverage -- write` for one app. Unit tests
  only: `npx vitest run --coverage` in `kit/apps/ui`.
- **Python**: `python3 -m pytest --cov=decker_kit` in `kit/python/` (`pip install pytest-cov`).
- **Would a test notice?** `cargo mutants -p decker-text` (`cargo install cargo-mutants`) changes the code in one
  place at a time and runs the tests of the crate; each line `MISSED` is a change no test saw. Read the line it
  names: some changes make no difference, the others ask for a test. `--shard 0/8` does an eighth, `-f
  '**/history.rs'` one file. A crate takes from a quarter of an hour to several hours.

Two kinds of test keep files to compare with:

- `decker-typeset/tests/print.rs` reads the words of the printed pages in every layout. After a change that is
  meant: `DECKER_GOLDEN=write cargo test -p decker-typeset --test all print::`, then **read what changed** with `git diff`.
- `decker-host/tests/old_files.rs` opens the files of each month kept in `kit/tests/files/`. Never change those
  files: they are what people have on their disks. When a format changes, keep a new set:
  `DECKER_FILES=2027-03 cargo test -p decker-host --test all old_files::`.

The audit of [December 2026](audits/2026-12-tests.md) says what is covered, feature by feature, and what is not.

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

The conversions are compared with the converters themselves in
`crates/decker-convert/tests/corpus.rs`, whose first lines say how to write the cases again after
a change that is meant.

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

## Builds by a machine (CI)

GitHub Actions builds and checks the Kit on every push to `rebuild` that changes `kit/`,
`.cargo/`, `conda/` or the workflow: `.github/workflows/kit.yml` (commented step by step).
It can also be started by hand: on GitHub, Actions, "Kit", "Run workflow" (branch
`rebuild`), or `gh workflow run kit.yml --ref rebuild`. Started by hand with "debug"
ticked, it keeps the pictures of the app windows and the logs even when everything passes.

Two more choices, which do not depend on each other:

- `-f mac=macos-15-intel` runs the same steps on an Intel Mac, for when GitHub has no other free (the job ends as "cancelled" after
  15 minutes). It takes two hours.
- `-f extras=true` adds what is too slow for every push: the check with Microsoft's toolchain, and on Windows and macOS the pages of a long
  document typeset by parts, compared with those of the whole, and the times of `budgets.rs` in a release build (on which nothing
  fails there yet).

| Job | Machine | What it does |
|---|---|---|
| check (Linux) | Ubuntu | `node kit/check.mjs`: everything `check.sh` checks; `cargo deny check` (licenses and known faults of the libraries) |
| check (Windows, conda + Rust GNU) | Windows | The same, built as on the owner's computer: conda environment of `conda/environment-windows.yml`, Rust's GNU toolchain (`.github/actions/windows-gnu`) |
| app (Windows installer, smoke tests) | Windows | `npm run installer` the same way; installs it silently (`/S`); starts the four installed apps and drives them (`npm run smoke`'s scripts), with the system's own mouse and keyboard for the steps a person does; uninstalls |
| app (Linux package, smoke and browser tests) | Ubuntu | `npm run installer`; `installer/verify-linux.sh --install` (with the smoke tests of the four apps, and a `.dkw` and a `.dks` opened by their file types); `npm run e2e`; the time budgets of a release build |
| outside programs | Ubuntu | [`kit/tests/outside/run.sh`](#what-other-programs-say), every check; the tests of `decker-convert` again, with LaTeX there to compile the journals' classes |
| macOS (check, disk image) | macOS | The same check; `npm run installer`; looks into the disk image and starts each app for a few seconds |
| check (Windows, MSVC) | Windows | The check with Microsoft's toolchain. Only with `extras` |

The Windows jobs take 30 to 60 minutes the first time; Cargo's and npm's caches make the
next runs faster.

**Getting the Windows installer without building it.** Every run of the Windows app job
keeps the installer it made: on the run's page (Actions, Kit, the run), under
"Artifacts", `decker-installer-windows` (a zip holding `decker-<version>-setup.exe`).
From a terminal: `gh run list -R gbegou/decker -w Kit -b rebuild` gives the runs;
`gh run download <run id> -R gbegou/decker -n decker-installer-windows` downloads it.
Artifacts are kept 90 days. The installer is not signed: SmartScreen asks ("More info",
"Run anyway").

**Reading a failed run.** On the run's page, the red job, the red step: its log ends with
the error. From a terminal: `gh run view <run id> -R gbegou/decker --log-failed`. When a
smoke test fails, the artifact `smoke-windows` (or `smoke-linux`) holds pictures of the
app's window at each step (`write-start.png`, `write-new.png`, `write-typed.png`, and
`write-typing-failed.png` if typing reached nothing). The artifacts `diagnostics-windows` and
`diagnostics-linux`, kept for every run, hold what the apps say of themselves, one zip for each start of an
app, with the detailed log ([how to read it](diagnosing.md)).

`kit/check.mjs` is the one list of checks, in Node so that Windows runs it without a Unix
shell (`node kit\check.mjs` in an Anaconda Prompt); `check.sh` only starts it. It looks for
pytest with `python3`, then `python` (`PYTHON=<path>` picks another).

## When something goes wrong in an app

See [Finding a problem from afar](diagnosing.md): what to send, where the logs are, the debug mode,
how to read them.

