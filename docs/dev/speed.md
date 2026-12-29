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
| `… --example speed -- thesis 300 symbols` | The same with notations in its formulas and their list; `links` in place of `symbols`: with links to the list |
| `… --example speed -- places chapters 270` | A letter, a new section, a numbered formula, a citation, each at the start, in the middle and at the end of a thesis: until it is shown, until its chapter is right, until all is |
| `… --example speed -- places chapters 270 on-demand` | The same where the numbers wait, and what the update takes after seven edits |
| `… --example speed -- places book-files 300 alone` | The same in one chapter, open alone |
| `… --example speed -- writing book 300` | Words, a formula, words, a citation, three times: the memory. Also with `on-demand` or `alone` |
| `… --example speed -- talk 200` | A talk: a letter, an element moved, another slide, a slide added, starting to present |
| `DECKER=target/release/decker … --example speed -- thesis-own 100` | A thesis with Typst code of its own, tried first in another process as in the apps; also `chapters-own`, `chapters-ask` |
| `… --example speed -- write thesis 300 folder` | Nothing: writes that document, to open it in the app |
| `node e2e/speed.mjs` in `apps/write/` | A letter in the browser, from the key to the frame painted with it |

The documents are made up, always the same (`decker-corpus/src/long.rs`, `talk.rs`): `plain` (text),
`formulas` (five numbered equations a page, and references to them), `figures` (figures and tables), `citations`
(a bibliography of 500 entries), `notations`, `thesis` (all of that), `chapters` (the thesis, each of its
parts a chapter that starts a page), and `book` (a thesis of ten long chapters, with its own layout, lists and an index;
`book-files` keeps each in a file).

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

### Measured again, 28 December 2026

In a release build, against the program of the morning before (by turns, each document in a process of its own), with other builds
at work: a load of 15 to 24 on 4 cores. **The two programs are as fast as one another.** Ten turns of three documents, in milliseconds,
*the fastest – the median*:

| Document (pages) | | First page | All pages | A letter, shown | Settled | A formula, settled |
|---|---|---|---|---|---|---|
| plain (83) | 27 December | 59 – 87 | 1245 – 1612 | 10 – 11 | 160 – 183 | 173 – 203 |
| | 28 December | 80 – 124 | 1406 – 1628 | 9 – 14 | 159 – 184 | 170 – 212 |
| thesis (79) | 27 December | 250 – 402 | 2246 – 2476 | 14 – 19 | 243 – 291 | 873 – 1045 |
| | 28 December | 253 – 348 | 2239 – 2656 | 19 – 28 | 281 – 322 | 926 – 1081 |
| formulas (122) | 27 December | 114 – 182 | 3054 – 3416 | 17 – 26 | 461 – 564 | 1878 – 2181 |
| | 28 December | 118 – 156 | 3103 – 3890 | 21 – 24 | 543 – 563 | 1885 – 2287 |

Three turns of the whole table above gave some 1.4 times its figures, for both programs. The thesis of 226 pages: first page 407, all 7682, a letter
in the middle 51 / 1011, a formula 42 / 3433, a citation 45 / 4279, 3454 MB; the talk of 200 slides: first slide 44, a letter 10 / 86, a slide
added 18 / 1151. These are a loaded machine's: the table above stays the one to compare with.

`cargo fuzz run code`, the same night, now that a drawing can be a figure of the text (`kind: image`): 361,000 pieces of Typst code in an hour, on
two processors. Every piece that decker lets through [without a trial](architecture/own-code.md) came to its end within the 10 seconds and
the 3 GB allowed.

### A thesis with chapters

`chapters` as a window has it, [typeset by parts](architecture/typing.md#a-long-document-by-parts) and as one source,
24 December 2026. Each figure is the median over the turns (two; four in 226 pages) and three places (start, middle,
end) of the median of seven edits in a row; a turn is a program of its own. Other programs were at work (a load of 1
to 11); differences under a fifth mean nothing. **The last two columns of a cell include the 250 ms the session waits after a key.**

*Until it is shown / until its chapter is right / until all is right*, in milliseconds. As one source, the last two are
one step.

| Pages | | Letter | New section | Numbered formula | Citation | Opening: first pages / all | MB |
|---|---|---|---|---|---|---|---|
| 24 | as one source | 15 / 328 | 12 / 525 | 10 / 485 | 15 / 502 | 182 / 649 | 360 |
| | by parts | 15 / 308 / 308 | 12 / 397 / 475 | 10 / 385 / 468 | 16 / 420 / 500 | 170 / 589 | 274 |
| 45 | as one source | 18 / 395 | 14 / 766 | 12 / 717 | 18 / 696 | 229 / 1240 | 590 |
| | by parts | 16 / 332 / 333 | 12 / 422 / 592 | 10 / 406 / 590 | 18 / 450 / 681 | 207 / 1062 | 427 |
| 86 | as one source | 16 / 463 | 12 / 831 | 10 / 772 | 16 / 868 | 176 / 1282 | 1162 |
| | by parts | 14 / 351 / 352 | 11 / 410 / 626 | 10 / 408 / 703 | 14 / 430 / 754 | 188 / 1450 | 762 |
| 226 | as one source | 20 / 788 | 18 / 2390 | 17 / 2276 | 22 / 2019 | 286 / 3984 | 3063 |
| | by parts | 19 / 542 / 548 | 20 / 756 / 1680 | 16 / 716 / 1946 | 20 / 864 / 2154 | 200 / 4196 | 1790 |

What it says:

- What is shown first does not depend on the way, nor on the length.
- The chapter in hand is right after some 0.4 s up to 86 pages and 0.7 to 0.9 s in 226, the wait included, where one
  source takes 2 to 2.4 s.
- All is right sooner by parts at every length tried, but for a citation, which comes to the same in 24, 45 and 226
  pages: every chapter that cites is laid out again. The formula in 226 pages went from 1.2 to 2.8 s by parts and from
  1.5 to 2.6 s as one source: its gain is not sure. In 24 pages the gain is under 50 ms: `LONG` in `typeset.rs`, 50 000
  bytes of source, some 20 pages, is where it starts. The smallest document tried has 24 pages.
- The memory is a quarter less at 24 pages, and 40 % less at 226.
- The opening of 226 pages went from 2.3 to 5.7 s as one source and from 2.8 to 6.8 s by parts. Nothing is gained there.
- A part has 15 000 bytes at least, and there are some twelve at most (`PART`, `PARTS`). With parts of 20 000 bytes in 226 pages
  (some 23) the chapter in hand came 0.1 s sooner, a citation later, and the memory was 2250 MB.

### A thesis of 300 pages

[Measured](audits/2026-12-long-documents.md#a-thesis-of-300-pages-in-ten-chapters) as `book`, on 25 December 2026: a key
is on its page after some 20 ms, a letter is right everywhere after 0.6 s, a formula after 1.2 s, a section or a citation
after 2 to 3 s (its own chapter after 1 s). All pages are there some 4 s after the opening, the first after 0.3 s, and those of a section
clicked in the outline meanwhile 0.2 to 0.4 s after the click. A save
takes 30 ms. The memory stays at some 1.2 GB; what [many scattered edits](audits/2026-12-long-documents.md#the-memory-after-many-edits) take is not given back to Linux, but is to Windows, and closing a document [gives back its memory](audits/2026-12-long-documents.md#the-memory-once-a-document-is-closed). A chapter alone takes 1 s to open and 420 MB. Numbers there start again in each
chapter, which the table above has not.

### Numbers that wait

What a document gains when its numbers [wait until they are asked](architecture/typing.md#numbers-that-wait), measured
as above on 24 December 2026 (mean of two or three turns; a load of 4 to 9). In milliseconds until all that does not wait is right,
**the 250 ms of the wait after a key included**.

| | | Letter | New section | Numbered formula | Citation | Update |
|---|---|---|---|---|---|---|
| `thesis`, 175 pages, no chapters | numbers follow | 840 | 2500 | 2270 | 2380 | – |
| | numbers wait | 880 | 1350 | 1350 | 2060 | 400 to 3800 |
| `chapters`, 195 pages | numbers follow | 550 | 1480 | 1560 | 2120 | – |
| | numbers wait | 530 | 690 | 710 | 880 | 150 to 2600 |

- With chapters, a new section or formula costs little more than a letter: the other chapters are left alone.
- Without chapters it costs some 40 % less, and still half more than a letter: Typst places every page after it again.
- **A citation gains only with chapters.** Typst counts the cited works itself, and lays out all that cites when one is
  added.
- An update takes what the numbers would have taken at each edit; the most is for formulas without chapters.

A PDF of 226 pages takes 380 to 570 ms (two runs) from the pages of the window (`budgets.rs`). It took 2.0 to 3.6 s when the whole
was typeset again for it, and takes about 0.3 s from one source: what is left is giving each element its own name.

### Long equations and the links from symbols

An equation that may reach its number is measured, which takes a millisecond. Most are short: `at-most` in
`decker.typ` counts their signs first, and only those that come near the number are measured. An equation that did not
change is not measured again, since Typst keeps what a function gave for the same input.

A document of 900 short equations, typeset whole by the program (a development build, processor time of three turns,
27 December 2026): 1.7 to 2.1 s when each is measured, 1.5 s when their signs are counted, 1.3 to 1.4 s with no
care of the number at all.

While typing, the program before these changes and after them, one after the other, five turns each, in a release build
(28 December 2026, a load of 15 to 20). Milliseconds, the median and in brackets the least and the most; *cpu* is the
time the processor worked. *Notations*: the formulas use notations and the document prints their list. The last column adds up the edits
of a turn, those at the start, at the end and in a citation too.

| Document | Version | | Letter, middle | In a heading | Formula | Paragraph more | All edits together |
|---|---|---|---|---|---|---|---|
| `thesis 300` | before | settled | 886 (852–1108) | 3634 (2888–4061) | 3503 (2956–3714) | 4054 (3284–5150) | 17469 (14886–19394) |
|  |  | cpu | 690 (670–770) | 2550 (2390–2730) | 2490 (2410–2560) | 2660 (2580–2950) | 12370 (11910–12830) |
|  | after | settled | 889 (845–1292) | 3230 (3060–3983) | 3482 (3271–4184) | 3560 (3165–4057) | 17536 (15861–19426) |
|  |  | cpu | 690 (640–720) | 2500 (2480–2600) | 2440 (2320–2580) | 2600 (2470–2720) | 12030 (11940–12460) |
|  | notations, before | settled | 1071 (954–1229) | 3458 (3377–4024) | 3553 (2857–3972) | 3470 (3356–4216) | 17369 (15288–20170) |
|  |  | cpu | 730 (700–810) | 2600 (2490–2630) | 2460 (2400–2670) | 2650 (2470–2710) | 12100 (12070–13220) |
|  | notations, links off | settled | 1045 (860–1242) | 3420 (3260–4000) | 3573 (3206–3864) | 3699 (2870–4175) | 16968 (16206–19078) |
|  |  | cpu | 700 (640–720) | 2510 (2350–2640) | 2460 (2320–2580) | 2730 (2610–2740) | 12220 (11890–12610) |
|  | notations, links on | settled | 1022 (753–1163) | 3142 (2802–3960) | 3629 (2894–4003) | 3691 (3222–4166) | 17230 (13957–19224) |
|  |  | cpu | 720 (660–750) | 2480 (2450–2610) | 2470 (2390–2580) | 2640 (2480–2720) | 12010 (11860–12530) |
| `formulas 100` | before | settled | 670 (555–827) | 977 (949–1211) | 2466 (2107–2652) | 2464 (2126–2787) | 7956 (6789–8900) |
|  |  | cpu | 460 (430–510) | 720 (700–790) | 1720 (1610–1800) | 1750 (1730–1880) | 5560 (5320–5840) |
|  | after | settled | 704 (547–810) | 985 (812–1024) | 2422 (2053–2575) | 2486 (2186–2578) | 7744 (6786–8060) |
|  |  | cpu | 450 (450–490) | 680 (660–760) | 1640 (1580–1810) | 1760 (1640–1780) | 5370 (5130–5650) |
|  | notations, before | settled | 647 (518–884) | 996 (811–1085) | 2452 (2029–2704) | 2426 (2216–2746) | 7666 (6542–8545) |
|  |  | cpu | 440 (430–500) | 660 (640–750) | 1700 (1600–1760) | 1780 (1720–1840) | 5330 (5170–5730) |
|  | notations, links off | settled | 697 (555–760) | 1148 (810–1226) | 2520 (1881–2974) | 2525 (1970–3094) | 8049 (6197–9497) |
|  |  | cpu | 450 (420–490) | 730 (660–750) | 1690 (1530–1770) | 1750 (1650–1810) | 5510 (5080–5610) |
|  | notations, links on | settled | 660 (468–698) | 942 (816–1113) | 2400 (1831–2748) | 2183 (1847–3080) | 7034 (6462–8789) |
|  |  | cpu | 460 (420–500) | 700 (670–750) | 1680 (1600–1810) | 1720 (1630–1860) | 5320 (5240–5700) |

**No version is surely slower than the other.** All edits together take 17.5 s before and after in `thesis 300`, and 8.0 and
7.7 s in `formulas 100`. The largest gap is in `formulas 100` with notations and links off: 5 % settled, 3 % of the
processor's time, less than between two turns of one version; the same document with links on is faster. A single edit
moves by up to 24 % either way from one version to the other. With other programs running, a difference of that size over a few turns
means nothing: compare the *cpu* column, which moves three times less, or the sum of the edits. The links cost nothing that can be told, on or off.

**The links from symbols** cost typing nothing but a mark at the first use of each symbol, since they are put in the PDF only. A thesis of
63 pages and 135 symbols, with 1250 links to them, is made into a PDF in 4.5 s with them and 4.1 s without (six turns of a
development build, processor time).

### Typst code tried first

What it costs that the Typst code of a document [runs first in another process](architecture/own-code.md): the same documents
with (`DECKER=target/release/decker` before the command) and without, two turns of each, 27 December 2026, a load of 5 to 8. *shown / settled*, in
milliseconds.

| Document (pages) | | First page / all | Letter, middle | In a heading | Formula | MB |
|---|---|---|---|---|---|---|
| `thesis-own` (64): a drawing in Typst | here only | 270 / 1670 | 17 / 207 | 12 / 664 | 17 / 615 | 850 |
| | tried first | 250 / 1760 | 18 / 211 | 13 / 688 | 17 / 616 | 900 |
| `chapters-own` (72): the same, by parts | here only | 280 / 1830 | 20 / 121 | 10 / 233 | 17 / 174 | 320 |
| | tried first | 280 / 2130 | 16 / 130 | 16 / 278 | 13 / 204 | 335 |
| `chapters-ask` (72): a block that counts the headings | here only | 320 / 1770 | 14 / 199 | 12 / 812 | 20 / 648 | 710 |
| | tried first | 270 / 3390 | 15 / 394 | 14 / 1411 | 16 / 1167 | 755 |

- **A key is shown as soon** in every case.
- **Code that stands alone costs nothing that can be told** from the noise of the measure, once it was tried: a key in the text does not try it again.
  A key in the code itself tries that piece alone: under 1 ms for a drawing in plain Typst, some 20 ms for one in CeTZ
  (the first one 50 and 130 ms, as the process starts).
- **Code that reads the document costs the whole a second time**, at each pause in the typing and at the opening.
- The other process holds 80 MB for a piece alone (not in the table), and as much as the document where the code reads it.
- A document without Typst code of its own has no other process.

## The budgets

Several times what is measured, so that they fail on a cost that grows with the document, not on a slow
machine.

**None is held to one turn of the clock**, which another program on the machine can make as long as it likes. Each does one of these:

- **It counts the work**, when what is feared can be counted: the paragraphs checked after a key, the pages sent, what is typeset.
  That is the same on any machine, and in a build for tests too. First choice.
- **It takes the best of several turns** (three, or nine for the spelling after a key), when the work can be done again
  from nothing: other programs make a turn longer, never shorter, and a real cost is in all of them. For what is close to
  its budget: the spelling (0.5 ms for 1), a formula in a thesis (0.8 s for 4, but 3.7 s once beside twenty other
  programs), the dictionaries, the libraries. What is kept in memory from one turn to the next would hide the cost: each
  has its own files, and a dictionary is read by itself.
- **It takes the middle of five to eleven**, for a letter typed in the session or in the browser.
- **It starts again in another program**, twice at the most, for the first key after a cold opening: the second in the same program
  would be warm.
- **Once, with a budget of four times the measure or more**, for what takes seconds or cannot be done again: opening a thesis (3.4 s
  for 20), its PDF (0.4 s for 5). If one of these fails, look first at what else ran, then make it one of the above; a wider
  budget would see less.

| Test | Holds | Where |
|---|---|---|
| `decker-typeset`, `echo/tests.rs`: `what_is_typeset_for_a_key_does_not_grow_with_the_document` | what is typeset for a key, counted: no clock | everywhere |
| `decker-typeset`, `tests/parts.rs`: `a_formula_numbered_by_chapter_leaves_alone_…` | a formula has only the chapters that need it typeset again: no clock | everywhere |
| `decker-session`, `tests/long.rs` | the first pages before the others; a letter shown before the whole; only the pages looked at are drawn; a letter under 200 ms (2 s in a build for tests) | everywhere |
| `decker-session`, `tests/long_talk.rs` | one page sent for a letter, for a slide added, at the opening; a letter under 150 ms (1.5 s) | everywhere |
| `decker-host`, `tests/budgets.rs` | a paper of 100 pages: first pages 2 s, all 15 s, a letter shown 150 ms, settled 3 s; a thesis of 226 pages with chapters: all 20 s, a letter settled 1.5 s, a formula 4 s, the PDF 5 s; one of 305 pages in chapter files: the same, a save 0.5 s, a chapter alone opened 5 s, a letter there 1 s, a formula 2 s; a place gone to while a thesis opens 2 s; a talk of 200 slides: opened 1 s, a letter 100 ms, a slide presented 50 ms | everywhere, and in a release build in the CI |
| `decker-session`, `tests/settle.rs` | a program that waits for pages being typeset does not have them typeset twice: runs counted, no clock | everywhere |
| `decker-session`, `tests/spelling.rs`, `tests/library_budget.rs`; `decker-spell`, `tests/budget.rs`; `decker-host`, `tests/opening.rs` | a key in 1500 paragraphs has one of them checked again, in under 1 ms; 5000 entries and 2000 notations read in 0.3 s, listed in 0.1 s; a dictionary read in 0.2 s; the first key after a cold opening shown in 0.25 s | the count everywhere, the times in a release build in the CI |
| `write/e2e/speed.test.mjs` | in the browser, 30 pages: a letter under 700 ms, few pages drawn; a section clicked while the document opens stays where it is on the screen when the pages come | the browser tests |
| `write/e2e/chapters.test.mjs` | in the browser, a thesis typeset by chapters: a letter leaves a later chapter as it was, a formula changes its numbers, the PDF has every page | the browser tests |
| `write/e2e/app.smoke.mjs` | in the real window, some fifty pages: prints the time of a letter, under 1 s | the CI, Linux and Windows |

### On Windows and macOS

Started by hand with `extras`, the CI runs `budgets.rs` there too in a release build and prints the times (the step "Speed (printed only)" of the
Windows installer job and of the macOS job). **Nothing fails on them yet.** The limits of a build for tests hold on all
three. The first run, 25 December 2026, all of the same version, on GitHub's machines:

| | Linux | Windows | macOS | Limit on Linux | Proposed for the two others |
|---|---|---|---|---|---|
| 99 pages: first pages / all | 58 ms / 2.2 s | 83 ms / 2.2 s | 67 ms / 2.1 s | 2 s / 15 s | the same |
| A letter there: shown / settled | 4 / 390 ms | 6 / 430 ms | 5 / 740 ms | 150 ms / 3 s | the same |
| 305 pages: all | 3.4 s | 3.8 s | 4.5 s | 20 s | the same |
| A letter there, settled (longest) | 440 (720) ms | 490 (810) ms | 540 (1060) ms | 1.5 s | the same |
| A formula there, settled | 780 ms | 840 ms | 820 ms | 4 s | the same |
| Its save; a chapter alone, open | 28 ms; 740 ms | 46 ms; 780 ms | 33 ms; 600 ms | 500 ms; 5 s | the same |
| 227 pages: all; a letter; a formula | 2.0 s; 390 ms; 880 ms | 2.3 s; 410 ms; 970 ms | 2.2 s; 540 ms; 1310 ms | 20 s; 1.5 s; 4 s | the same |
| Its PDF | 370 ms | 330 ms | 330 ms | 5 s | the same |
| 200 slides: open; a letter; a slide presented | 20; 9; 4 ms | 21; 11; 4 ms | 9; 2; 2 ms | 1 s; 100 ms; 50 ms | the same |

Windows takes some 10 to 15 % longer than Linux on long documents, and opens a paper in a tenth of a second. The
limits of Linux leave three times what is measured at the least (a letter in the thesis on the Mac) and mostly five or
more. So the same ones can hold everywhere, without a second list: the test has them already, and only
`continue-on-error` is to be taken out of the two steps. A second run an hour and a half later was within a few percent of this
on Windows, and up to half as long again on Linux and macOS (6.0 s for all of the 305 pages on the Mac). Better after three more without a time
over the limits.

What must stay true whatever is made faster: the pages after any edits are those of a document just opened
(`tests/after.rs` for the pages and the PDF, `tests/parts.rs` by parts, `tests/long.rs` and `long_talk.rs` through the session).
