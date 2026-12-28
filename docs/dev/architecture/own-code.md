# Typst code that does not end

A document can carry Typst code: a Typst block, a `#` in a formula, a file of definitions, a drawing on a slide. Typst runs it
without limits: `#range(1000000000000)` takes all the memory of the computer, loops inside one another take hours, and
nothing stops Typst from outside. In a program with six documents open, one formula ends the work on the other five.

So such code runs first in **another process**, which may be ended.

```text
        decker write                                 decker typesetter  (hidden, one per document)
 ┌───────────────────────────┐   each piece alone, ┌──────────────────────────────┐
 │ Engine                    │   the files given   │ Engine                       │
 │  a source to compile ─────┼────────────────────▶│  compiles it, keeps it warm  │
 │  has it code of its own?  │                     │  for the next                │
 │   no  → compiles it       │◀────────────────────┤  "it ends"                   │
 │   yes → waits, then       │                     └──────────────────────────────┘
 │         compiles it       │        nothing after a while, or too much memory:
 └───────────────────────────┘        the process is ended, the piece is left out here
```

| Where | What |
|---|---|
| `decker-typeset/src/own_code.rs` | Which pieces of a source may not end |
| `decker-typeset/src/rehearsal.rs` | What is tried, what is remembered, how long is waited |
| `decker-host/src/typesetter.rs` | The process, both sides |
| `decker-session/src/listener.rs`, `worker/pages.rs`, `slides/worker/pages.rs` | The question to the person; the thread of the session never waits |

## Which code

`own_code.rs` reads the syntax tree of the source. It has a list of what is let through; **what is not on the list is a piece to try**.
Let through is what decker writes itself: calls of its template, mathematics, some sixty elements of Typst with numbers
that are small, notations and definitions made of those. The weight of a call is that of the function times that of its arguments,
so that a chain of notations that doubles its argument forty times is not let through. A loop, a `context`, an import, a rule
with a function, a text or a list times a number, `range`, `lorem`, a function not on the list: a piece.

What a person wrote as Typst (a block, an element of a slide) is always a piece, whatever is in it: the source has a mark around it.

Nearly all documents have no piece, and pay the reading of the tree only.

Two tests hold this: none of the sample documents has a piece that a person did not write as Typst
(`what_decker_writes_is_never_rehearsed`); and what is let through ends, tried on damaged code (`cargo fuzz run code`).

## What is tried

**Each piece alone**: a source made of the piece and of the definitions before it. When it came to its end, that is remembered by its content, with
that of the modules it can import: the next key, in the text or in another piece, tries nothing again. A piece that is edited is tried
again, alone, and not the document.

**Code that reads the document** (`query`, `counter`, `state`, `context`, `measure`, a file, `eval`), or that Typst refuses alone, can do something else in the
document than alone. When there is some, the whole document is compiled in the typesetter each time before it is here: this is never remembered, as a file it reads can change
where the text does not. The typesetter keeps the pages before, as the window's own engine does, so that this takes as long as
the run here, not as long as an opening. Such a document is not typeset by parts, as a chapter alone is another source than the whole.

Typst gives the same answer to the same source: what ended there ends here. What is compiled here is *the very text* that was
tried, never one read again since.

### Typing meanwhile

A run has its copy of the document, taken when it starts. What is typed while its code is tried goes into the next run, whose pieces are
looked up or tried in their turn: nothing is compiled that was not tried as it is. Meanwhile the thread of the session goes on:

- A key in a paragraph is shown at once, by its [echo](typing.md#a-long-document-in-two-steps), as always.
- An echo never waits: a paragraph with a piece not yet tried is not echoed, and is shown when the whole is.
- The pages stay those of the last run for the first second. When a piece takes longer (the whole document: 10 s), the document is typeset **without the
  code that is tried** (`Patience::meanwhile`), with a line in its place that says so. So a document that was just opened has its pages after some two
  seconds, whatever is in it, and what is typed meanwhile is shown on them. These pages never count as those of the document: a PDF is not made from them.
- What needs all pages (a PDF) waits.

## The limits

- **Time.** After 10 s the window asks: *Typesetting takes long because of Typst code in this file. Keep waiting?* **Keep waiting** lifts the limit until the
  document is closed. **Stop**, or no answer for 50 s more, ends it. Where nobody can answer (a session without a window), 20 s.
- **Memory.** The typesetter may take half of what is free when it starts a source (512 MB at least), and looks every 20 ms. What passes
  fits here too, since the typesetter still holds as much when the same work is done here. This limit cannot be lifted.

The memory is looked at, not refused by the system: one demand for much at once (`"x" * 100000000000`) fails in Typst, which ends the
typesetter, and that is found as well.

## What is said

The piece that did not end is left out, as one that Typst refuses: a red box in the place of a block, the source of a formula,
the definitions as if there were none. A line under Problems says why: *its Typst code was stopped, as it takes too long* (or *too much memory*).
The rest is typeset. When only the whole did not end, all pieces that read the document are left out. What was stopped is not tried
again until it is changed or the document is opened again. When the typesetter cannot be started, the code is not run and the line says so.

## Why the pages stay here

They could stay in the other process, and only their pictures come back: no second run. But some forty functions of `decker-session` read
Typst's own pages, for the caret, the echo, a PDF, the sizes of the elements of a slide. Each would become a message, for every document, and the echo of
a key would cross twice. Trying first costs something to the few documents that have such code, and nothing to the others.
[What it costs](../speed.md#typst-code-tried-first).

## What it does not cover

- `decker typeset` and the other commands that make one thing and end: Typst runs in them, with no limit. Whoever started them can
  stop them. The tests too.
- The typesetter may read what Typst may read here: the folder of the document, and the packages of the computer. It is a limit to what code takes, not to what
  it sees.
- A file that the code reads and that another program changes between the trial and the run here, a moment later, is not tried again.
- Each run of the typesetter that starts again has forgotten what it knew: the next try of a document that reads itself takes as long as its opening.
