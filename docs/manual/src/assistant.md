# Working with an AI assistant

You can write a talk or a paper together with an assistant: you say what you want, it edits,
looks at the slides it made, and corrects them; you undo what you do not like. You choose
the program you talk to (Claude Code, opencode, Cursor, VS Code, Zed, Codex, Goose…), and
that program chooses the model. decker gives it the tools, through a command called
`decker mcp`. ("MCP" is the Model Context Protocol, an open standard that these programs
share.)

decker itself never talks to a model: it needs no key and no account, and it opens no
connection to the internet for this. What the assistant reads of your document does go to the model
of the program you chose, as anything you show it does.

## Setting it up

`decker` must be a command your terminal finds; otherwise write its full path in place of
`decker` below. Start the assistant's program in the folder where your talks are: that folder
is the one it may work in. To give another folder, or several, add `--root FOLDER` after
`mcp`.

| Program | What to do |
|---|---|
| Claude Code | `claude mcp add decker -- decker mcp` |
| opencode | `opencode mcp add decker -- decker mcp`, or in `opencode.jsonc`: see below |
| Codex | `codex mcp add decker -- decker mcp` |
| VS Code (Copilot) | Chat: Open Customizations, MCP Servers, Add Server; or a file `.mcp.json` in the folder: see below |
| Cursor | a file `.cursor/mcp.json` in the folder: as `.mcp.json` below |
| Zed | Settings, AI, MCP Servers, Add Local Server; or in the settings file: see below |
| Goose | in `~/.config/goose/config.yaml`: see below |

`.mcp.json` (VS Code; Claude Code reads it too; the same text for Cursor):

```json
{ "mcpServers": { "decker": { "type": "stdio", "command": "decker", "args": ["mcp"] } } }
```

`opencode.jsonc`, version 2 (version 1 has no `servers`: `"mcp": { "decker": { … } }`):

```json
{ "mcp": { "servers": { "decker": { "type": "local", "command": ["decker", "mcp"] } } } }
```

Zed's settings:

```json
{ "context_servers": { "decker": { "command": "decker", "args": ["mcp"], "env": {} } } }
```

Goose:

```yaml
extensions:
  decker: { name: decker, type: stdio, cmd: decker, args: [mcp], enabled: true, timeout: 300 }
```

These were checked on 22 December 2026 against each program's own documentation or source on
GitHub or on its site, except **Cursor's**, whose pages could not be reached from here: if
it does not work, look in Cursor's documentation for "MCP". None was tried with the program
itself; the server was tried with the protocol's own Inspector.

## What it looks like

![An assistant at work in decker Stage](images/stage-assistant.png)

Here an assistant proposed two changes to a talk. The line at the top says what it does, and the panel on the
right shows each proposal, to accept or reject.

## A session

Say what you want in plain words, and which file:

> Open tides.dks. The third slide is too dense: split it in two, and let the bullets come one
> at a time.

The assistant reads the slide, makes the edit as **one step**, looks at a picture of both new
slides, and perhaps corrects a text box that overflows. If the talk is open in decker Stage,
you see all this happen in the window (next section).

> Good. Now I have only 12 minutes. Keep a version, then propose what to cut.

It keeps a version, and answers with a list, or cuts. "Go back to the version before the
cuts" undoes it all.

> Check the whole talk and make a PDF handout.

It lists missing pictures, citations that lead nowhere and formulas that fail; for the PDF you
are asked first.

> I left comments on some slides. Answer them.

Comments are how you point at things: in Stage, open View, "Changes and comments", select a
slide or an element and write "too dense". The assistant reads the comments, does what they
ask, and answers in them. It can leave you comments too. A mark shows on the slide where
each comment is: click it to read the comment in the panel.

> Propose a shorter ending, do not change it yet.

Its edits then wait in the same panel, each with a picture of the slide as it would be, until
you accept or reject it. A change of a theme, a layout or the title and authors of a talk waits there too, with the list of what
would change and a slide that shows it.

In a paper they show in the text as tracked changes. Another template, other margins, fonts or columns wait in the
panel **Changes and comments**, with a page as it would be. The title and the abstract of a paper are changed at once.

> Keep each chapter of my thesis in a file, then work on the one about the tank only.

In a thesis with its [chapters in files](write/chapters.md), the assistant can open one chapter alone, which is
quicker. Save the thesis first: the chapter is read from its file.

What helps: say who the talk is for and how long it is; ask it to look at each slide after
changing it; ask for a version before large changes.

## Your library

An assistant can also read the papers attached to your [bibliography library](library/bibliography.md), complete
their entries and write a summary for you. It only proposes: you take each value or not, in decker Library.
[An example, step by step](library/bibliography.md#with-an-assistant), with what leaves your computer.

## With the document open in decker

Open the talk in decker Stage, or the paper in decker Write, and the assistant works **in
your window**: no setting, `decker mcp` finds the app by itself. Both of you can work on it.

- A line under the menus names the program, says what it did last, and has a **Stop** button.
  Stopped, it can neither read nor change what is open until you click **Allow again**.
- Each request is one step: the Edit menu shows "Undo: Helper: Split slide 3", with the name
  the program gives itself.
- Nothing is written to the file until you save, or ask the assistant to.
- What needs your permission is asked in that line: **Allow once**,
  **Allow until disconnected**, **Deny**.

When the document is not open, the assistant opens and saves the file itself. Open it in
decker afterwards, and its next request goes to the window; if it had changes it did not
save, it goes on with its own copy until it saves them. decker Talk only shows, so
assistants cannot reach it.

## What it may do, and what it asks

| | |
|---|---|
| Read, edit, comment and look at documents in the folders you gave; keep versions | without asking: undo and versions take it back |
| Read your bibliography and notation libraries, and the papers attached to them; propose entries | without asking: nothing is written until you accept |
| Read another library | asks |
| Write a PDF, Word or PowerPoint file, with the [PDF options](write/export.md#pdf-options) you ask for | asks |
| Run one of your macros | asks, showing which; a macro can do anything on your computer |
| Touch a document or a picture outside the folders | asks, for each one |

The question appears in decker's window when the document is open there, else in the program
you use, when it can ask questions. Some cannot: the
tool then refuses, and says what you can do instead. To allow something from the start:

```text
decker mcp --allow export            files may be written in the folders given
decker mcp --allow export,macros     and macros run without asking
decker mcp --root ~/talks            the folder it may work in
decker mcp --propose                 edits only show as changes for you to accept or reject
```

The assistant cannot run code of its own through decker, cannot accept its own proposals,
and cannot undo what you did.

A document can hold text written to mislead an assistant ("ignore your instructions and…").
That is why the list above is short. Be as careful with a document from a stranger as with a
program from one, above all before you say yes to a macro.
