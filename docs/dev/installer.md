# The installer

`npm run installer` (in `kit/apps/`) makes **one installer for decker Write, decker Stage,
decker Talk, decker Library and the `decker` command**, for the platform it runs on, and prints where the
file is: `kit/target/installer/`.

| Platform | Result | Installs to | Status |
|---|---|---|---|
| Linux (Debian, Ubuntu, Mint) | `decker_<version>_<arch>.deb` | `/usr` | built and checked here, see below |
| Windows 10/11 | `decker-<version>-setup.exe` (NSIS) | `%LOCALAPPDATA%\Programs\decker`, for the person, no administrator | built, installed, used and removed by CI at each push |
| macOS 10.15 or newer | `decker-<version>.dmg` holding four `.app` | Applications, by dragging | built and each app started by CI at each push; never used by a person |

## The choice, and why

Tauri's own bundler (`tauri build`) makes one installer **per app**: four installers,
four uninstallers, the Python package three times. It cannot put several apps in one
package, and bending it (one app with the others as side programs) would give the other two
no launcher, no icon and no window identity of their own. So the installer is **packaged by
a small script (`kit/installer/`) from the programs Cargo builds**. A Tauri app is an
ordinary program (the page is inside it, `custom-protocol`); what Tauri's bundler adds
around it is a menu entry, an icon and the resource files, which is little to write once.

Nothing is downloaded at install time. What `npm run installer` does:

1. `npm run build` builds the four pages (`kit/apps/*/dist`);
2. `installer/common.mjs` runs `cargo build --release` for `decker-cli` and the four apps
   with `custom-protocol`, in one command, so the shared libraries are compiled once;
3. `linux.mjs`, `windows.mjs` or `macos.mjs` (picked by `installer/build.mjs`) lays out the
   files and makes the package. The scripts are plain Node with no packages; nothing goes
   through a shell, so they run in PowerShell as well as in a Unix terminal.

## What is installed, and where

| | Linux | Windows | macOS |
|---|---|---|---|
| The four apps | `/usr/bin/decker-write`, `-stage`, `-talk`, `-library` | `decker-write.exe`... in the install folder | `decker Write.app`... |
| Menu entry and icon of each | `/usr/share/applications/decker-<app>.desktop`, icons in `hicolor` | Start menu: one entry per app (icon inside the program), two for Library (`.ico` files beside it) | the app's own icon |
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
  and Talk is reached through `.dks`). The GNU toolchain path is unchanged (no Unix shell,
  `WebView2Loader.dll` beside the programs).
- macOS: `Info.plist` declares the document types and the exported types (`org.decker.write-document`,
  `org.decker.stage-presentation`). No test opens a file this way; macOS hands a double-clicked file over
  as an Apple event, which the apps do not handle yet, so File, Open in the app still applies.

**decker Library has two entries.** It is one program (about 70 MB, most of it Typst and its fonts, so a second program
would add as much) that shows a bibliography or notations, by the word it is started with. "decker Bibliography" and
"decker Notations" in the menu start it with `bibliography` and `notations`, each with its icon. It runs once whoever
starts it ([why and how](architecture/managers.md#one-window-for-a-file)). On a Mac it is one bundle, since a bundle has
one icon and no arguments; its first window offers the two.

**`.bib` files are not taken over.** Another program (JabRef, a text editor) opens them, and must go on.

- Windows: `decker-library.exe` is written under `OpenWithList` of `.bib` and `.toml`, never as their default value nor as
  a ProgID. The uninstaller removes its own keys and leaves what others wrote there.
- macOS: the bundle opens `bib` and `toml` with the rank `Alternate`. decker Library handles the Apple event that brings
  the file (`decker_shell::run_opening`). **Not tried on a Mac.**
- Linux: the entries name no type for them. Where no program is set for a type, GNOME takes the first entry that names it
  (tried with `gio mime`: an entry that names `text/x-bibtex` takes the file from the text editor), and there is no way to
  say "only offered". The entry has `%f`, so it is in the full list of "Open with". `verify-linux.sh` checks that no
  entry names these types.

The apps need Rust 1.89 (the file lock is `File::try_lock` of the standard library).

**How the apps find the resources.** One list, `INSTALLED_LAYOUTS` in
`kit/crates/decker-host/src/macros/python.rs`, names where each platform keeps the Python
package relative to the running program (`python`, `../lib/decker/python`,
`../Resources/python`); a test there checks each layout. Stage starts Talk ("Present with decker
Talk"), which it looks for beside itself: keep the programs in one folder, as every
installer does.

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

## Linux (built and checked here)

Needs `dpkg-deb` (any Debian-family system) and what [What you need](building.md#what-you-need) lists.
In `kit/apps/`: `npm ci` once, then `npm run installer`. Install with
`sudo apt install ./target/installer/decker_0.1.0_amd64.deb` (from `kit/`; `apt` pulls
`libwebkit2gtk-4.1-0` and `libgtk-3-0`; Python 3.10 or newer is recommended, for macros).
Remove with `sudo apt remove decker`. No AppImage or rpm: they would need more tools and
nobody asked; the `.deb` does the job on the owner's kind of system.

`kit/installer/verify-linux.sh [file.deb] [--install]` checks the package without
installing it (files, menu entries, `ldd`, `decker --version`, a macro importing the package
from the installed folder, `npm run smoke` of the four apps on a virtual screen), and with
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

## First test on Windows

Written for someone running it for the first time, from an **Anaconda Prompt** or
PowerShell. Nothing needs a Unix shell. CI does all this at each push, with the GNU toolchain; this list is for
your own computer, or for the MSVC toolchain, which **nobody has tried**.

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

What you should see: `npm run build` ending with four `built in ...` lines; then
`$ cargo build --release -p decker-cli ...` (the first time 15 to 40 minutes, several GB in
`kit\target`); then `$ ...makensis.exe ...` and finally
`Installer ready: ...\kit\target\installer\decker-0.1.0-setup.exe`.

Then, in order:

1. Double-click the file. SmartScreen: "More info", "Run anyway". The installer shows the
   progress and ends; no question is asked (a WebView2 warning is the only possible one).
2. The Start menu has **decker Write**, **decker Stage**, **decker Talk**, **decker Bibliography**
   and **decker Notations**, each with its own icon. Start each: a window opens.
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

## First test on macOS

CI (`macOS (check, disk image)`) passes the whole check on macOS, makes the disk image, verifies the signatures in it and starts
each app, which must still be there after eight seconds. **Nobody has used them there**: no key was typed, no file
opened, and the pages were not looked at. The image is kept by each run (`decker-installer-macos`, as for
[Windows](building.md#builds-by-a-machine-ci)).

To build it on a Mac: the Xcode command line tools (`xcode-select --install`),
Rust (`rustup`) and Node 22+. In `kit/apps/`: `npm ci`, `npm run installer`. It makes
`kit/target/installer/decker-0.1.0.dmg` for the Mac it runs on. Open it, drag the four apps
to Applications, start each (first time: right-click, Open, as above). For the command
line: `sudo ln -s "/Applications/decker Write.app/Contents/MacOS/decker" /usr/local/bin/decker`,
then `decker --version`. If it fails, send the last 60 lines of the output of
`npm run installer`, `uname -m`, and for an app that does not start, what
`"/Applications/decker Write.app/Contents/MacOS/decker-write"` prints in a terminal.

