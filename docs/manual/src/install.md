# Install

One installer brings the four apps and the `decker` command. There is no public download page
yet: ask the person who gave you decker for the file, or [build it](#building-it-yourself).

| Computer | File | What was tried |
|---|---|---|
| Windows 10 or 11 | `decker-<version>-setup.exe` | installed, used and removed by an automatic test at each change |
| Linux: Debian, Ubuntu, Mint | `decker_<version>_amd64.deb` | the same |
| macOS 10.15 or newer | `decker-<version>.dmg` | made and started by an automatic test, **never used by a person** |

## Windows

Double-click the file. The installer asks nothing and needs no administrator.

decker is not signed yet, so Windows may say "Windows protected your PC". Click **More info**, then
**Run anyway**.

The Start menu then has decker Write, decker Stage, decker Talk, decker Bibliography and decker Notations (the last
two are the windows of decker Library). A double-click on a `.dkw` file opens Write, on a `.dks` file Stage. Your
`.bib` files keep the program they have; decker Library is under "Open with". Close decker before you install a new
version.

To remove decker: Settings, Apps, decker, Uninstall. Your documents and your settings stay.

## Linux

```text
sudo apt install ./decker_0.1.0_amd64.deb
```

The apps are then in your menu. Remove them with `sudo apt remove decker`.

## macOS

Open the `.dmg` and drag the four apps to Applications. The others need decker Write there, which holds the parts
they share. The first time, right-click each app and
choose **Open**: macOS refuses apps that are not signed when you double-click them.

A double-click on a `.dkw` file opens Write, on a `.dks` file Stage. To present a `.dks` file, click it with the right
button, then **Open With**, **decker Talk**.

## Is it all there?

In a terminal opened after the installation:

```text
decker doctor
```

Each line starts with `[ok]` or `[missing]` and says what the thing is for: the program, the
dictionaries, the fonts, Python. Python (3.10 or newer) is needed only for
[macros](macros.md).

## Building it yourself

You need Rust, Node 22 or newer and, on Windows, a C compiler and NSIS: `docs/dev/building.md` says how to get them
without administrator rights. In the folder `kit/apps` of the source code:

```text
npm ci
npm run installer
```

The file is in `kit/target/installer/`. The first build takes half an hour or so, and about 12 GB
of disk. The developer page `docs/dev/installer.md` has the details for each system.
