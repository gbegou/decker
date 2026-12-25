# Finding a problem from afar

The person who meets a problem is rarely the one who can mend it, and often on another
computer. This page says what to send, how to read it, and how to make decker say more.

## Something went wrong: what to send

1. If decker still answers: **Help, Record problem**, make the problem happen again, press
   **Stop and save** in the status bar, and send the file it writes.
2. If it does not happen again, or once was enough: **Help, Save diagnostics…**, and send
   that file (or **Copy diagnostics**, and paste).
3. If the app does not start: `decker diagnose -o problem.zip` in a terminal, and send that file.

No text of the document is in any of them, nor your name; the names of your files are. In the
windows without menus the same four commands are on the start screen, and with F1 in decker Talk
and in the managers. After a failure decker says so at its next start and offers the same.

## What is in the diagnostics, and what is not

One text, the same for the four apps and for `decker diagnose`, made by
`kit/crates/decker-host/src/diagnosis/report.rs`. Its sections:

| Section | What it tells |
|---|---|
| Program | version, commit, Typst, toolchain (`gnu` or `msvc`), how it was started, debug mode, where the logs are |
| Computer | system, language, keyboard layout, web view and its version, screens with their scales, windows |
| Installation | what `decker doctor` says: programs, web view, folders, dictionaries, fonts, file kinds, Python |
| Settings | those decker keeps |
| Open document *n* | its shape: kinds of blocks and how many, lengths, pages, problems by kind, container, lock |
| Window | who has the keyboard; keys seen, typed, handled by nobody; calls and their times; the selection and the caret; what was refused last |
| Calls of the windows, Typesetting | how many, how many refused, mean and longest times |
| Last problems | the last 40 errors and warnings of this run |
| Reports of failures | the files of the last panics, and the last one whole |
| End of … | the end of the log |

The zip adds the logs, the last three reports and, after a recording, its own log. The pictures of
the windows that a recording takes show the document: they go in only when the person chooses
**Save with screenshots…**.

Never in it: the text of a document, the letters typed, the content of a file, a password or the key
of a shared folder, the person's name. The home folder is written `~`. How this is held:

- every line passes `private.rs`: the home folder and the name of the account are replaced;
- sentences that may quote the document (an error of Typst, a panic) have what is between quotes
  replaced by its length: `label "…(8)" is used twice`;
- messages are logged by their shape (`ui/src/diagnosis/shape.ts`): `Input {session: 1, input: Type
  text(1)}`. A text of 8 characters or more also has a mark, `text(20)#1706`: the same text has the
  same mark in one window, another in the next;
- a letter typed is `a letter (Key…)`; a shortcut is written whole;
- tests type a secret word and look for it everywhere (`ui/e2e/diagnosis.mjs`,
  `decker/tests/diagnose.rs`).

decker sends nothing by itself: there is no network access in any of this.

## The logs

In the folder `logs` of decker's settings folder (`%APPDATA%\decker\logs` on Windows,
`~/.config/decker/logs` on Linux, `~/Library/Application Support/decker/logs` on macOS):

| File | What | At most |
|---|---|---|
| `decker.log` | what goes wrong, the main events (opened, saved, closed) | 2 MB, and the one before (`decker.old.log`) |
| `decker-debug.log` | everything, in debug mode | 20 MB, and the one before |
| `recording.log` | everything, during the last recording | 20 MB, and the one before |
| `crash-….txt` | a panic: where, the calls that led there | the last 10 |
| `running/` | a small file held by each app that runs | |

A line:

```text
2026-12-22T20:41:29.594Z DEBUG write#2b70 s1 session::worker: document shown: revision 8, 11.5 ms
time (UTC)               level program#run who module         message
```

`write#2b70` is one run of decker Write; `who` is a session (`s1`), a window (`main`,
`panel-notations-1`, `audience`) or a thread. The four apps write in the same files. The lines of a
window have the module `window::…` and their own time, but come together a few times a second, so
they stand a little lower than their time says. The diagnostics put the end of the log in order; for a
whole file, `sort decker-debug.log`.

## The debug mode

Three ways to switch it on:

- **Help, Debug mode**: stays on, for the four apps, until switched off. The status bar says so,
  with the path of the log.
- `--debug`, for one run: `decker write --debug report.dkw`, `decker --debug typeset report.dkw`.
- `DECKER_DEBUG=1`, for all that is started with it. `DECKER_DEBUG=0` keeps it off whatever was chosen.
  `DECKER_DEBUG=text` lets **the text of the document** in the log: only for a document of your own.

Then in the log: each call and its answer, on both sides, with the time it took; each event; each key
and what came of it; focus, selection, windows, screens; typesetting stage by stage; what is
done with the file (lock, unpacking, saving); the pipe between Stage and Talk. **F8** shows a panel with
what has the keyboard, the caret, the last keys and calls, and the frames drawn. **Help, Web
inspector** opens the developer tools, in the windows made since the debug mode is on: switch it on,
then start decker again. (Not in the macOS apps.)

## Reading a log

Start from the end of the chain and go back.

**"I type and nothing appears."** Look at one key:

```text
window::keys: a letter (Key…) in textarea.field, keyboard in textarea.field: typed
window::keys: input insertText, 1 characters in textarea.field
window::calls: #7 Input {session: 1, input: Type text(1)}
host::diagnosis::watch: call Input s1: Done in 0.0 ms
typeset::engine: typst: typeset in 11.4 ms
host::diagnosis::watch: event Delta: revision 8, 1 of 1 pages changed, 0 problems
window::pushes: s1 Delta (34 kB)
```

In a document of more than three pages a key is shown by `event Echo` and `s1 Echo`, from
`session::worker: echo shown: revision 8, 1 patches, 14.2 ms`; the `Delta` comes when the typing stops,
after `session::typesetting: typeset whole, apart: 310.0 ms`.

The first line that is missing is where it stops. No `keys` line at all: the page has not the keyboard
(look for `window main: lost the keyboard`, `the keyboard left …`). `nobody handled it`: the key came
to a place that does nothing with it; `in …` says which. `composing` for ever: an input method.
No `calls` line after `typed`: the field was read-only or composing. A `Delta` and no new page: the
window's side.

**It is slow.** `was slow` in `decker.log` (calls over 1 s); "from an edit to its page" in the
diagnostics; `typst: typeset in` for Typst's share (`laid out 2 times`: the numbers changed). What
is expected, and how to measure it: [speed](speed.md).

**It stopped.** `did not end properly` at the start of the next run; `crash-….txt`; then the last lines
of that run (`grep write#2b70`). A run that ends with neither `ended` nor a panic was ended from outside.

**It hangs.** `has not answered after 10 s` names the call. In debug mode, a call that `starts` and
never ends is the one.

**In CI**, the smoke tests run in debug mode and every run keeps its zip: artifacts
`diagnostics-windows` and `diagnostics-linux` of the run (`gh run download <run id> -n
diagnostics-windows`). The output of the tests shows the facts too, and the end of the log when a test
fails.

## `decker doctor`

Checks an installation, one line for each thing, and fails when something decker cannot do without is
broken. CI runs it on both installers.

It also counts the documents whose unsaved work is kept, after a crash or a computer switched off, and lists them: open
one, and decker offers its work. The diagnostics file has the count and the folders, not the names.

## Adding to the log

In Rust, any crate: `log::debug!("unpacked {count} files in {ms:.1} ms")` (add `log.workspace =
true` to its `Cargo.toml`). The module, the session and the time are added. The levels:

| Level | For | Written |
|---|---|---|
| `error`, `warn` | something failed, or is not as it should be; also in "Last problems" | always |
| `info` | a main event, a few a minute at most | always |
| `debug` | a thing done, with its time | in debug mode |
| `trace` | many times a second | in debug mode |

In a window: `note("Debug", "keys", …)` or `report("open", …)` from `ui/src/diagnosis/lines.ts`; an
error thrown, a rejected promise and `console.error` are there by themselves.

Never the text of the document: say how many, how long, which kind. A sentence made elsewhere (an
error) goes through `diagnosis::sentence`. Off, a `debug!` costs the reading of one number: its
arguments are not worked out.

A fact for the diagnostics: a line in `facts.rs` (the computer), `shape.rs` (the document),
`doctor.rs` (the installation) or `ui/src/diagnosis/page.ts` (the window).
