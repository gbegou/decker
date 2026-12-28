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

`do` is the only tool the tester needs, and `do help` lists every verb in the words of somebody at a screen. What to tell
them is [below](#what-a-tester-is-given).

| Variable | |
|---|---|
| `DECKER` | the program, by default `kit/target/debug/decker` |
| `DECKER_CHROMIUM` | the browser, by default the one Playwright installed |
| `DECKER_TRIAL_PAGES` | a folder that keeps the built pages. Without it, each trial builds its own (some seconds for each app). Empty it after a change to an app |

Several trials can run at once, each in its folder. A trial ends with `do stop`, or by itself after three hours without a verb.

## What a tester is given

Copy this brief and replace what is in `<…>`. Give nothing else: a hint about where a command is would hide what you want to
learn. Take out the last section if the task has no files of somebody.

```markdown
You are trying decker for the first time: an app for documents (decker Write), slides (decker Stage and decker Talk) and
bibliographies (decker Library). You are <who: an engineer, a teacher…>, and you have only its manual and its windows.

## Your task

<One paragraph: what to make, for whom, and when it is done. Example: write a two-page report for your manager on the
pump test, with a figure, a table, a citation and a formula, and export it as a PDF and as a Word file.>

## What you have

- The manual: <repository>/docs/manual/src/. Start with index.md. Read what you need, when you need it.
- The windows: <folder>/do. Run `<folder>/do help` first. Every verb is something a person could do or see, and most
  answer with the path of a picture. Look at the picture: the text of a page or a slide is only there.
- Your own files, if you need any, go in <folder>/files.

Don't read anything else in the repository: not its code, its tests, or the notes for developers. Don't write
the app's files by hand, and don't look in them to know what happened. If you can't do something in the windows, that is
the most useful thing you can tell us.

## While you work

- Before you do something new, say to yourself what you expect. When the window does something else, write it at once:
  `<folder>/do fault "expected …, got …"`. It keeps a picture of the window.
- `<folder>/do note "…"` for anything that isn't wrong but made you stop: a word you had to look up, a page of the manual you
  couldn't find, a step that felt long.
- If you're stuck, look in the manual, then try two other ways. After that write a fault, and go on with
  the rest of the task.
- When you think you're done, open what you made as its reader would, and look at every page or slide.
- Finish with `<folder>/do stop`.

## Your report

Give it as your answer, not as a file, in this order:

1. Whether you finished the task, and what is missing. Say what you checked, and what you didn't.
2. The faults, worst first. For each: what you did, what you expected, what happened, whether it happens again when you
   repeat it, and the path of its picture. A fault is worst when it loses work, then when it stops you, then when it slows you.
3. Where the manual was wrong, or silent.
4. What you liked. Two lines are enough.
5. The path of the record, <folder>/index.html, and of the files you made.

Report only what you saw. If you guess at a cause, say it's a guess. Don't change the app or the repository.

## Somebody's own files

<path> belongs to <somebody>. It's private.

- Work on a copy in <folder>/files. Don't change the original.
- Never put the file, a part of it, or a picture that shows it in the repository. The record shows it too, so it stays in
  <folder>.
- Never send any of it anywhere: no website, no search, no other service.
- In your report, say where the problem is ("slide 12, the second table") and make up an example that shows it. Don't
  quote the text, and don't give names, numbers or results.
```

Send two testers the same brief if one of them could be unlucky; send a new one, not the same, to see whether a fault is
gone. When a tester reports a fault, open its picture before you change anything.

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
