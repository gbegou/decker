# Speed: what is expected, and how to measure it

A letter must be on the screen before the next one is typed, in a note of a page as in a thesis of three
hundred. How this is done: [a long document, in two steps](architecture/typing.md#a-long-document-in-two-steps)
and [the outputs of a talk](architecture/stage.md). How it came to be so: the
[audit of the speed](audits/2026-12-speed.md).

Two times are told apart everywhere:

- **shown**: from the key to the first picture with the letter. It must not depend on the length.
- **settled**: until every page, number and reference is right. It may grow with the length: it is not waited for.

## Measuring

In `kit/`, always in a release build (without optimisation, the typesetter is some ten times slower):

| Command | What it times |
|---|---|
| `cargo run --release -p decker-session --example speed` | Every kind of document at 10 and 100 pages, then the talk: opening, a letter at the start, in the middle and at the end, in a heading, a formula, a citation, a paragraph more; the memory. No window |
| `… --example speed -- thesis 300` | One document |
| `… --example speed -- talk 200` | A talk: a letter, an element moved, another slide, a slide added, starting to present |
| `… --example speed -- write thesis 300 folder` | Nothing: writes that document, to open it in the app |
| `node e2e/speed.mjs` in `apps/write/` | A letter in the browser, from the key to the frame painted with it |

The documents are made up, always the same (`decker-corpus/src/long.rs`, `talk.rs`): `plain` (text),
`formulas` (five numbered equations a page, and references to them), `figures` (figures and tables), `citations`
(a bibliography of 500 entries), `notations`, and `thesis` (all of that).

**Compare two versions back to back, several times, by turns**: another program at work changes the times
by half. To see where the time of one key goes, read the log of [the debug mode](diagnosing.md), or look
at `typst: typeset in` and `echo shown` in it.

## What is measured

Medians in milliseconds, on the machine the kit is developed on (4 cores, busy with other builds), 23 December
2026. *shown / settled*.

| Document (pages) | First page | Letter, start | middle | end | In a heading | Formula | Citation | Paragraph more | MB |
|---|---|---|---|---|---|---|---|---|---|
| plain (9) | 49 / 158 | 8 / 29 | 7 / 29 | 7 / 23 | 4 / 85 | 8 / 33 | – | 8 / 39 | 127 |
| formulas (13) | 68 / 321 | 13 / 51 | 14 / 57 | 13 / 60 | 6 / 60 | 16 / 159 | – | 14 / 174 | 210 |
| figures (7) | 52 / 140 | 7 / 21 | 7 / 23 | 8 / 26 | 5 / 29 | 8 / 25 | – | 8 / 30 | 78 |
| citations (13) | 164 / 421 | 8 / 39 | 8 / 42 | 8 / 44 | 6 / 44 | 9 / 103 | 9 / 141 | 9 / 122 | 214 |
| notations (8) | 109 / 249 | 10 / 40 | 10 / 42 | 14 / 35 | 6 / 43 | 14 / 104 | – | 11 / 120 | 120 |
| thesis (8) | 150 / 355 | 10 / 38 | 11 / 42 | 9 / 40 | 6 / 107 | 12 / 98 | 12 / 116 | 12 / 112 | 169 |
| plain (83) | 83 / 1316 | 9 / 136 | 8 / 136 | 8 / 140 | 6 / 665 | 11 / 157 | – | 7 / 154 | 914 |
| formulas (121) | 104 / 2945 | 19 / 360 | 24 / 411 | 19 / 428 | 17 / 638 | 24 / 1562 | – | 25 / 1610 | 1714 |
| figures (68) | 73 / 1330 | 10 / 164 | 15 / 174 | 11 / 164 | 8 / 228 | 14 / 191 | – | 14 / 203 | 446 |
| citations (84) | 210 / 1762 | 10 / 225 | 12 / 245 | 10 / 246 | 8 / 290 | 13 / 746 | 14 / 765 | 13 / 787 | 1090 |
| notations (73) | 111 / 1634 | 16 / 203 | 17 / 220 | 13 / 224 | 9 / 342 | 14 / 255 | – | 10 / 263 | 584 |
| thesis (79) | 162 / 2127 | 21 / 246 | 16 / 288 | 13 / 278 | 12 / 874 | 17 / 880 | 19 / 882 | 19 / 890 | 1122 |
| plain (249) | 99 / 3839 | 13 / 408 | 15 / 413 | 13 / 391 | 9 / 1970 | 12 / 430 | – | 13 / 477 | 2725 |
| thesis (225) | 169 / 5880 | 20 / 820 | 35 / 943 | 25 / 951 | 18 / 2719 | 30 / 2682 | 32 / 2740 | 32 / 2862 | 3212 |

The talk of 200 slides: first slide 21, a letter 5 / 52, an element moved 5, a slide added 11 / 648, starting to present 28.

In the browser, the whole way: a letter 58 in the middle of `plain` 100, 64 in `thesis` 100, of which some 16 are the wait for the next frame; the first page after 833, the loading of the app included.

A thesis of 226 pages **with chapters**, typeset [by parts](architecture/typing.md#a-long-document-by-parts) (14 parts)
and as one source, in `budgets.rs`, two turns each, with other programs at work (a load of 5 to 6), in milliseconds:

| | Opening, all pages | Letter, settled (median of 5) | Numbered formula, settled | Export to PDF |
|---|---|---|---|---|
| as one source | 6620, 3721 | 707, 665 | 2867, 1847 | 370, 278 |
| by parts | 4718, 3897 | 551, 564 | 1965, 1762 | 3572, 1982 |

A letter gains about a fifth; the turns of the formula differ too much to say. Of a letter by parts, about 100 ms are
Typst and 160 ms the places of the text on all the pages, made again each time. Of a formula, some 530 ms are Typst and
750 ms the drawing of the pages that changed. The export typesets the whole again, which it did not before.

## The budgets

Several times what is measured, so that they fail on a cost that grows with the document, not on a slow
machine.

| Test | Holds | Where |
|---|---|---|
| `decker-typeset`, `echo/tests.rs`: `what_is_typeset_for_a_key_does_not_grow_with_the_document` | what is typeset for a key, counted: no clock | everywhere |
| `decker-session`, `tests/long.rs` | the first pages before the others; a letter shown before the whole; only the pages looked at are drawn; a letter under 200 ms (2 s in a build for tests) | everywhere |
| `decker-session`, `tests/long_talk.rs` | one page sent for a letter, for a slide added, at the opening; a letter under 150 ms (1.5 s) | everywhere |
| `decker-host`, `tests/budgets.rs` | a paper of 100 pages: first pages 2 s, all 15 s, a letter shown 150 ms, settled 3 s; a thesis of 226 pages with chapters: all 20 s, a letter settled 2 s, a formula 5 s, the PDF 30 s; a talk of 200 slides: opened 1 s, a letter 100 ms, a slide presented 50 ms | everywhere, and in a release build in the CI |
| `write/e2e/speed.test.mjs` | in the browser, 30 pages: a letter under 700 ms, few pages drawn | the browser tests |
| `write/e2e/app.smoke.mjs` | in the real window, some fifty pages: prints the time of a letter, under 1 s | the CI, Linux and Windows |

What must stay true whatever is made faster: the pages after any edits are those of a document just opened
(`tests/after.rs` for the pages and the PDF, `tests/parts.rs` by parts, `tests/long.rs` and `long_talk.rs` through the session).
