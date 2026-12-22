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
| `./check.sh` | Everything CI checks; run it before each commit (on Windows: `node check.mjs`) |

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
| `npm run installer` (in `kit/apps/`) | Builds **the** installer: one package with the three apps and the command line, for the platform it runs on (see [The installer](#the-installer)) |
| `npm run installers` (in `kit/apps/`) | Builds the three Tauri installers of the apps, one each. For trying Tauri's own bundler; not what is shipped |

`npm run e2e` needs `cargo build -p decker-cli` first, and a browser for Playwright
(`npx playwright install chromium`, once).

`npm run smoke` (in `write/`, `stage/` or `talk/`) starts the real app in its own window,
with the web view of the system, and drives it through WebDriver
(`apps/ui/smoke/driver.mjs`, shared). Each checks that the page loads without an error
in the console, that a sample document or presentation shows its pages (pushed by the
session), that edits, saves and the system dialog work through Tauri's commands and its
capabilities; Write and Stage also the clipboard; Talk the two windows (the audience's follows the
presenter) and a video played from the presentation's folder only (asset scope).
Write's also does what a person does, with the system's own mouse and keyboard rather than
WebDriver's (`apps/ui/smoke/desktop.mjs`): "New document…", a name typed in the system's save
box (in a folder whose name has a space and accents, without the ending), a click on the
page, words typed, Control+S; then it opens the `.dkw` file it made from the command line,
and on Windows with a double-click (the installer's association). WebDriver hands keys to
the page directly, so only this catches keys that the system does not give to the page.

capabilities; Stage also the clipboard; Talk the two windows (the audience's follows the
presenter) and a video played from the presentation's folder only (asset scope), then a
Beamer PDF given on the command line (on one virtual screen Talk starts in its one-screen
mode; the script shows the presenter's view with V).
`DECKER_SHOTS=<folder>` keeps pictures. It needs:

- the apps built with their pages inside: `npm run build` in `kit/apps`, then in `kit`
  `cargo build -p decker-write -p decker-stage -p decker-talk --features
  decker-write/custom-protocol,decker-stage/custom-protocol,decker-talk/custom-protocol`;
- `tauri-driver` (`cargo install tauri-driver`), `WebKitWebDriver` (package
  `webkit2gtk-driver`), `xdotool`, `xclip` and `xvfb-run`; without a screen the script starts
  itself under `xvfb-run`. Talk's script also needs `ffmpeg` to make its video.
- on Windows: `tauri-driver` and Microsoft's `msedgedriver.exe` of the same version as the
  WebView2 runtime (named by `DECKER_NATIVE_DRIVER`); the CI workflow shows how to get it.
  The real input goes through PowerShell.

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
   Three rules keep them steady on a busy machine. Wait for the result, never for a time:
   `until(check)` polls until the window or the file says so (a bar that closes, a count
   that changes). When a step reads a place on screen made by several keys (the caret after
   six arrows), wait for each key's effect before the next, not only for the first change.
   And nothing leaves the machine: the pages are opened with `addresses=keep`, so a link
   "opened" is only noted in `globalThis.deckerAddresses` (`addressOpener` in
   `ui/src/backend/socket.ts`), and no tab or network is involved.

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

## The installer

`npm run installer` (in `kit/apps/`) makes **one installer for decker Write, decker Stage,
decker Talk and the `decker` command**, for the platform it runs on, and prints where the
file is: `kit/target/installer/`.

| Platform | Result | Installs to | Status |
|---|---|---|---|
| Linux (Debian, Ubuntu, Mint) | `decker_<version>_<arch>.deb` | `/usr` | built and checked here, see below |
| Windows 10/11 | `decker-<version>-setup.exe` (NSIS) | `%LOCALAPPDATA%\Programs\decker`, for the person, no administrator | **written, never run** |
| macOS 10.15 or newer | `decker-<version>.dmg` holding three `.app` | Applications, by dragging | **written, never run** |

### The choice, and why

Tauri's own bundler (`tauri build`) makes one installer **per app**: three installers,
three uninstallers, the Python package three times. It cannot put several apps in one
package, and bending it (one app with the others as side programs) would give the other two
no launcher, no icon and no window identity of their own. So the installer is **packaged by
a small script (`kit/installer/`) from the programs Cargo builds**. A Tauri app is an
ordinary program (the page is inside it, `custom-protocol`); what Tauri's bundler adds
around it is a menu entry, an icon and the resource files, which is little to write once.

Nothing is downloaded at install time. What `npm run installer` does:

1. `npm run build` builds the three pages (`kit/apps/*/dist`);
2. `installer/common.mjs` runs `cargo build --release` for `decker-cli` and the three apps
   with `custom-protocol`, in one command, so the shared libraries are compiled once;
3. `linux.mjs`, `windows.mjs` or `macos.mjs` (picked by `installer/build.mjs`) lays out the
   files and makes the package. The scripts are plain Node with no packages; nothing goes
   through a shell, so they run in PowerShell as well as in a Unix terminal.

### What is installed, and where

| | Linux | Windows | macOS |
|---|---|---|---|
| The three apps | `/usr/bin/decker-write`, `-stage`, `-talk` | `decker-write.exe`... in the install folder | `decker Write.app`... |
| Menu entry and icon of each | `/usr/share/applications/decker-<app>.desktop`, icons in `hicolor` | Start menu: one entry per app (icon inside the program) | the app's own icon |
| `decker` command line | `/usr/bin/decker`, on the PATH | `decker.exe` in the install folder, which the installer adds to the person's PATH | inside Write: `decker Write.app/Contents/MacOS/decker`; not on the PATH (see below) |
| Python package for macros | **once**: `/usr/lib/decker/python/decker` | **once**: `python\decker` in the install folder | in each of Write and Stage: `Contents/Resources/python/decker` (0.5 MB; a Mac app is self-contained, and Talk runs no macros) |
| Fonts, Typst packages, dictionaries | compiled into the programs: no files | same | same |
| Licences and notices (`LICENSE-MIT`, `LICENSE-APACHE`, `third-party.md`, `THIRD-PARTY-NOTICES.txt` written by `third-party-notices.mjs`) | `/usr/share/doc/decker/` | install folder | on the disk image |
| Uninstaller | `apt remove decker` | "Apps & features", or `uninstall.exe` | drag the apps to the Trash |

The uninstallers remove everything the installer put and nothing else: the person's
settings (`~/.config/decker`, `%APPDATA%\decker`, `~/Library/Application Support/decker`)
and documents stay.

**Opening a document from the file manager.** A document is a `.dkw` file and a
presentation a `.dks` file, and a folder still works, so:

- Linux: the package installs `/usr/share/mime/packages/decker.xml` (types
  `application/vnd.decker.write` for `*.dkw` and `application/vnd.decker.stage` for `*.dks`);
  Write's menu entry opens the first, Stage's and Talk's the second, and all three list
  `inode/directory`, so "Open With" offers them for folders (none is the default).
  `verify-linux.sh` checks the types and the entries.
- Windows: `.dkw` opens in Write and `.dks` in Stage on double-click, with the program's
  icon (ProgIDs under `HKCU\Software\Classes`, no administrator); Talk is listed under "Open
  with" for `.dks`. Two folder entries, "Open folder with decker Write" and "... Stage", are
  kept for folders; the one for Talk was dropped (a folder cannot be told as a presentation,
  and Talk is reached through `.dks`). `windows.nsi` was compiled with `makensis` as a syntax
  check; not run on Windows. The GNU toolchain path is unchanged (no Unix shell,
  `WebView2Loader.dll` beside the programs).
- macOS: `Info.plist` declares the document types and the exported types (`org.decker.write-document`,
  `org.decker.stage-presentation`). Written, not run; macOS hands a double-clicked file over
  as an Apple event, which the apps do not handle yet, so File, Open in the app still applies.

The apps need Rust 1.89 (the file lock is `File::try_lock` of the standard library).

**How the apps find the resources.** One list, `INSTALLED_LAYOUTS` in
`kit/crates/decker-host/src/macros/python.rs`, names where each platform keeps the Python
package relative to the running program (`python`, `../lib/decker/python`,
`../Resources/python`); a test there checks each layout. The apps do not start each other
(Stage has no "present with Talk"; a presentation saved in Stage is opened in Talk), so
nothing else depends on how they are installed side by side.

**Version.** One number, `version` under `[workspace.package]` in `kit/Cargo.toml`. The
`tauri.conf.json` files have no version (Tauri then takes the one of the Cargo package, which
inherits it), and the scripts read it from there. (The `package.json` files say 0.1.0 and
are not used for anything shipped.)

**WebView2 (Windows).** The apps draw their windows with Microsoft's WebView2. Windows 11
and an updated Windows 10 have it. Tauri's installers download a "bootstrapper" when it is
missing; this one **assumes it is present** so that it needs no network: it checks, and if
missing tells the person where to get the runtime (and lets them stop or go on).

**Not signed.** Signing and notarisation are out of scope. For your own test:
Windows SmartScreen says "Windows protected your PC" for an unsigned installer you downloaded
or copied from another machine: click "More info", then "Run anyway" (or right-click the
file, Properties, tick "Unblock"). A file you built on that very machine is not stopped.
macOS Gatekeeper refuses an app that is neither signed nor notarised if it carries the
quarantine mark that a browser or AirDrop adds. Right-click the app, Open, Open; or in a
terminal `xattr -dr com.apple.quarantine "/Applications/decker Write.app"` (and the other
two). Apple silicon needs a signature of some kind: the script gives each app an "ad hoc" one.

### Linux (built and checked here)

Needs `dpkg-deb` (any Debian-family system) and what [What you need](#what-you-need) lists.
In `kit/apps/`: `npm ci` once, then `npm run installer`. Install with
`sudo apt install ./target/installer/decker_0.1.0_amd64.deb` (from `kit/`; `apt` pulls
`libwebkit2gtk-4.1-0` and `libgtk-3-0`; Python 3.10 or newer is recommended, for macros).
Remove with `sudo apt remove decker`. No AppImage or rpm: they would need more tools and
nobody asked; the `.deb` does the job on the owner's kind of system.

`kit/installer/verify-linux.sh [file.deb] [--install]` checks the package without
installing it (files, menu entries, `ldd`, `decker --version`, a macro importing the package
from the installed folder, `npm run smoke` of the three apps on a virtual screen), and with
`--install` really installs, runs and removes it and checks nothing is left.

What was run (Ubuntu-family container, release build, WebKitGTK 2.52): the build of the four
release programs (18 minutes from nothing, about 12 GB in `kit/target`); the package
(`decker_0.1.0_amd64.deb`, **83 MB**, 291 MB installed: each program holds the fonts,
Typst packages and dictionaries, about 70 MB); `verify-linux.sh --install` passed every step:
41 files, `ldd` finds every library, `decker --version`, a macro imported the package from
`<prefix>/usr/lib/decker/python`, the three `npm run smoke` runs passed on the installed
programs, `dpkg -i`, then `dpkg -r` left nothing. `desktop-file-validate` is not installed
here, so the menu entries were only checked for their keys (install `desktop-file-utils`
and the script then uses it). Not run: a real desktop (the menu entry shown by a shell, the
icon in a dock), `apt` resolving the two dependencies (they were already present), another
Debian release.

### First test on Windows

Written for someone running it for the first time, from an **Anaconda Prompt** or
PowerShell. Nothing needs a Unix shell. **Written, never run: the first run may well fail;
the point of this list is to see exactly where.**

There are two ways to have a compiler on Windows; either works, do not mix them:

- **Without administrator rights (the owner's setup)**: the conda environment of
  `conda/environment-windows.yml` (Node, gcc, NSIS) and Rust's **GNU** toolchain from rustup
  (`rustup default stable-x86_64-pc-windows-gnu`). The repository's `.cargo/config.toml`
  holds what this needs (linking, the C compiler's name, the C runtime of the C code). Build
  with the environment active. Steps 1, 2 and 4 below are then not needed.
- **With Visual Studio**: steps 1 to 6 below, and the MSVC toolchain.

Prerequisites of the Visual Studio way, all once:

1. **Visual Studio Build Tools** with the workload "Desktop development with C++" (the
   MSVC compiler, `link.exe` and the Windows SDK): `winget install Microsoft.VisualStudio.2022.BuildTools`,
   then add the workload in its installer. Rust needs it to link.
2. **Rust with the MSVC toolchain**: `winget install Rustlang.Rustup`, then
   `rustup default stable-x86_64-pc-windows-msvc`. (Not the `gnu` toolchain.)
3. **Node 22 or newer**, from nodejs.org (`winget install OpenJS.NodeJS.LTS`) or
   `conda install -c conda-forge nodejs` (22 or newer; check `node -v`).
4. **NSIS 3**: `winget install NSIS.NSIS` (or the installer from nsis.sourceforge.io). Without
   it the script says so and stops. (The copy Tauri's own bundler downloads, in
   `%LOCALAPPDATA%\tauri\NSIS`, is used if it is there; it is not needed otherwise.
   conda-forge has an `nsis` package too, but it is not checked.)
5. **WebView2** runtime: present on Windows 11 and updated Windows 10. Check with
   `reg query "HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" /v pv`.
   If missing: https://developer.microsoft.com/microsoft-edge/webview2/ (Evergreen).
6. **Git**, to get the code. Python is only needed to run macros, not to build.

Pitfalls of conda on Windows:

- **PATH shadowing.** An activated conda environment puts its own folders first on `PATH`.
  If it contains MSYS2 tools (`m2-base`, `m2w64-*`, or the base of some Anaconda
  distributions), `link.exe` can be GNU's `link` (it makes a hard link), not Microsoft's, and
  Cargo fails with "link: extra operand ...". Check with `where link`: the first line must
  be in `...\MSVC\...\bin\Hostx64\x64\`. If not, run the build from the
  **"x64 Native Tools Command Prompt for VS"**, or in a prompt where you ran `conda deactivate`
  (the build needs no Python), or remove the msys2 packages from the environment.
  Conda's compilers (`vs2022_win-64` and the like) are not needed and best not installed.
- **`npm` from conda or from nodejs.org**: either works; do not mix (`where npm` should show
  one). Run `npm ci` in a prompt where `node -v` says 22+.
- **Long paths.** `npm ci` and Cargo make deep folders. Clone to a short path (`C:\src\decker`),
  and if you see "path too long", enable long paths:
  `git config --system core.longpaths true` and, as administrator,
  `reg add HKLM\SYSTEM\CurrentControlSet\Control\FileSystem /v LongPathsEnabled /t REG_DWORD /d 1 /f`.
- **Macros** use your Python: the apps look for it in this order: the setting in Macros;
  `DECKER_PYTHON`; `.venv` in the document; **the conda environment the app was started from**
  (`CONDA_PREFIX`, `CONDA_PYTHON_EXE`, set in an Anaconda Prompt); `python.exe`/`python3` on the `PATH`;
  `py -3`. An app started from the Start menu knows no conda environment, so either start it
  from the Anaconda Prompt (`decker-write`, since the install folder is on the PATH) or choose
  the interpreter once in Macros, Python interpreter (for instance `C:\Users\you\anaconda3\python.exe`).

**Line ends.** Git for Windows checks text files out with Windows line ends unless the
repository says otherwise; `kit/.gitattributes` says otherwise (some files are built into
the programs as they are, and a LaTeX export then had `\r` in its title block). A clone made
before that file existed (22 December) keeps the old line ends: renew it once, in the
repository, with `git rm -r -q --cached kit` then `git reset -q --hard` (this drops changes
you made yourself in `kit/`). `cargo test -p decker-layout` says when a checkout still has
them.

The steps (in an Anaconda Prompt or PowerShell, in the repository):

```text
cd kit\apps
npm ci
npm run installer
```

What you should see: `npm run build` ending with three `built in ...` lines; then
`$ cargo build --release -p decker-cli ...` (the first time 15 to 40 minutes, several GB in
`kit\target`); then `$ ...makensis.exe ...` and finally
`Installer ready: ...\kit\target\installer\decker-0.1.0-setup.exe`.

Then, in order:

1. Double-click the file. SmartScreen: "More info", "Run anyway". The installer shows the
   progress and ends; no question is asked (a WebView2 warning is the only possible one).
2. The Start menu has **decker Write**, **decker Stage** and **decker Talk**, each with
   its own icon. Start each: a window opens.
3. In a **new** terminal: `decker --version` prints `decker 0.1.0`.
4. Make a document: `decker --help`; in Write, File, New (or open a folder that holds
   `document.md`), type, save. In Stage open a folder with `presentation.toml`, then in Talk.
5. Right-click a folder in Explorer: the three decker entries; "Open as a document in decker Write" opens it.
6. Macros: in Write, the Macros panel shows the Python it found (version) or says why not.
7. Uninstall: Settings, Apps, decker, Uninstall (or `%LOCALAPPDATA%\Programs\decker\uninstall.exe`).
   Check that the folder is gone, the Start entries are gone, `decker` is no longer found in
   a new terminal, and `%APPDATA%\decker` (your settings) is still there.

**If a step fails**, send back: the step number; for steps before the installer exists, the
**last 60 lines of the output** of `npm run installer`, plus `node -v`, `rustc -V`,
`where link`, `where makensis`, `conda info | findstr "active env"` and the output of
`echo %PATH%`; for the installer itself, a screenshot of the page where it fails; for an app that does not start,
start it from a terminal (`"%LOCALAPPDATA%\Programs\decker\decker-write.exe"`) and send
what it prints, and the Windows Event Viewer entry "Application Error" if there is one.

### First test on macOS

**Written, never run.** Needs the Xcode command line tools (`xcode-select --install`),
Rust (`rustup`) and Node 22+. In `kit/apps/`: `npm ci`, `npm run installer`. It makes
`kit/target/installer/decker-0.1.0.dmg` for the Mac it runs on. Open it, drag the three apps
to Applications, start each (first time: right-click, Open, as above). For the command
line: `sudo ln -s "/Applications/decker Write.app/Contents/MacOS/decker" /usr/local/bin/decker`,
then `decker --version`. If it fails, send the last 60 lines of the output of
`npm run installer`, `uname -m`, and for an app that does not start, what
`"/Applications/decker Write.app/Contents/MacOS/decker-write"` prints in a terminal.

### Builds by a machine (CI)

GitHub Actions builds and checks the Kit on every push to `rebuild` that changes `kit/`,
`.cargo/`, `conda/` or the workflow: `.github/workflows/kit.yml` (commented step by step).
It can also be started by hand: on GitHub, Actions, "Kit", "Run workflow" (branch
`rebuild`), or `gh workflow run kit.yml --ref rebuild`. Started by hand with "debug"
ticked, it keeps the pictures of the app windows and the logs even when everything passes.

| Job | Machine | What it does |
|---|---|---|
| check (Linux) | Ubuntu | `node kit/check.mjs`: everything `check.sh` checks |
| check (Windows, conda + Rust GNU) | Windows | The same, built as on the owner's computer: conda environment of `conda/environment-windows.yml`, Rust's GNU toolchain (`.github/actions/windows-gnu`) |
| app (Windows installer, smoke tests) | Windows | `npm run installer` the same way; installs it silently (`/S`); starts the installed decker Write and Stage and drives them (`npm run smoke`'s scripts), with the system's own mouse and keyboard for the steps a person does; uninstalls |
| app (Linux package, smoke and browser tests) | Ubuntu | `npm run installer`; `installer/verify-linux.sh --install` (with the smoke tests of the three apps); `npm run e2e` |

The Windows jobs take 30 to 60 minutes the first time; Cargo's and npm's caches make the
next runs faster. macOS is not in CI yet (`kit/installer/installer.yml` is the draft of a
macOS job).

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
`write-typing-failed.png` if typing reached nothing) and decker's log file.

`kit/check.mjs` is the one list of checks, in Node so that Windows runs it without a Unix
shell (`node kit\check.mjs` in an Anaconda Prompt); `check.sh` only starts it. It looks for
pytest with `python3`, then `python` (`PYTHON=<path>` picks another).

### When something goes wrong in an app: diagnostics and the log

The apps write what goes wrong to a log file: `logs/decker.log` in decker's config folder
(`%APPDATA%\decker\logs\decker.log` on Windows, `~/.config/decker/logs/decker.log` on
Linux, `~/Library/Application Support/decker/logs/decker.log` on macOS). In it: the calls
the window made that failed or were refused, errors of the page, a panic of the Rust side.
Never the text of a document. It starts again past 1 MB (the previous one is kept as
`decker.old.log`).

In decker Write, **Help, Copy diagnostics** puts on the clipboard (and shows) what a report
needs: the version, the system and the toolchain the programs were built with (`gnu` or
`msvc`), the web view and its version, whether the page has the keyboard, how many keys the
page saw and how many edits it sent (this tells where typing stops), the state of the open
document, what the typesetter said, and the last problems of the program and of the window.
To report a problem: do what fails, then Help, Copy diagnostics, and paste the text in the
report, with the log file attached if it holds older lines that matter.

