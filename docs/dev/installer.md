# The installer

`npm run installer` (in `kit/apps/`) makes **one installer for decker Write, decker Stage,
decker Talk, decker Library and the `decker` command**, for the platform it runs on, and prints where the
file is: `kit/target/installer/`.

| Platform | Result | Installs to | Status |
|---|---|---|---|
| Linux (Debian, Ubuntu, Mint) | `decker_<version>_<arch>.deb` | `/usr` | built and checked here and by CI |
| Windows 10/11 | `decker-<version>-setup.exe` (NSIS) | `%LOCALAPPDATA%\Programs\decker`, for the person, no administrator | built, installed, used and removed by CI at each push |
| macOS 10.15 or newer | `decker-<version>.dmg` holding four `.app` | Applications, by dragging | built and each app started by CI at each push; never used by a person |

## One program

The four apps and the command line are **one program**, `decker`. How it is started says what it is this time
(`kit/crates/decker-mode`), in this order:

1. a word: `decker write report.dkw`, `decker stage`, `decker talk`, `decker library notations`;
2. the name it is called by: `decker-write` is decker Write;
3. a file alone: `decker report.dkw` opens decker Write, a `.dks` or `.dkl` decker Stage, a `.pdf` decker Talk, a `.bib`
   decker Library;
4. anything else is the command line: `decker export report.dkw --to word`.

Each app is still a process of its own: one that fails takes no other down. An app that opens another (Stage presenting
with Talk, Write opening Library) starts the same program again with another word (`decker-mcp/src/link/program.rs`).

**Why.** What makes a decker program big is what every one of them needs: Typst with its fonts, the citation styles, the
dictionaries. Five programs carried it five times. Release builds, on Linux where nothing else is said:

| | Five programs | One program |
|---|---|---|
| Installed | 641 MB | 144 MB |
| The package to download | 143 MB | 31 MB |
| The installer of Windows | 184 MB (905 MB installed) | 40 MB (197 MB installed) |
| The disk image of macOS | 210 MB | 50 MB (127 MB installed) |
| Memory, Write and Stage open | 779 MB | 737 MB |
| Until the window shows | 0.24 to 0.38 s | 0.22 to 0.44 s |
| `decker --version` | 5 ms | 36 ms |

The command line pays 30 ms at each start: the system loads the libraries of the web view, which the program is linked
with, also for a command that shows nothing. [A decker without the windows](building.md#without-the-windows) does not pay it.

On Windows and macOS, by `kit/installer/measure.mjs` on the machines of CI (23 December 2026; it says what each word
means). Each run of CI prints the lines again (`MEASURE`). The times go from the start of the program to the moment its page
runs: the second of three starts, in brackets the first one on that machine.

| | Windows, five programs | Windows, one program | macOS (Intel), one program |
|---|---|---|---|
| Write | 0.7 s (7.1 s), 76 MB | 0.6 s (12.6 s), 78 MB | 1.2 s (2.9 s), 88 MB |
| Stage | 0.7 s (2.0 s), 73 MB | 0.5 s (2.6 s), 77 MB | 0.9 s (1.1 s), 82 MB |
| Talk | 0.6 s (2.3 s), 68 MB | 0.5 s (2.3 s), 70 MB | 0.7 s (0.8 s), 63 MB |
| Library | 0.6 s (2.1 s), 70 MB | 0.5 s (2.0 s), 70 MB | 0.7 s (0.9 s), 62 MB |
| The four together | 282 MB | 297 MB | 313 MB |
| `decker --version` | 15 ms | 21 ms | 20 ms |

Not to be compared with the memory on Linux above, which is counted another way and with documents open. The five programs
were built for Apple silicon only, so they have no number on that Mac.

**The first start on a new Windows machine** takes 7 to 13 s, and once took more than 30 s in CI. The program is there after
0.05 s; the rest is WebView2 making its first window on that machine, with five programs as with one. The next app, whose
web view also starts from nothing, needs 2 s. The smoke tests wait 90 s for it.

Tauri's own bundler (`tauri build`) is not used. It makes a package for one app; here one program has several entries in the
menu, each with its icon and its identity. A Tauri app is an ordinary program (its pages are inside it, `custom-protocol`),
so `kit/installer/` lays the files out itself.

Nothing is downloaded at install time. What `npm run installer` does:

1. `npm run build` builds the pages of the four apps (`kit/apps/dist/<app>`);
2. `installer/common.mjs` runs `cargo build --release -p decker` with `custom-protocol`, which puts the pages inside (on
   Windows also `decker-terminal`; on macOS `decker-mac`; see below);
3. `linux.mjs`, `windows.mjs` or `macos.mjs` (picked by `installer/build.mjs`) lays out the
   files and makes the package. The scripts are plain Node with no packages; nothing goes
   through a shell, so they run in PowerShell as well as in a Unix terminal.

## What is installed, and where

| | Linux | Windows | macOS |
|---|---|---|---|
| The program | `/usr/bin/decker` | `deckerw.exe` in the install folder | `libdecker_mac.dylib` in `decker Write.app` (see below) |
| The apps | links `/usr/bin/decker-write`, `-stage`, `-talk`, `-library`; menu entries `/usr/share/applications/decker-<app>.desktop` that start `decker <app>`; icons in `hicolor` | Start menu: one entry per app, two for Library, that start `decker-<app>.exe`, other names of the same file (`.ico` files beside it) | `decker Write.app`... |
| `decker` in a terminal | the program, on the PATH | `decker.exe`, a small one that hands over to the program; the installer adds the folder to the person's PATH | inside Write: `decker Write.app/Contents/MacOS/decker`; not on the PATH (see below) |
| Python package for macros | `/usr/lib/decker/python/decker_kit` | `python\decker_kit` in the install folder | `Contents/Resources/python/decker_kit` in each app (0.5 MB) |
| Fonts, Typst packages, dictionaries | in the program: no files | same | same |
| Licenses and notices (`LICENSE-MIT`, `LICENSE-APACHE`, `third-party.md`, `THIRD-PARTY-NOTICES.txt` written by `third-party-notices.mjs`) | `/usr/share/doc/decker/` | install folder | on the disk image |
| Uninstaller | `apt remove decker` | "Apps & features", or `uninstall.exe` | drag the apps to the Trash |

The uninstallers remove everything the installer put and nothing else: the person's
settings (`~/.config/decker`, `%APPDATA%\decker`, `~/Library/Application Support/decker`)
and documents stay.

**Several apps for the system.** One program would be one button in the taskbar. On Linux each app says who it is when it
starts (`kit/crates/decker/src/identity.rs`), and its entry in the menu says the same (`StartupWMClass=decker-write`). On
macOS its bundle says it. Windows goes by the file of the program, for the taskbar and for "Open with" (tried on Windows:
of two apps in one file, the list shows one). So the installer gives the one file a name for each app, `decker-write.exe`...
(hard links: five names, one file on the disk, no administrator needed; Explorer counts each name when it adds up the folder).

**Two programs on Windows, one small.** Windows makes a program either one with a console or one with windows. With a
console, a black window would flash each time an app is started from the Start menu; with windows, a terminal does not wait
for its commands, nor get their exit code, nor show what they write. So `deckerw.exe` is everything and has windows, and
`decker.exe` (`kit/crates/decker-terminal`, less than 1 MB), which has a console, starts it with the same words, shows what
it writes, waits, and ends with its exit code. When a script or an assistant ends `decker.exe`, the command ends too
(`kit/installer/verify-terminal.ps1`, run by CI).

**A library on macOS.** A Mac app is one folder that a person drags where they like, and macOS takes its name, its icon and
its files from the folder of the program that runs. So each `.app` has a small program of its own
(`kit/crates/decker-mac/launcher.c`), which loads all of decker as one library, kept in `decker Write.app`. It looks for
decker Write beside its own app, then in `/Applications` and `~/Applications`; an app that does not find it says what to do.
What was tried on Apple's machines:

| How four apps share one copy | The system sees the right app | The signature |
|---|---|---|
| A small program that loads a library | yes, and its files reach it | valid |
| A small program that becomes the shared program (`execv`) | no: the app that holds it | valid |
| The same, by a link inside the bundle | yes | refused: a link may not leave its bundle |
| A link as the program of the bundle | | refused |

The library exports one function, the one place where decker lifts its rule against `unsafe` code
(`kit/crates/decker-mac/src/lib.rs`). To sign for distribution, sign the library and the four bundles with **one**
developer identity: the hardened runtime loads a library only from the same team.

**Opening a document from the file manager.** A document is a `.dkw` file and a
presentation a `.dks` file, and a folder still works, so:

- Linux: the package installs `/usr/share/mime/packages/decker.xml` (types
  `application/vnd.decker.write` for `*.dkw` and `application/vnd.decker.stage` for `*.dks`);
  Write's menu entry opens the first, Stage's and Talk's the second, and all three list
  `inode/directory`, so "Open With" offers them for folders (none is the default).
  `verify-linux.sh` checks the types and the entries.
- Windows: `.dkw` opens in Write and `.dks` in Stage on double-click (ProgIDs under `HKCU\Software\Classes`, no
  administrator). Offered under "Open with" only: Talk for `.dks`, Stage for `.dkl`, Library for `.bib` and `.toml`. Two
  folder entries, "Open folder with decker Write" and "... Stage"; none for Talk, since a folder cannot be told as a
  presentation.
- macOS: `Info.plist` declares the document types and the exported types (`org.decker.write-document`,
  `org.decker.stage-presentation`). macOS hands a double-clicked file over in a message to the app, at its start or
  while it runs (`kit/crates/decker/src/handed.rs`): the first file takes the window when it shows nothing yet, each other
  one starts the app once more, as on the other systems. `verify-macos.sh` tries it with `open`, which sends what a
  double-click does.

**decker Library has two entries.** It shows a bibliography or notations, by the word it is started with. "decker Bibliography" and
"decker Notations" in the menu start it with `bibliography` and `notations`, each with its icon. It runs once whoever
starts it ([why and how](architecture/managers.md#one-window-for-a-file)). On a Mac it is one bundle, since a bundle has
one icon and no arguments; its first window offers the two.

**`.bib` files are not taken over.** Another program (JabRef, a text editor) opens them, and must go on.

- Windows: a ProgID of decker is listed under `OpenWithProgids` of `.bib`, `.toml` and `.dkl`, and the default value of the
  ending is never written. The uninstaller removes its own keys and leaves what others wrote there.
- macOS: the bundle opens `bib` and `toml` with the rank `Alternate`. decker Library handles the Apple event that brings
  the file (`run_opening` in `kit/crates/decker/src/shell.rs`), and `verify-macos.sh` tries it.
- Linux: the entries name no type for them. Where no program is set for a type, GNOME takes the first entry that names it
  (tried with `gio mime`: an entry that names `text/x-bibtex` takes the file from the text editor), and there is no way to
  say "only offered". The entry has `%f`, so it is in the full list of "Open with". `verify-linux.sh` checks that no
  entry names these types.

The apps need Rust 1.89 (the file lock is `File::try_lock` of the standard library).

**How the apps find the resources.** One list, `INSTALLED_LAYOUTS` in
`kit/crates/decker-host/src/macros/python.rs`, names where each platform keeps the Python
package relative to the running program (`python`, `../lib/decker/python`,
`../Resources/python`); a test there checks each layout.

**Version.** One number, `version` under `[workspace.package]` in `kit/Cargo.toml`. `tauri.conf.json` has no version (Tauri then takes the one of the Cargo package, which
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
three). Apple silicon needs a signature of some kind: the script gives each app an "ad hoc" one.

## How a release is made

**There has been none yet.** The version is 0.1.0 and the installers are taken from CI by whoever has access to the repository. This is
what a release would be with what exists today, then what is missing for one that anybody can download.

1. **The version**:
   - `version` under `[workspace.package]` in `kit/Cargo.toml`: the program, the installers and the four apps take it from there;
     `kit/Cargo.lock` follows by itself at the next `cargo build`;
   - `version` in `kit/python/pyproject.toml` and `__version__` in `kit/python/decker_kit/_version.py`, for the Python package. Keep them equal
     to the first: the package tells people to install the version of their program;
   - the names of files in this page and in the manual ([Install](../manual/src/install.md)).

   The `version` of the `package.json` files is read by nothing.
2. **The check**, on your computer: `node kit/check.mjs`. Then commit and push to `rebuild`.
3. **CI, started by hand with the extras**, so that it also checks with Microsoft's toolchain:
   `gh workflow run kit.yml --ref rebuild -f extras=true`
   ([Builds by a machine](building.md#builds-by-a-machine-ci)). Every job must be green: they check, build the three installers,
   start the apps from them and, on Windows and Linux, drive them.
4. **The installers** are kept by that run for 90 days: `decker-installer-windows`, `-linux` and `-macos`. Download the three from the
   *same* run, so that they are the same code: `gh run download <run id> -R gbegou/decker -n decker-installer-windows`...
5. **A person tries them**, on Windows at least: install, open a document made by the version before, type, save, export a PDF, present a
   talk with a second screen. CI does not see an ugly page, and on macOS nobody has done it at all.
6. **A tag** on that commit, `git tag v0.2.0` then `git push origin v0.2.0`, to find it again. Keep a set of files of this version for the tests
   of later ones (`old_files.rs`, in [the kinds of test](building.md#what-the-tests-cover)) if a format changed.
7. **The files**, given to people as you like: a page of GitHub's Releases takes them by hand.

**decker's own Python.** No installer has it inside, and there is nothing to publish for it: decker downloads it from the releases of
python-build-standalone when the person asks. To carry a smaller one, build with `DECKER_PACKAGE_PYTHON=carry npm run installer`
(`kit/installer/python.mjs`): the size without and with it is printed. With `offer` and `DECKER_PYTHON_URL`, decker fetches that smaller file from a
release of yours: attach the file from `kit/target/installer/python` to the release first. See [Python](architecture/python.md#deckers-own).

On macOS, once decker is signed: Apple's notarisation looks inside zip files, so an installer that carries this Python needs each program and
library in it (`bin/python3`, the `.so` files) signed with the same certificate, a hardened runtime and a timestamp, before it is zipped. A program with the
hardened runtime loads only libraries of its own team, so to use packages from outside it also needs the entitlement
`com.apple.security.cs.disable-library-validation`. A file that decker fetches itself carries no quarantine mark, and the builds have an ad
hoc signature, which Apple silicon asks for. None of this has been tried.

**What does not exist**, and is in the [roadmap](roadmap.md):

- **Signing.** Without it, Windows and macOS warn whoever downloads the installer ([below](#what-is-installed-and-where), "Not signed").
  It needs a certificate for Windows and an Apple developer account, both paid and in a person's name.
- **A job of CI for releases** that starts from a tag, writes checksums and publishes the page.
- **The Python package on PyPI**, and decker in winget, Homebrew, Flathub or conda-forge.
- **A list of changes** for the people who use it.
- **Telling the person that a new version exists**: decker asks nothing of the network.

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

CI runs it with `--install` at each push. Not run: a real desktop (the menu entry shown by a shell, the icon in a dock),
another Debian release.

## First test on Windows

Written for someone running it for the first time, from an **Anaconda PowerShell prompt**. Nothing needs a Unix shell. CI
does all this at each push, with the GNU toolchain; this list is for your own computer, where **nobody has tried it**.
With Microsoft's toolchain (MSVC), CI runs the checks when it is started by hand with `extras` (they passed on 23 December 2026) and
does not make the installer.

There are two ways to have a compiler on Windows; either works, do not mix them:

- **Without administrator rights (the owner's setup)**: the conda environment and Rust's **GNU** toolchain,
  [step by step in "Building and testing"](building.md#windows-step-by-step). Nothing of the list below is then needed but
  WebView2 (5).
- **With Visual Studio**: the list below, and the MSVC toolchain.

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
   The conda environment has it from conda-forge: that is the one CI uses.)
5. **WebView2** runtime: present on Windows 11 and updated Windows 10. Check with
   `reg query "HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" /v pv`.
   If missing: https://developer.microsoft.com/microsoft-edge/webview2/ (Evergreen).
6. **Git**, to get the code. Python is only needed to run macros, not to build.

Pitfalls of conda on Windows:

- **PATH shadowing.** An activated conda environment puts its own folders first on `PATH`.
  If it contains MSYS2 tools (`m2-base`, `m2w64-*`, or the base of some Anaconda
  distributions), `link.exe` can be GNU's `link` (it makes a hard link), not Microsoft's, and
  Cargo fails with "link: extra operand ...". Check with `where.exe link` (in PowerShell `where` alone is another command): the first line must
  be in `...\MSVC\...\bin\Hostx64\x64\`. If not, run the build from the
  **"x64 Native Tools Command Prompt for VS"**, or in a prompt where you ran `conda deactivate`
  (the build needs no Python), or remove the msys2 packages from the environment.
  Conda's compilers (`vs2022_win-64` and the like) are not needed and best not installed.
- **`npm` from conda or from nodejs.org**: either works; do not mix (`where.exe npm` should show
  one). Run `npm ci` in a prompt where `node -v` says 22+.
- **Long paths.** `npm ci` and Cargo make deep folders. Clone to a short path (`C:\src\decker`),
  and if you see "path too long", enable long paths:
  `git config --system core.longpaths true` and, as administrator,
  `reg add HKLM\SYSTEM\CurrentControlSet\Control\FileSystem /v LongPathsEnabled /t REG_DWORD /d 1 /f`.
- **Macros** use your Python: the apps look for it in this order: the setting in Macros;
  `DECKER_PYTHON`; `.venv` in the document; **the conda environment the app was started from**
  (`CONDA_PREFIX`, `CONDA_PYTHON_EXE`, set in an Anaconda prompt); `python.exe`/`python3` on the `PATH`;
  `py -3`. An app started from the Start menu knows no conda environment, so either start it
  from the Anaconda prompt (`decker write`, since the install folder is on the PATH) or choose
  the interpreter once in Macros, Python interpreter (for instance `C:\Users\you\anaconda3\python.exe`).

**Line ends.** Git for Windows checks text files out with Windows line ends unless the
repository says otherwise; `kit/.gitattributes` says otherwise (some files are built into
the programs as they are, and a LaTeX export then had `\r` in its title block). A clone made
before that file existed (22 December) keeps the old line ends: renew it once, in the
repository, with `git rm -r -q --cached kit` then `git reset -q --hard` (this drops changes
you made yourself in `kit/`). `cargo test -p decker-layout` says when a checkout still has
them.

The steps, in the repository:

```powershell
cd kit\apps
```

```powershell
npm ci
```

```powershell
npm run installer
```

What you should see: `npm run build` ending with four `built in ...` lines; then
`$ cargo build --release -p decker ...` (the first time 15 to 40 minutes, several GB in
`kit\target`); then `$ ...makensis.exe ...` and finally
`Installer ready: ...\kit\target\installer\decker-0.1.0-setup.exe`.

**An earlier version with five programs** (`decker-write.exe`, before 24 December 2026): uninstall it first, once. The
installer removes its programs, not its two old lines under "Open with".

Then, in order:

1. Double-click the file. SmartScreen: "More info", "Run anyway". The installer shows the
   progress and ends; no question is asked (a WebView2 warning is the only possible one).
2. The Start menu has **decker Write**, **decker Stage**, **decker Talk**, **decker Bibliography**
   and **decker Notations**, each with its own icon. Start each: a window opens, with its own button in the taskbar.
3. In a **new** terminal: `decker --version` prints `decker 0.1.0`.
4. Make a document: `decker --help`; in Write, File, New (or open a folder that holds
   `document.md`), type, save. In Stage open a folder with `presentation.toml`, then in Talk.
5. Right-click a folder in Explorer: "Open folder with decker Write" opens it. Right-click a `.bib` file, "Open with":
   decker Library is offered.
6. Macros: in Write, the Macros panel shows the Python it found (version) or says why not.
7. Uninstall: Settings, Apps, decker, Uninstall (or `& "$env:LOCALAPPDATA\Programs\decker\uninstall.exe"`).
   Check that the folder is gone, the Start entries are gone, `decker` is no longer found in
   a new terminal, and the folder `$env:APPDATA\decker` (your settings) is still there.

**If a step fails**, send back: the step number; for steps before the installer exists, the
**last 60 lines of the output** of `npm run installer`, plus `node -v`, `rustc -V`,
`where.exe link`, `where.exe makensis`, `conda info` and `$env:Path`; for the installer itself, a screenshot of the page where it fails; for an app that does not start,
start it from a terminal (`& "$env:LOCALAPPDATA\Programs\decker\decker.exe" write`) and send
what it prints, and the Windows Event Viewer entry "Application Error" if there is one.

## First test on macOS

CI (`macOS (check, disk image)`) passes the whole check on macOS, makes the disk image, and runs `kit/installer/verify-macos.sh` on it: the signatures, each app started, files opened as
the Finder does. **Nobody has used them there**: no key was typed and the pages were not looked at. The image is kept by each run (`decker-installer-macos`, as for
[Windows](building.md#builds-by-a-machine-ci)).

To build it on a Mac: the Xcode command line tools (`xcode-select --install`),
Rust (`rustup`) and Node 22+. In `kit/apps/`: `npm ci`, `npm run installer`. It makes
`kit/target/installer/decker-0.1.0.dmg` for the Mac it runs on. Open it, drag the four apps
to Applications, start each (first time: right-click, Open, as above). For the command
line: `sudo ln -s "/Applications/decker Write.app/Contents/MacOS/decker" /usr/local/bin/decker`,
then `decker --version`. If it fails, send the last 60 lines of the output of
`npm run installer`, `uname -m`, and for an app that does not start, what
`"/Applications/decker Write.app/Contents/MacOS/decker-write"` prints in a terminal.

