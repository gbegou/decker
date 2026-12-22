# Install

One installer brings the three apps and the `decker` command. There is no public download page
yet: ask the person who gave you decker for the file, or [build it](#building-it-yourself).

| Computer | File | What was tried |
|---|---|---|
| Windows 10 or 11 | `decker-<version>-setup.exe` | installed, used and removed by an automatic test at each change |
| Linux: Debian, Ubuntu, Mint | `decker_<version>_amd64.deb` | the same |
| macOS 10.15 or newer | `decker-<version>.dmg` | **written, never tried on a Mac** |

## Windows

Double-click the file. The installer asks nothing and needs no administrator.

decker is not signed yet, so Windows may say "Windows protected your PC". Click **More info**, then
**Run anyway**.

The Start menu then has decker Write, decker Stage and decker Talk. A double-click on a `.dkw` file
opens Write, on a `.dks` file Stage.

To remove decker: Settings, Apps, decker, Uninstall. Your documents and your settings stay.

## Linux

```text
sudo apt install ./decker_0.1.0_amd64.deb
```

The apps are then in your menu. Remove them with `sudo apt remove decker`.

## macOS

Open the `.dmg` and drag the three apps to Applications. The first time, right-click each app and
choose **Open**: macOS refuses apps that are not signed when you double-click them.

A double-click on a decker file does not open it yet on a Mac. Use **File, Open…** in the app.

## Is it all there?

In a terminal opened after the installation:

```text
decker doctor
```

Each line starts with `[ok]` or `[missing]` and says what the thing is for: the programs, the
dictionaries, the fonts, Python for macros. Python (3.10 or newer) is needed only for
[macros](macros.md).

## Building it yourself

You need Rust, Node 22 or newer and, on Windows, NSIS. In the folder `kit/apps` of the source code:

```text
npm ci
npm run installer
```

The file is in `kit/target/installer/`. The first build takes half an hour or so, and about 12 GB
of disk. The developer page `docs/dev/installer.md` has the details for each system.
