# Working with an AI assistant

You can write a talk or a paper together with an AI assistant. You say what you want; it edits, looks at the slides it made
and corrects them. If you don't like something, you undo it.

You talk to the assistant in a program such as Claude Code, opencode, Cursor, VS Code, Zed, Codex or Goose, and that
program runs the AI model. To let it work on your documents, you connect it to decker with a command called `decker mcp`.
(MCP, the Model Context Protocol, is an open standard that these programs share.)

decker itself never contacts an AI model. It needs no key and no account, and doesn't go online for this. But whatever the
assistant reads in your document goes to the model your program uses, as does anything else you show it.

## Setting it up

First, check that your terminal finds the `decker` command. If it doesn't, write its full path wherever you see `decker`
below.

Then add decker to your assistant's program:

| Program | What to do |
|---|---|
| Claude Code | `claude mcp add decker -- decker mcp` |
| opencode | `opencode mcp add decker -- decker mcp`, or in `opencode.jsonc`: see below |
| Codex | `codex mcp add decker -- decker mcp` |
| VS Code (Copilot) | Chat: Open Customizations, MCP Servers, Add Server; or put a file `.mcp.json` in your folder: see below |
| Cursor | put a file `.cursor/mcp.json` in your folder, with the same text as `.mcp.json` below |
| Zed | Settings, AI, MCP Servers, Add Local Server; or edit the settings file: see below |
| Goose | edit `~/.config/goose/config.yaml`: see below |

`.mcp.json`, for VS Code, Cursor and Claude Code:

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

We checked these instructions on 22 December 2026 in each program's own documentation or source code, but haven't tried them in the
programs themselves. (We did test `decker mcp` with the protocol's own Inspector.) We couldn't reach **Cursor's** documentation, so if that one doesn't work, look there for "MCP".

Start the assistant's program in the folder where you keep your talks and papers. That's the only folder it can work in. To give it
another folder, or several, add `--root FOLDER` after `mcp`.

## What it looks like

![An assistant at work in decker Stage](images/stage-assistant.png)

Here, an assistant has proposed two changes to a talk. The line at the top says what it's doing. The panel on the right shows each
proposal, for you to accept or reject.

## A session

Say which file you mean and what you want, in your own words:

> Open tides.dks. The third slide is too dense: split it in two, and let the bullets come one
> at a time.

The assistant reads the slide and splits it, all in **one step** that you can undo. Then it looks at a picture of both
new slides, and may correct a text box that overflows. If the talk is open in decker Stage, you can watch this
happen in your window.

> Good. Now I have only 12 minutes. Keep a version, then propose what to cut.

It saves a version, then gives you a list or makes the cuts. If you don't like them, say "Go back to the version before the
cuts".

> Check the whole talk and make a PDF handout.

It lists missing pictures, formulas that don't work and citations that point to nothing. Before it writes the PDF, decker asks
for your permission.

> I left comments on some slides. Answer them.

Comments are a good way to point at things. In Stage, open **View, Changes and comments**, select a slide or an element, and
write "too dense". The assistant reads your comments, does what they ask and replies to them. It can leave comments for you as
well. A mark on the slide shows where each comment is; click it to read the comment in the panel.

> Propose a shorter ending, do not change it yet.

Its edits then wait in the same panel until you accept or reject them, each with a picture of how the slide would look. If it wants to
change a theme, a layout, or the talk's title and authors, you see a list of the changes and a sample slide.

In a paper, its edits show up in the text as tracked changes. If it proposes a different base layout, margins, fonts or columns, that
waits in the **Changes and comments** panel, with a preview page. Be aware that changes to a paper's title and abstract aren't
held back: they happen right away.

> Keep each chapter of my thesis in a file, then work on the one about the tank only.

If your thesis has its [chapters in files](write/chapters.md), the assistant can open a single chapter, which is faster. Save the
thesis first, because it reads the chapter from its file.

You'll get better results if you:

- say who the talk is for and how long it should be;
- ask the assistant to look at each slide after changing it;
- ask it to save a version before big changes.

## Your library

An assistant can also read the papers attached to your [bibliography library](library/bibliography.md), complete their
entries and write summaries for you. It only makes proposals: you decide on each one in decker Library. For a full example, and
what leaves your computer, see [With an assistant](library/bibliography.md#with-an-assistant).

## With the document open in decker

If your talk is open in decker Stage, or your paper in decker Write, the assistant works **in your window**. You don't have to set
anything up: `decker mcp` finds the app by itself. You can keep working at the same time.

- A line under the menus shows the program's name and what it did last. Click **Stop** there, and it can't read or change anything
  you have open until you click **Allow again**.
- Each request is one step. The Edit menu shows it with the name the program gives itself, for example "Undo: Helper: Split
  slide 3".
- Your file doesn't change until you save it, or ask the assistant to.
- When the assistant needs your permission, decker asks in that line: **Allow once**, **Allow until disconnected** or
  **Deny**.

If the document isn't open, the assistant opens and saves the file itself. When you open it in decker later, the assistant's next
request goes to your window. The exception is when it has unsaved changes: then it keeps working on its own copy until it saves
them.

Assistants can't reach decker Talk, which only shows slides.

## What it can do, and when it asks

| | |
|---|---|
| Read, edit, view and comment on documents in the folders you gave it; save versions | doesn't ask: you can undo it or restore a version |
| Read your bibliography and notation libraries and the attached papers; propose entries | doesn't ask: nothing is saved until you accept |
| Read another library | asks |
| Write a PDF, Word or PowerPoint file, with the [PDF options](write/export.md#pdf-options) you ask for | asks |
| Receive changes from the [place you share the document through](write/versions.md#working-with-others) | doesn't ask: they wait as tracked changes |
| Send the document there, or copy one that somebody shares | asks; only you can choose where a document is shared |
| Run one of your macros | asks, and shows you which one; a macro can do anything on your computer |
| Use a document or a picture outside those folders | asks each time |

If the document is open in decker, you'll see the question in decker's window. Otherwise it appears in your assistant's program. Some
programs can't ask questions; decker then refuses, and tells the assistant what you can do instead.

To allow something from the start, change the command:

```text
decker mcp --allow export            it can write files in its folders without asking
decker mcp --allow export,macros     it can also run macros without asking
decker mcp --allow share             it can send documents to your co-authors without asking
decker mcp --root ~/talks            the folder it can work in
decker mcp --propose                 every edit waits for you to accept or reject it
```

Through decker, an assistant can't run its own code, accept its own proposals or undo what you did.

Watch out for documents from strangers. They can contain hidden text meant to mislead an assistant ("ignore your instructions
and…"), which is why decker limits what an assistant can do. Think twice before you say yes to a macro.
