# Where things live

Which part holds what while decker runs, what is on the disk, and how each app starts. When you wonder "where is this
kept?", look here.

## While a document is open

```text
 the window      what is drawn: the pictures of the pages, the panels, the zoom       lost without harm
 (a web page)
      |
 the host        which files are open, each under a number; what runs beside them     one for each app that runs
      |
 the session     THE DOCUMENT, the selection, the undo, the revision                  one thread for each open file
      |
 the disk        the file, the recovery copy, the working folder, the settings
```

**The session is the only one that holds the document.** The window has pictures of it and asks for changes. If a window shows
something wrong while the file is right, the fault is above the session; if the file is wrong, it is in the session or below.

| What | Who holds it | Where to look |
|---|---|---|
| The document: its blocks, its layout | `OpenDocument`, field `document` | `decker-session/src/open/mod.rs` |
| The selection and the caret | the same, `selection` | the same |
| Undo and redo | the same, `history` | `decker-session/src/history.rs` |
| The number of the present state | the same, `revision`: one more at each change | `decker-session/src/open/mod.rs` |
| What is saved, and what a crash left | the same, `saving` | `decker-session/src/saving.rs` |
| The notations and the bibliography | the same, `companions` | `decker-session/src/companions.rs` |
| The pages last typeset | the same, `view` | `decker-session/src/view.rs` |
| A presentation: the same things | `OpenPresentation` | `decker-session/src/slides/mod.rs` |
| Which files are open, under which numbers | `Host` | `decker-host/src/host.rs` |
| The macros that run, the assistants, the talk shown | `Host`, one field for each | the same |
| The pages on the screen, what the window was last told | `OpenDocument` of the window | `apps/ui/src/document/open.svelte.ts` |
| Which panel is open, the zoom | the app's own component | `apps/write/src/Editor.svelte`, `apps/stage/src/` |

Paths begin in `kit/crates/` or, for `apps/`, in `kit/`.

Two things have the same name: `OpenDocument` in Rust is the document; `OpenDocument` in TypeScript is what a window knows of it. The
second is rebuilt at any time from what the first says.

## On the disk

| What | Where | Written by |
|---|---|---|
| The document | a `.dkw` or `.dks` file, or a folder | Save |
| The unpacked copy of an open `.dkw` or `.dks` | `open/` in the data folder of decker | `decker-container` |
| The recovery copy | in `kept/` of the data folder of this computer; for a `.dkw` or `.dks`, in its working folder | the session, every 15 s while there is unsaved work |
| Where each document was left: its section, and how far in it | `left/` in the data folder of this computer, never in the document | `decker-host/src/left_at.rs`, at Save and at Close |
| The settings: the libraries, the name that signs, the Python of macros, the documents whose macros are trusted | `settings.toml` | `decker-session/src/settings.rs`, `macros.rs` |
| The words added to the dictionary | `words.txt` | `decker-session/src/spelling.rs` |
| Dictionaries the person added | `dictionaries/` | the person |
| The logs, and whether the debug mode is on | `logs/` | `decker-host/src/diagnosis/` |
| How the apps that run find each other | a small file for each, in `run/` | `decker-mcp/src/link/place.rs` |
| The name that signs, as this app knew it last, the files opened lately, where the panels are | the storage of the web view (`localStorage`), one for each app | `apps/ui/src/settings/`, `panels/panels.ts` |

The **settings folder** holds `settings.toml`, `words.txt`, `dictionaries/` and `logs/`. The **data folder** holds `open/` and `run/`
(on Linux, `run/` is in the folder that the system gives for it, `$XDG_RUNTIME_DIR/decker`, when there is one).

| | Linux | Windows | macOS |
|---|---|---|---|
| Settings | `~/.config/decker` | `%APPDATA%\decker` | `~/Library/Application Support/decker` |
| Data | `~/.local/share/decker` | `%LOCALAPPDATA%\decker` | the same folder |

`DECKER_SETTINGS_FOLDER` names one folder for all of it. Set it before you try something: your own settings and open files are
then out of reach. The browser tests and those of Python do the same.

## How a document is saved

1. The window sends `Save`; the host passes it to the session.
2. The session writes `document.md` and the files beside it, each whole or not at all (`put_whole.rs`): a new file is written beside
   the old one, then takes its name.
   The session notes that this revision is on the disk.
3. For a `.dkw`, the host packs the working folder and replaces the file in the same way (`decker-host/src/files.rs`).
4. The window says "Saved".

If someone else wrote the file meanwhile, it stops before writing and the window asks. All that is promised, each promise with its
test, is in [Files](files.md#what-is-promised).

## How an app starts

There is one program, `decker`. The way it is called says what it is this time:

| Called as | Is |
|---|---|
| `decker write report.dkw` | decker Write, by the word |
| `decker-write report.dkw` | decker Write, by its name |
| `decker report.dkw` | decker Write, by the file |
| `decker export report.dkw --to word` | the command line |

What the menu of each system calls:

| | What the menu starts | Why it is so |
|---|---|---|
| Linux | `decker write`, from a `.desktop` file | the program is on the PATH: nothing else is needed |
| Windows | `decker-write.exe`, another name of the same file | Windows tells apps apart by the file of the program |
| Windows, in a terminal | `decker.exe`, a small program that starts the large one (`deckerw.exe`) and waits | a program with windows cannot write in a terminal |
| macOS | `decker Write.app`, a small program that loads all of decker as a library | a Mac app is a folder; the four share one copy |

From there it is the same road on the three systems:

| | Step | Where |
|---|---|---|
| 1 | Reads how it was called | `decker/src/lib.rs` (`start`), then `decker-mode/src/lib.rs` |
| 2 | Starts the log, and the watch for failures | `decker/src/shell.rs` (`start`) |
| 3 | Makes the host, and connects it to the windows: one command, `call`, and one event, `push` | `decker/src/apps/write.rs` |
| 4 | Lets assistants and the other apps find it | `decker-mcp/src/link/door.rs` |
| 5 | Opens the window on the page of the app, which is inside the program | `decker/src/shell.rs` (`open_windows`) |
| 6 | The page starts, and asks for the file it was started for | `apps/write/src/main.ts`, `App.svelte` |

**Each app is a process of its own.** decker Stage presents with decker Talk by starting the program again with another word
(`decker-mcp/src/link/program.rs`). When one fails, the others go on.

**In a browser**, for development and tests, `decker serve` takes the place of steps 2 to 5: the same page, the same
calls, through a web socket. The page chooses in `apps/write/src/backend.ts`. The addresses are in
[Building](../building.md#running-decker-write-while-working-on-it).

The details, the reasons and what was tried: [The installer](../installer.md#one-program).
