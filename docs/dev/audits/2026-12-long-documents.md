# Trials for long documents, December 2026

A letter in a thesis of 225 pages settles in about a second, and a formula, a heading or a citation in 2.6 s. Two ways
out were on the roadmap: typesetting the chapter being written alone, and updating the numbers only when asked. Both
were tried here before building either, on the source decker gives Typst, without an interface.

In short:

- **A chapter laid out alone has exactly the pages of the whole document**, if it is given what Typst knew of the rest.
- **So has every chapter.** The document can then be built chapter by chapter, the one being written first. Nothing
  stays out of date, and there is no mode to choose. This third way came out of the trials, and is the one to build.
- **Holding the numbers** is what helps a long paper without chapters. It shows old numbers until the update.
- **Half of the second a letter takes is not Typst**: it is decker reading where things are on the pages. A small change
  takes 0.35 s off every edit, whatever else is built. It comes first.

## What was tried

| Name | What is typeset after an edit | What is out of date |
|---|---|---|
| whole | everything, as today | nothing |
| chapter | the chapter alone; Typst's table of the rest (numbers, pages, labels, works) is that of the last whole build | the other pages, until a whole build |
| chapter, as text | the same, with the numbers of the rest written as text in the source | the same |
| numbers held | everything, with the numbers written as text; what is new shows "•" | the numbers, until the update |
| numbers counted | everything, with the numbers counted by decker and written as text | nothing |
| by parts | the chapter edited, against one table for all; then, together, the chapters for which the table changed | the other chapters, for the time of the second step |

The trials are `kit/crates/decker-typeset/examples/long_documents`. From `kit/`:

```
cargo run --release -p decker-typeset --example long_documents -- turns 300 40
cargo run --release -p decker-typeset --example long_documents -- check 40 12 chapter parts
```

`turns` measures the ways by turns; `check` compares pages. The numbers are the pages asked of the generator of the
benchmark (300 gives about 230 real ones) and of each chapter (12, 40 and 80 give about 10, 30 and 60).

**How it was measured.** Each figure is the median of three turns, each in a new program, of the median of three edits
in a row. The machine has 4 cores and was shared: its load went from 3 to 9 during the trials. Compare the lines of one
table, not two tables; differences under a fifth mean nothing. Times are in milliseconds and stop at the pages: what
the session adds is [below](#half-of-a-letter-is-not-typst).

## 231 pages, chapters of 30

Edits at the start / middle / end of the document.

| Way | Letter | Heading | Formula | Citation | Figure | Paragraph more |
|---|---|---|---|---|---|---|
| whole (before) | 312 / 272 / 281 | 1797 / 1568 / 1472 | 1417 / 1195 / 1013 | 1814 / 1363 / 1536 | 624 / 652 / 649 | 664 / 556 / 548 |
| chapter | 76 / 80 / 94 | 305 / 329 / 255 | 290 / 250 / 183 | 452 / 340 / 315 | 142 / 144 / 98 | 89 / 83 / 92 |
| chapter, as text | 71 / 66 / 58 | 181 / 140 / 81 | 232 / 231 / 114 | 305 / 222 / 123 | 85 / 90 / 64 | 103 / 67 / 55 |
| numbers held | 243 / 310 / 274 | 538 / 525 / 490 | 277 / 289 / 346 | 514 / 505 / 523 | 345 / 527 / 336 | 611 / 463 / 449 |
| numbers counted | 244 / 248 / 319 | 724 / 622 / 464 | 2275 / 1268 / 321 | 2031 / 1128 / 737 | 579 / 562 / 355 | 609 / 493 / 461 |
| by parts: the chapter edited | 120 / 93 / 103 | 361 / 360 / 273 | 337 / 288 / 254 | 423 / 403 / 372 | 228 / 206 / 221 | 157 / 150 / 152 |
| by parts: all chapters | 179 / 131 / 137 | 952 / 972 / 1152 | 1003 / 1006 / 1431 | 1440 / 1441 / 1907 | 428 / 457 / 579 | 257 / 253 / 250 |

What has to follow, sooner or later:

| | Letter | Heading | Formula | Citation | Figure | Paragraph more |
|---|---|---|---|---|---|---|
| chapter: the whole build | 1288 / 1128 / 1685 | 1620 / 1354 / 1738 | 1138 / 973 / 1352 | 1766 / 1226 / 1485 | 588 / 490 / 498 | 619 / 418 / 429 |
| chapter: starting on another chapter | 749 / 848 / 601 | 438 / 376 / 383 | 742 / 703 / 547 | 804 / 951 / 537 | 787 / 781 / 588 | 858 / 824 / 579 |
| numbers held: the update | 94 / 101 / 75 | 774 / 648 / 506 | 2792 / 1818 / 1185 | 1532 / 932 / 760 | 403 / 424 / 291 | 183 / 172 / 143 |

The whole build after a letter is dear because it is the second build of the document: Typst has then not yet seen its
own last numbers from the start. The first letter after opening pays the same today: 1251, then 387 and 308 for the next
two (one run).

| | First build | Most memory, MB |
|---|---|---|
| whole | 3703 | 2208 |
| chapter | 3746 | 2157 |
| numbers held | 2067 | 1192 |
| numbers counted | 2515 | 1854 |
| by parts | 1812 | 2047 |

## By length of chapter

About 230 pages each time; start / middle / end.

| Chapters | Way | Letter | Heading | Formula | Citation | Figure | Paragraph more |
|---|---|---|---|---|---|---|---|
| 10 pages | whole | 349 / 361 / 390 | 2667 / 2264 / 2704 | 1902 / 1854 / 1965 | 2603 / 1812 / 2267 | 970 / 713 / 880 | 638 / 737 / 568 |
| | chapter | 75 / 70 / 116 | 194 / 160 / 229 | 144 / 136 / 205 | 237 / 190 / 265 | 93 / 92 / 130 | 92 / 78 / 82 |
| | parts: edited | 106 / 105 / 88 | 236 / 209 / 192 | 195 / 180 / 163 | 280 / 267 / 285 | 197 / 175 / 216 | 164 / 169 / 160 |
| | parts: all | 223 / 191 / 162 | 1771 / 1317 / 1399 | 2081 / 1561 / 1740 | 3939 / 2577 / 2940 | 844 / 975 / 820 | 420 / 480 / 276 |
| 60 pages | whole | 426 / 382 / 423 | 2266 / 2127 / 2216 | 1660 / 1899 / 1998 | 2579 / 2422 / 2245 | 741 / 730 / 840 | 902 / 781 / 791 |
| | chapter | 166 / 218 / 136 | 878 / 745 / 639 | 702 / 646 / 540 | 924 / 703 / 550 | 388 / 223 / 202 | 213 / 184 / 159 |
| | parts: edited | 185 / 182 / 133 | 760 / 890 / 641 | 610 / 624 / 548 | 783 / 862 / 742 | 386 / 364 / 348 | 268 / 302 / 243 |
| | parts: all | 234 / 222 / 180 | 1628 / 1875 / 1636 | 1771 / 1713 / 1803 | 2418 / 2224 / 2522 | 665 / 686 / 703 | 378 / 491 / 388 |

- The chapter being written costs what its own length costs.
- By parts, bringing everything up to date after a new citation is *slower* than today when chapters are short (2.6 to
  3.9 s against 1.8 to 2.6 s): the works are renumbered in nearly every chapter, more than once. The chapter in hand
  does not wait for it.
- In 82 pages (chapters of 30) the same holds, smaller. In the middle, whole / chapter / parts, edited / parts, all:
  letter 97 / 57 / 57 / 69, heading 448 / 279 / 306 / 500, formula 365 / 246 / 289 / 589. Below that, parts gain nothing:
  in 36 pages the whole took 176 for a heading, and the parts 312 (one run).

## Numbers by chapter, and papers without chapters

Formulas and figures numbered by chapter (1.1, 1.2, 2.1), 233 pages, chapters of 30:

| Way | Letter | Heading | Formula | Citation | Figure | Paragraph more |
|---|---|---|---|---|---|---|
| whole | 392 / 319 / 352 | 2823 / 3699 / 3470 | 1867 / 1648 / 1798 | 2660 / 2128 / 1970 | 895 / 781 / 803 | 850 / 688 / 745 |
| numbers counted | 354 / 356 / 242 | 989 / 612 / 540 | 795 / 533 / 343 | 2914 / 1608 / 767 | 460 / 554 / 510 | 710 / 562 / 517 |
| parts: edited | 147 / 126 / 104 | 660 / 686 / 360 | 325 / 421 / 243 | 540 / 418 / 271 | 291 / 278 / 168 | 211 / 218 / 164 |
| parts: all | 206 / 182 / 170 | 2625 / 2432 / 1811 | 1832 / 1617 / 1362 | 2717 / 1907 / 1683 | 698 / 678 / 521 | 374 / 391 / 294 |

A paper of 225 pages without chapters, where only the numbers can be held:

| Way | Letter | Heading | Formula | Citation | Figure | Paragraph more |
|---|---|---|---|---|---|---|
| whole | 363 / 406 / 392 | 2739 / 2853 / 2755 | 2140 / 2281 / 2166 | 3046 / 2549 / 2557 | 964 / 1019 / 826 | 912 / 921 / 899 |
| numbers held | 353 / 332 / 382 | 800 / 831 / 814 | 591 / 469 / 480 | 454 / 690 / 632 | 916 / 806 / 670 | 858 / 593 / 798 |
| then the update | 99 / 106 / 106 | 758 / 796 / 730 | 3944 / 2833 / 565 | 3190 / 1331 / 1026 | 753 / 458 / 477 | 234 / 212 / 268 |
| numbers counted | 360 / 351 / 374 | 792 / 745 / 772 | 3738 / 2020 / 489 | 4305 / 2478 / 1010 | 1048 / 1031 / 630 | 912 / 753 / 720 |

Counting the numbers in decker does not remove the cost of a formula at the start: every paragraph that shows a changed
number is laid out again, whoever counted. It helps headings, and formulas numbered by chapter. It is not worth a second
counter that must agree with Typst's.

## Half of a letter is not Typst

In the session a letter settles in 0.86 to 1.08 s, against about 0.3 s above. The largest part of the difference is
`Geometry::read_with`, which finds where each character is on the pages: 460 to 590 ms at each build of the 225 pages.
For each glyph outside any atom, `Reader::glyph` looks at every atom before it.

Going from an atom to the one around it, as the same file does for blocks, and counting characters from the glyph before
instead of from the start of the stretch, gives **the same places in 120 to 180 ms instead of 475 to 560** (compared
place by place, on this document only). That is about 0.35 s off every edit, for some twenty lines. The first of the two
is done since: see [after the trials](#after-the-trials).

By parts, only the places in the chapters laid out again would have to be read. This was not measured.

## Are the pages right?

`check` makes the six edits at three places and compares every page, glyph by glyph, with a whole build.

| Way | Document | Pages compared | Result |
|---|---|---|---|
| chapter | 36 pages, numbers through the document or by chapter | 235 | identical |
| chapter | 231 pages | 408 | identical |
| by parts | 36 pages, both numberings | 1303 | identical |
| by parts | 231 pages | 4158 | identical |
| chapter, as text | 36 pages | 117 | identical, but a work never cited before shows "•" |
| numbers held | 36 pages | 651 | old numbers, by design; formula numbers up to 2.8 pt off in height |

The last is a flaw of the trial: Typst's own number of a formula cannot be given as text, so it was set beside it.

Both the chapter and the parts were also checked with each of these: pages facing each other, running headers,
Roman numbers for the front matter, notes at the end, lists of figures, an index, acronyms, an appendix, two columns
with floats, works by author and year, numbered lines. All identical, but for one case: **a chapter alone with the lines
numbered through the document**, after a new heading (19 pages of 117). The table of contents would gain a line, and
the stale one has not. By parts it is right.

**What is out of date elsewhere** when a chapter is typeset alone. Pages after the chapter that differ from the right
ones, in 231 pages:

| Edit | In the first chapters (172 pages after) | In the middle (90 after) | In the last (20 after) |
|---|---|---|---|
| letter; paragraph that adds no page | 0 | 0 | 0 |
| heading | 52 | 11 | 0 |
| formula | 152 | 70 | 0 |
| citation | 149 | 56 | 1 |
| figure | 36 | 16 | 0 |

Before the chapter, only the table of contents is concerned (12 pages in all the cases together). If the chapter gains
a page, every later page has the wrong number. Alone, this lasts until a whole build; by parts, for the second step of
the tables above: with chapters of 30 pages, under 0.1 s after a letter, up to 1.5 s after a citation, and up to 2.2 s
when formulas and figures are numbered by chapter.

**Not checked:** links from one chapter to another inside a PDF made from parts. An export should stay a whole build by
Typst, which also proves the pages.

## What Typst remembers

Typst keeps the results of its last runs; decker has it forget what ten runs did not use.

- It is what makes a letter cost 0.3 s and not 4, and it works as well for a chapter or for parts.
- Alone, a chapter is new to it the first time (0.4 to 0.9 s with 30 pages, 0.7 to 1.9 s with 60). By parts there is no
  such moment: the chapter was already laid out that way.
- **Ten is generous.** In the middle of 231 pages (one run each, against the medians above):

| Runs remembered | whole: MB | letter / heading / formula / citation | parts: MB | the same, edited chapter |
|---|---|---|---|---|
| 10 | 2160 | 272 / 1568 / 1195 / 1363 | 1996 | 93 / 360 / 288 / 403 |
| 4 | 1251 | 298 / 1672 / 1176 / 1486 | 1424 | 94 / 385 / 374 / 488 |
| 2 | 965 | 536 / 1583 / 1057 / 1345 | 1187 | 114 / 427 / 463 / 630 |

Four would save 30 to 40 % of the memory. It was measured by turns since, and is not done: see
[after the trials](#after-the-trials).

## What each way buys and costs

**A chapter alone.** Buys the most for the chapter in hand: three to seven times faster. Costs pages that are wrong
elsewhere, a wait of 0.4 to 1.9 s on going to another chapter, and a whole build at some moment. Someone has to know
which mode they are in.

**By parts.** Buys nearly the same for the chapter in hand (a letter 93 against 80, a formula 288 against 250), halves
the first build (1.8 s against 3.7), and leaves nothing out of date. Costs:

- code that knows Typst from the inside: one table spliced from several, with places renamed so that two chapters do not
  have the same. It must be checked at each new version of Typst; `check` is that test;
- several sources where the session has one, for the places, the pictures of pages and the echo;
- little or nothing gained on the total time of a new citation, and a loss when chapters are short;
- a document is cut only where a new page starts. A paper without chapters stays one part.

**The numbers held.** Buys a formula in 0.3 to 0.6 s instead of 1 to 2.3, in any document. A letter gains nothing. Costs
old numbers and "•" on the page, an update to ask for (after a formula near the start it takes longer than the edit does
today), and a second way of writing the source. The dear part, formula numbers set as text, needs a better answer than the trial's.

**Together.** The first two are the same machinery; parts replace the chapter alone. Holding the numbers combines with
parts simply: the second step waits for the update instead of following each edit. The other chapters then keep the
numbers they had, and nothing in the chapter in hand has to be written "•". For a document with chapters that is the
better form of numbering on demand, and it needs no numbers as text. It was not timed: it is the first step of the
parts, alone.

## What to build, in order

1. **Reading the places faster.** Some twenty lines, 0.35 s off every edit in 225 pages. Done.
2. **By parts**, for documents whose chapters start on a new page, from about 80 pages. Below that, and for exports, a
   whole build as today. Done: see [after the trials](#after-the-trials).
3. **Update on demand**, as a choice, off at first: with chapters, it holds back the second step; for a long paper
   without chapters, it holds the numbers.
4. **Chapters in files of their own.** A file opened alone has no table in memory: this is where the numbers of the rest
   as text serve, saved by the last build of the main document.

The first two together should bring a letter in the session from about 1 s to about 0.3 s, and the chapter in hand after
a formula from 2.6 s to about 0.6 s. These two are estimates, not measures.

## After the trials

Measured with the machine at work (a load of 9 to 17 for the first table, 5 to 19 for the second), three turns each,
medians, in milliseconds.

**Reading the places** no longer looks at every atom before a glyph: it goes from a stretch of the source to the one
around it (`geometry/read.rs`). A test compares the two ways at every place where the answer can change, on the samples,
the corpus and the documents of the benchmark. The session, whole way (`speed`), settled:

| Document (pages) | | Letter, start | middle | end | Heading | Formula | Citation | Paragraph more |
|---|---|---|---|---|---|---|---|---|
| thesis (226) | before | 1435 | 1546 | 1504 | 3904 | 4086 | 4496 | 4789 |
| | after | 898 | 1125 | 1076 | 4336 | 4225 | 4072 | 3718 |
| thesis (79) | before | 448 | 431 | 420 | 1285 | 1287 | 1332 | 1321 |
| | after | 252 | 327 | 289 | 995 | 1200 | 1328 | 1345 |
| formulas (122) | before | 451 | 667 | 746 | 1029 | 2577 | – | 3220 |
| | after | 456 | 594 | 548 | 868 | 2151 | – | 2348 |

A letter gains a quarter to a third in the thesis. On the longer edits the gain is lost in the noise of the machine.

**By parts** is built ([how](../architecture/typing.md#a-long-document-by-parts)), and gives the same pages and the same
PDF. It was built in two steps, and the first gained less than estimated above. What was estimated and what is measured,
in 226 pages, in seconds:

| | Estimated | First step | Now | As one source, now |
|---|---|---|---|---|
| a letter, all right | 0.3 | 0.55 | 0.30 | 0.54 |
| a numbered formula, its chapter right | 0.6 | not shown apart | 0.47 | – |
| a numbered formula, all right | – | 1.8 to 2.0 | 1.7 | 2.0 |

- The estimates added up times of Typst and of the reading of the places, each measured alone. No session was run.
- "First step" is two turns of the test of the budgets, with the 250 ms the session waits after a key, and with **every
  page drawn**: the test did not say which pages the window looks at, so a formula was charged some 0.75 s of pictures
  that no window asks for. The test now says it.
- "Now" and the last column are medians of twelve ([how](../speed.md#a-thesis-with-chapters)), less those 250 ms, which are
  waiting and not work. So the columns are not to be compared to the hundredth.

What the second step changed: the chapter in hand is sent before the others are laid out; the places are read again only
in the parts that changed; and a part is told of the others without their words, so a letter in a title or a formula in a
sentence has one part laid out, not all. A citation still has all the chapters that cite laid out again:
all is right no sooner than from one source, only its own chapter is.

The limit of 80 pages was assumed. Measured, the parts are ahead from the smallest document tried, 24 pages: they
start at about 20. Up to 86 pages it is a matter of 0.3 s at most.

An export was a whole typesetting by design ("the links of a PDF go by names only one run gives"). It need not be: once
each element has a name of its own, the file is the same, byte for byte.

**The runs Typst remembers stay ten.** Fewer save memory, as the trials said, but all the windows of decker share them:
six short runs in another document are enough to make Typst forget a thesis. Edits in the middle, letter / heading /
formula / citation:

| Pages | Runs remembered | Alone | MB | After six runs in another document |
|---|---|---|---|---|
| 225 | 10 | 469 / 3057 / 2239 / 2846 | 2607 | 531 / 3065 / 2448 / 3059 |
| 225 | 4 | 459 / 2938 / 2464 / 3076 | 1428 | **3443** / 5994 / 5190 / 5585 |
| 225 | 2 | 685 / 2884 / 2751 / 2842 | 1077 | **3593** / 5406 / 5787 / 5199 |
| 79 | 10 | 138 / 971 / 698 / 938 | 911 | 157 / 877 / 825 / 1004 |
| 79 | 4 | 142 / 922 / 714 / 880 | 518 | **1234** / 1898 / 1720 / 1997 |
| 79 | 2 | 202 / 966 / 813 / 881 | 387 | **1109** / 1760 / 1878 / 2312 |

Ten only moves the limit: more than ten runs elsewhere should have the same effect (not measured). Saving the memory
without this would take counting the runs of each document apart, which Typst's memory does not offer.

## A thesis of 300 pages, in ten chapters

The documents above have a chapter each four pages, or none. This one is as theses are written: 305 pages, nine
chapters of some 27 pages and an appendix, the Thesis layout (both sides of the sheet, numbers by chapter, running
heads), the lists of contents, figures and tables, 300 numbered formulas, 120 figures each in a file of its own, 60
tables, 600 notes, 1200 citations of 500 entries, 600 references to sections of any chapter before, and an index
(`decker-corpus/src/long/book.rs`: `book` in one file, `book-files` with each chapter in its own). `decker check` finds
nothing wrong in it, and the PDF is the same from one file or from eleven.

Measured on 25 December 2026, a load of 1.4 to 6.6, two turns. Each figure is the median over the two turns and three
places of the median of seven edits in a row; differences under a fifth mean nothing. Milliseconds, **the 250 ms the
session waits after a key included** where it says "right".

| | One file | Chapter files | One file, numbers wait | Chapter files, numbers wait | A chapter alone (26 pages) |
|---|---|---|---|---|---|
| Opening: first pages | 290 | 350 | 280 | 340 | 350 |
| Opening: all pages (range), [too much by a third](#why-the-opening-took-36-to-65-s) | 3600 to 6500 | 5400 to 6700 | 6200 to 6400 | 4400 to 5000 | 1000 |
| Any key, until it is on its page | 14 to 24 | 15 to 23 | 16 to 24 | 16 to 24 | 16 to 24 |
| Letter: all right | 570 | 580 | 580 | 540 | 360 |
| New section: its chapter / all right | 970 / 2210 | 1050 / 2650 | 1030 | 970 | 670 |
| Numbered formula: its chapter / all right | 770 / 1200 | 790 / 1150 | 830 | 840 | 520 |
| Citation: its chapter / all right | 920 / 2280 | 890 / 2140 | 890 | 960 | 670 |
| Update of the numbers after seven sections / formulas / citations | – | – | 1940 / 740 / 1240 | 1560 / 730 / 1760 | – |
| Save, after a letter | 21 to 33 | 21 to 30 | 20 to 22 | 28 to 29 | 5 to 9 |
| Memory once open, MB | 1030 | 1020 | 920 | 1030 | 150 |
| The most while writing, MB | 1180 | 1260 | 1220 | 1180 | 420 |
| After the 84 edits of the table, MB | 2670 | 2670 | 1420 | 1460 | 780 |

"While writing" is three times fourteen letters, a formula, fourteen letters, a citation, in one place. In the
browser, a letter takes 34 to 74 ms from the key to the frame painted with it, and the first page 0.8 to 1.1 s, the
loading of the app included (one run each).

What it says:

- **Chapter files change nothing to the speed** of the whole: they are how it is kept, not how it is typeset.
- **A chapter alone** opens in 1 s instead of some 4, takes a third of the memory, and has nothing left to follow.
- **Numbers that wait** halve what a section or a citation costs, and the memory of many edits.

### What was too slow, and is not any more

**A numbered formula had every chapter typeset again, though the numbers start again in each.** Typst counts by going
through all the formulas there are, so a new one in chapter 5 was asked about by all. A chapter is now told of the
formulas, figures and tables of the chapters it refers to only ([how](../architecture/typing.md#a-long-document-by-parts)).
By turns with the version before, until all is right: 1930 before and 1200 after in one file, 2030 and 1150 in chapter
files; a chapter is laid out 3 to 5 times in all, where it was 11 or 12. The pages and the PDF are compared with those of a whole
run after each kind of edit (`tests/parts.rs`).

It does nothing for a document whose formulas are numbered from the first page to the last: there every later number does
change.

### What is slow and stays

| What | Why it stays |
|---|---|
| A new section, a citation: 2 to 2.7 s until the other chapters are right | they do depend on it: a section moves the numbers other chapters refer to, a citation those of all the works after it. The chapter in hand is right after 1 s, and the numbers can wait |
| The chapter in hand: 0.8 to 1 s after something numbered | nearly every paragraph of the chapter prints a number that may have changed. It goes with the length of the chapter |
| All pages after some 4 s at the opening | the first ones are there after 0.3 s and can be typed in. The numbers take four rounds of the whole to settle, from nothing: see [what could be kept](#could-a-second-opening-use-the-first) |
| 2.7 GB after 84 edits all over the document | nobody writes so: with words between, it stays at 1.2 GB. See [the memory](#the-memory-after-many-edits) |

### Why the opening took 3.6 to 6.5 s

Two causes, the first of them a fault, now corrected.

- **The whole was typeset twice at the same time.** A program that waits for the pages (a script, an export to PDF, the
  measure itself) had the session typeset them on its own thread, though another thread was at it already. Both shared the
  processors and each took longer. The session now waits for the run that is going on, when it is of the document as it is
  (`worker/pages.rs`, `queue.rs`; `tests/settle.rs` counts the runs). A window that only opens a document never paid it:
  the PDF asked for in the first seconds after an opening or an edit did, and so did the table above.
- **The other programs of the machine.** The work is the same each time: 7.8 to 9.3 s of processor in every run, whatever
  the time on the clock.

| All pages, 305 pages | Time |
|---|---|
| before, a load of 6 to 8 | 4.9 and 5.8 s (two runs) |
| after, a load of 4 to 6 | 3.5 to 4.8 s in 19 runs of 21, half of them under 3.9 s; the two others 5.3 and 6.4 s. Four of the 21 were given a higher priority than the other programs, and were no faster |
| the CI's machine, which has nothing else to do (4 cores; the test of the budgets, which does not wait that way) | 3.3 s |
| the same test on the machine of the other lines, after, a load of 7 to 9 | 6.8 to 8.4 s (five runs) |
| after, held to one core | 8.3 s |

**The chapters do run at the same time**: ten layouts of 200 to 290 ms each, 2 to 2.9 s in a row, take 0.7 to 1.3 s on four
cores. A round ends with its longest chapter, and what comes before and after the rounds (some 0.6 s) is done in a row, so
four cores give 2 to 2.5 times one.

### Could a second opening use the first?

Looked at and **not built**. The rounds, on one core, take 2.1, 2.9, 2.0 and 0.3 s: nothing is known in the first, the
second has the references and the works, the third the pages that moved, the last what is left.

| What would be kept in the data folder | What it would save | Why not |
|---|---|---|
| The pages of each chapter as Typst has them, by its text and its settings | all four rounds | Typst has no way to write its pages to a file and read them back. It would be a format of decker's, to redo at each version of Typst |
| The pictures of the pages | the pages could be looked at after 0.3 s | 151 MB for these 305 pages. Nothing can be clicked or typed in on a picture, and the four rounds are still to be done before a key is right |
| How many pages each chapter had | the third round, perhaps: a quarter of the work, under 1 s (estimated, not tried) | the least of the three to build. It would be a file more that can be wrong, for a second nobody waits for: the first pages are there and can be typed in |

### The chapter the person goes to comes first

Built, on 25 December 2026. Until then a click in the outline of a thesis that was opening showed nothing before all the pages
were there.

What was thought of first, laying that chapter out before the others in each round, gains little: a chapter is right when
the rounds end, and they all take part in them. What is done instead is what the first pages have: some three pages from
the heading that was clicked are typeset by themselves, beside the rest, with the numbers and references of
the whole (`open/stretch.rs`; the counting is that of a chapter open alone).

| 305 pages, a section three quarters of the way clicked as soon as the first pages are there | Before | After |
|---|---|---|
| Until its page shows, with the caret on it (two runs) | 5.9 and 6.7 s: with all the pages | 0.29 and 0.17 s |
| Until all the pages are there | 6.3 and 7.0 s | 7.3 and 6.4 s |

(A load of 5 to 10.) The page can be typed in. Its number counts from 1 until the others come; the text does not
move on the screen then.

### The memory after many edits

Measured after the 84 edits of the table, in the same program (one run of each; "used" is what the program asked for and
did not give back, "held" what the system counts for it):

| | Used, MB | Held, MB |
|---|---|---|
| Opened | 910 | 920 |
| After the 84 edits | 2140 | 2770 |
| After a pause of 3 s; after a save | 2140; 2030 | 2770 |
| After 4, 8 and 12 letters more | 1520, 990, 850 | 2770 |
| The free memory asked back from the allocator (`malloc_trim`) | 850 | 1550 |

- **What decker uses comes back down**, below that of the opening, but by runs and not by time: Typst forgets what ten
  runs did not use. A pause forgets nothing, on purpose: the next letter would cost as much as an opening.
- **What Linux counts does not come down**: the allocator of the system keeps the freed memory to use it again. It does not grow
  either: twelve more edits took nothing more.
- **Once closed**: [below](#the-memory-once-a-document-is-closed).
- **Windows does give it back**: [below](#on-windows-and-with-another-allocator).

### The memory once a document is closed

A window that stays open all day opens and closes many documents. What stays was looked at on 25 December 2026 with an
allocator that notes who asks for each piece (one run each; 305 pages; "used", in MB):

| | Never edited | After 20 scattered edits | Three times in a row |
|---|---|---|---|
| Open | 870 | 1560 | 1560, 1575, 1590 |
| Closed, before | 780 | **1470** | 1460, 1480, 1490 |
| Closed, now | 215 | 410 | 410, 425, 435 |
| Closed, if Typst's empty tables were given back too | – | 60 | 60, 75, 85 |
| Closed, if all its tables were (see the note below) | – | 8 | 8, 8, 8 |

- **Most of it was what Typst remembers**, and nothing had it forgotten: that is done after each run, and a closed document has no
  more. The 510 and 220 MB measured first were with that already forgotten: the fault was larger than it looked. Now each open
  document says so (`InUse`, `decker-typeset/src/memory.rs`), and when one closes, what no other open document may use
  goes at once, on another thread. With no other, everything goes. With another that was typeset in the last ten runs, what is as recent
  as its own stays until its next runs, because Typst cannot say which document a result is of.
- **What is left is empty tables of Typst's**: the library that remembers for it (`comemo`) empties its tables and
  keeps their room, for the most that was ever in them. The next document uses that room again. Giving it back takes four
  lines in `comemo`, tried for the last line of the table and not kept: decker would have to carry a copy of that library.
- **So are the some 12 MB more at each opening and closing** of a thesis with 20 edits (1 MB for 60 pages with ten).
  They are tables of another kind in the same library, looked into with the allocator above, switched on once ten
  openings were past: nearly all that was added since was theirs, and nothing was decker's. With both kinds given back,
  8 MB are in use after each closing, the first or the twelfth. decker has no way to reach them.

#### A note for a report to Typst

Not sent: the owner may file it. It is about `comemo` 0.5.1, as Typst 0.14.2 uses it.

`comemo::evict(0)` forgets every result, but not the room they took. A program that stays open and compiles one large
document after another keeps it for good. In use after a document of 305 pages was compiled, edited in 20 places
(compiled after each) and dropped, with `evict(0)` after it; the same four times in a row in one process, in MB:

| | 1st | 2nd | 3rd | 4th |
|---|---|---|---|---|
| comemo 0.5.1 | 414 | 428 | 439 | 453 |
| with the call trees shrunk | 62 | 76 | 86 | 94 |
| with the accelerators dropped too | 8 | 8 | 8 | 8 |

With 60 pages and ten edits, twelve times in a row, the whole took 65 s with the accelerators dropped and 70 s without
(one run each): they are not missed.

1. **The call trees.** `CallTree::retain` (`tree.rs`) removes the entries, and `HashMap::retain` and `Slab` keep their
   capacity. Four lines at its end give it back, when less than a quarter of it is used:

   ```rust
   if self.edges.capacity() > 4 * self.edges.len() { self.edges.shrink_to_fit(); }
   if self.start.capacity() > 4 * self.start.len() { self.start.shrink_to_fit(); }
   if self.inner.capacity() > 4 * self.inner.len() { self.inner.shrink_to_fit(); }
   if self.leaves.capacity() > 4 * self.leaves.len() { self.leaves.shrink_to_fit(); }
   ```

2. **The accelerators.** `accelerate::evict` clears each map "while keeping the memory allocated". There is one map for
   each tracked value since the last eviction, tens of thousands for such a document, and a map is given to whichever
   value has its rank in the next compilation. So each map grows, one after the other, to the most that any value ever
   needed at its rank: that is what adds up from one document to the next. Dropping them does away with it:
   `vec.clear(); vec.shrink_to_fit();` in place of the loop. Tried so, at each eviction; dropping only the maps that are
   much larger than what was in them was not tried.

### On Windows, and with another allocator

An allocator is what a program asks for memory. decker uses the one of the system; mimalloc is a library in C that is often
quicker. Compared on GitHub's Windows machine, built as the installer is, on 25 December 2026: 305 pages, opened, 40 scattered edits, 12
letters, closed, then all of it once more in the same program. Three turns, each a program of its own, by turns with the other;
the range of the three. "Held" is what the task manager shows.

| | Windows's own | mimalloc |
|---|---|---|
| Opening, all pages: first / second time | 3.4 to 4.3 s / 3.3 s | 3.7 to 3.8 s / 3.5 to 3.6 s |
| One scattered edit, all right | 1.02 to 1.04 s | 1.01 to 1.07 s |
| One letter, all right (without the 250 ms of the wait) | 325 to 333 ms | **256 to 267 ms** |
| Held once open, MB | 915 | 960 |
| Held after the 40 edits | **2050 to 2090** | 2490 to 2500 |
| Held after the 12 letters | 1370 to 1580 | 1450 |
| Held once closed: first / second time | **530 to 560 / 580 to 625** | 790 to 800 / 970 to 990 |

- **The memory comes back on Windows**, during the letters and at the closing, which it does not on Linux.
- **mimalloc is not adopted.** It takes a fifth off the time a letter needs to be right everywhere, which nobody waits for (the
  letter itself is shown in 5 ms), and nothing off the rest. It holds a fifth more memory after many edits, and
  half more once the document is closed.

## Faults found on the way

Corrected since, each with a test (`kit/crates/decker-typeset/tests/chapters.rs`, `kit/crates/decker-host/tests/thesis.rs`):

- **A document with chapters and a table of contents or a list of works was refused whole** by Typst ("pagebreaks are
  not allowed inside of containers"), since the lists are written, 8 December 2026: a list stands in a block, so that a
  click on it is known, and its title is of level 1, which started a page from inside. So did a chapter someone added
  while changes are tracked, and one inside a quotation. The page is now asked for before the block. No test had both
  chapters and a list: the layouts decker comes with are those of papers, and none has chapters. The tests of what is
  printed go through those layouts; the thesis of the benchmark had none either.
- **Notes kept for the end were never printed**: only their marks were. The function that prints them was there since
  7 December, and nothing called it. The tests of these notes were those of the Word file, where Word prints them. They
  now come at the end, before the works, as in books and in the Word file.
- **A reference said "Equation 3" for the formula (3)**, but "Equation (1.1)" when numbered by section. It is now
  "Equation (3)", as in the Word file. The number alone (`-@eq:a`) has no brackets in either case: the text around it
  writes its own.
- **A reference to a chapter said "Section 1"**, where the Word file says "Chapter 1". It now does too.
