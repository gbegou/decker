# Trials: the windows for a tester who has only a shell

A trial shows where somebody who has read the manual, and not the source, gets stuck. An agent makes a good tester:
it says what it expected, and it can start again without remembering. But it has a shell and no screen. `kit/apps/trial/`
gives it one: it asks for pictures of the real windows, and it clicks, types and drags.

## Start one

In `kit/apps/`, after `cargo build -p decker` and `npm ci`:

```sh
npm run trial -- /tmp/trial-1
/tmp/trial-1/do help
/tmp/trial-1/do open write --folder /tmp/trial-1/files
/tmp/trial-1/do click "New document"
```

On Windows, write `node trial/trial.mjs in <folder> help` for `do help`, and so on.

`do` is the only thing the tester needs. `do help` lists every verb, in the words of somebody at a screen, so give the tester
three things: the task, the manual (`docs/manual/src/`) and the path of `do`. Tell them not to read the rest of the repository.

| Variable | |
|---|---|
| `DECKER` | the program, by default `kit/target/debug/decker` |
| `DECKER_CHROMIUM` | the browser, by default the one Playwright installed |
| `DECKER_TRIAL_PAGES` | a folder that keeps the built pages. Without it, each trial builds its own (some seconds for each app). Empty it after a change to an app |

Several trials can run at once, each in its folder. A trial ends with `do stop`, or by itself after three hours without a verb.

## What a verb may do

**A verb never does or tells what a person could not do or see.** None takes a selector, reads the document, or calls the program.
When a tester is stuck, that is the finding; a way around it would hide it. So:

- `read` gives the words that show, not those that are scrolled away, hidden, or under a box. An icon is
  "an icon without words" until the pointer is on it. The pages and the slides are pictures, and `read` says nothing of them: the
  tester looks at the picture.
- `click WORDS` refuses when the words show in several places, and lists them.
- What is grey is refused, with that reason.
- `click` accepts the name of an icon, which a person learns from its tooltip.

Keep to this when you add a verb: put it in `HANDS` or `EYES` in `verbs.mjs`, and a line in `help.mjs`.

## The record

`index.html` in the folder of the trial shows each action with the window before and after it, a ring where the hand was, and what the
tester was told. Open it at any time, and use the arrow keys. `do note` and `do fault` put a remark in it, with a picture of the
window. Errors of the page are there too, marked as not shown to the tester; what the program said is in `program-<name>.log`.

The pictures hold whatever was in the windows. Do not put a trial made with somebody's own document in the repository.

## How it works

| File | |
|---|---|
| `trial.mjs` | the command: starts the server, writes `do`, sends it each verb |
| `server.mjs` | holds the windows between two calls, and does one verb at a time |
| `desktop.mjs` | the people and their windows: each person has a `decker serve`, settings, files and a browser |
| `verbs.mjs`, `help.mjs` | what a tester can do |
| `seen.mjs`, `eyes.mjs` | what shows in a window, and when it is still |
| `log.mjs` | the record |

The windows are the built pages of the apps in Chromium, on the real program with real files, as in the
[browser tests](building.md#the-kinds-of-test). Two people sharing a document are two programs that have only the shared folder in common.

## What is not there

What the system draws in the installed app has no picture here:

- **The boxes for files** become a question: the answer says which files the box asks for, and `choose` answers with one path. A box that takes several
  files takes one.
- **Lists and the box of colors** are told in words, and `pick` chooses in them.
- **The question before a window closes** is the browser's, not decker's own box with "Save".
- Two screens: decker Talk does not see a projector, and shows the audience's window when it is asked for.
- Links, and files that open in another program, are told and not opened. Nothing of a trial reaches the network.

Try these in the installed app, by hand or with its [smoke tests](installer.md).
