# Install

One installer gives you all four apps and the `decker` command. There's no public download page yet, so ask
whoever gave you decker for the file, or [build it yourself](#building-it-yourself).

| Computer | File | How well it's tested |
|---|---|---|
| Windows 10 or 11 | `decker-<version>-setup.exe` | an automatic test installs, uses and removes it after every change |
| Linux: Debian, Ubuntu, Mint | `decker_<version>_amd64.deb` | the same |
| macOS 10.15 or newer | `decker-<version>.dmg` | an automatic test builds it and starts the apps, but **nobody has used it yet** |

## Windows

Double-click the file. The installer asks no questions, and you don't need administrator rights.

decker isn't signed yet, so Windows may say "Windows protected your PC". Click **More info**, then
**Run anyway**.

You'll then find decker Write, decker Stage, decker Talk, decker Bibliography and decker Notations in the Start
menu. (The last two are both decker Library.) Double-clicking a `.dkw` file opens it in Write, and a `.dks` file in
Stage. Your `.bib` files still open in the program you use now; to open one in decker Library, right-click it and
look under "Open with".

When you install a newer version, close decker first.

To remove decker, go to Settings, Apps, decker, Uninstall. Your documents and settings stay.

## Linux

```text
sudo apt install ./decker_0.1.0_amd64.deb
```

The apps are then in your menu. To remove them, run `sudo apt remove decker`.

## macOS

Open the `.dmg` and drag all four apps to Applications. Don't leave out decker Write: the other three use parts
stored in it.

The first time you open each app, right-click it and choose **Open**. If you double-click, macOS refuses to start it
because it isn't signed.

Double-clicking a `.dkw` file opens it in Write, and a `.dks` file in Stage. To present a `.dks` file, right-click it
and choose **Open With**, **decker Talk**.

## Is it all there?

Open a new terminal after installing and type:

```text
decker doctor
```

It checks the program, the dictionaries, the fonts and Python. Each line starts with `[ok]` or `[missing]` and says
what that part is for. You only need Python (3.10 or newer) for [macros](macros.md).

## Building it yourself

You need Rust, Node 22 or newer and, on Windows, a C compiler and NSIS. `docs/dev/building.md` explains how to get
them without administrator rights. Then, in the source code's `kit/apps` folder:

```text
npm ci
npm run installer
```

You'll find the installer in `kit/target/installer/`. The first build takes around half an hour and about 12 GB
of disk space. For details on each system, see the developer page `docs/dev/installer.md`.
