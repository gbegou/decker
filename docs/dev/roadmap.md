# Roadmap: what is left

`progress.md` records what was built, stage by stage. This page lists what is
still to do, in the order it is planned. A line leaves this page when its work
is merged and described in `progress.md`.

## In progress

- **Windows**: continuous integration that builds and installs the kit the way
  it is built by hand (conda, GNU toolchain) and drives the real apps; typing
  in decker Write does nothing on the first Windows install.
- **decker Talk**: presenting a PDF, pen and highlighter, white and black
  screen, freeze, "Present" from Stage, choice of screens.
- **decker Stage**: inserts for every kind of element, arranging, real builds
  (animations), slides from another presentation, layout files, the same from
  Python.
- **Asked for**: a notation's symbol by the language of the passage, the
  English (GB) dictionary, F7 in Write, a less hidden inspector, both slide
  numbers in Stage's footer, tests that fail now and then, licences of the
  dependencies.

## Next

### Working with an AI agent: `decker mcp`

The aim: a person iterates on a talk or a paper with an assistant of their
choice. Decker supplies a server for the Model Context Protocol (MCP), an open
protocol; the person chooses the harness (Claude Code, opencode, Cursor,
VS Code, Zed and others) and the harness chooses the model. Decker never sees
the model and needs no key or account.

1. **The server on a file.** A command `decker mcp` that talks over standard
   input and output, like `decker host`; nothing listens on the network. Its
   tools are thin wrappers over the host's calls, and their descriptions are
   generated from the JSON schema of the wire types, as the Python package's
   are:
   - open a document or presentation; read its outline, one block or one
     slide as text;
   - edit through the same checked commands as the windows;
   - render a page or a slide to an image, so the model sees the result;
   - check (missing pictures, unresolved citations and labels, Typst errors);
   - versions: save one, list them, go back.
   The file must not be open in an app meanwhile (a single-file document is
   locked by whoever has it open).
2. **The server on the open window.** The server connects to the running app
   instead of opening the file, so edits appear live and each request of the
   agent is one undo step. Needs a local connection between the server and
   the app (a named pipe or a Unix socket, never a network port), which today
   exists only for the tests (`decker serve`).
3. **Consent.** Reading and editing need none: undo and versions cover them.
   Running a macro, exporting, and writing outside the document ask the
   person, as macros do today.
4. **Review marks on slides.** Comments on a slide or an element ("too
   dense"), and the agent's proposals shown as changes to accept or refuse,
   as documents have with comments and tracked changes.

Depends on the Stage work above (the slide commands the tools wrap).

### Formats

- Presentation outputs and their terminal commands.
- Leftovers of the importers.
- Journal layouts: `epl2`, `aastex`, MNRAS.

### Later, by decision

- The French interface.

## The switch (stage 9, only on the owner's word)

- Move `kit/` to the root and delete the old code; keep the root
  `.cargo/config.toml`.
- Continuous integration on Windows, macOS and Linux for every push.
- Notices of bundled material in the installers.
- Signed installers; release builds in public CI with checksums; the channels
  (winget, Homebrew, Flathub, PyPI, conda-forge).
- macOS: the installer has never been run; opening a file by double click.
- README and user documentation for the new apps.
