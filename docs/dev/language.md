# Language, locale and spell checking

**This is a design note**, kept for its reasons. All its steps are built except a "Today" button for
dates; the interface in other languages is in [translating](translating.md), and how the rest is made is in [languages and spelling](architecture/spelling.md). "What exists today"
below was true before the work. It settles how decker knows
the language of a text, what follows from it (hyphenation, quotes, the words decker
prints, spell checking), the language of the interface, and the locale conventions.

What exists today (December 2026):

- A document has one language: `Metadata::language` (`kit/crates/decker-doc/src/meta.rs`),
  written `language = "en"` in the TOML header of `document.md`. A presentation has the
  same key in `presentation.toml` (`decker-slides/src/format/records.rs`).
- The Typst template sets `text(lang: meta.language)` (`decker.typ`, line 449;
  `slides.typ`, line 48). `write/setup.rs::language` cuts `en-GB` to `en`: the region is
  lost.
- The printed words ("Figure", "Contents", theorem names) are in
  `kit/crates/decker-layout/words/{en,fr,de,es,it,pt}.toml`. `resolve(layout, language)`
  picks them; a layout can override "Figure" and "Table" (`model.rs`, captions).
- The Document panel offers six bare codes (`en`, `fr`…), no region.
- The interface has one table of words, `kit/apps/ui/src/words/en.ts` (760 lines).
- LaTeX export writes `\usepackage[french]{babel}`; LaTeX import reads babel's last
  option. Word export writes `<w:lang w:val="en-US"/>` in the default style; Word import
  ignores `w:lang`. pandoc reads and writes `lang:`. Typst import reads `#set text(lang:)`.
- **No spell checking** (parity gap 2).

The old Write (`crates/deck-spell`, `apps/deck-app/src-tauri/src/paper.rs`) had one:
`spellbook` 0.4 (pure Rust, MPL-2.0) reading Hunspell `.aff/.dic` files; English (US,
SCOWL license) and French (Grammalecte dictionaries 7.5, MPL-2.0) compiled into the
program; then the user's folder `dictionaries/`, then the system's (LibreOffice,
`/usr/share/hunspell`, `~/Library/Spelling`); a personal `words.txt`; "Ignore all" until
the app closed; red underlines; suggestions on right click. Its limits: one language per
document; the whole document walked again at every view; ignored words forgotten on
close and never shared with co-authors; one word list for all languages; nothing in
slides.

## 1. The languages of a text

**Document language.** Keep the key `language` in the header, but store a BCP 47 tag with
its region when the person gives one: `en-GB`, `en-US`, `fr`, `pt-BR`. decker only uses
the language and the region; a script part (`sr-Latn`) is kept and passed along. An empty
key means `en`. The special tag `zxx` ("no linguistic content") means: do not hyphenate,
do not check.

```toml
+++
title = "Waves in a shallow tank"
language = "en-GB"
+++
```

In the Document panel the list becomes the languages with their regions that decker has
something for (English US/GB, French France/Canada/Switzerland, German, Spanish,
Italian, Portuguese Portugal/Brazil), and "Other…" for a typed tag. A new document takes
the language of the system, if decker knows it; else `en-US`.

**Language of a passage.** Two places in the model, both optional, both `None` meaning
"as around it":

- a run of words: a field `language: Option<String>` of `CharStyle`
  (`decker-text/src/style.rs`) and a `StyleChange::Language`. Like a link, it is not a
  look: "Clear formatting" keeps it.
- a whole block: a field `language: Option<String>` of `BlockAttrs`
  (`decker-doc/src/block.rs`).

In `document.md` it is pandoc's own syntax, so pandoc reads it too:

```markdown
As Poincaré wrote, [« la pensée n'est qu'un éclair »]{lang=fr}.

::: {lang=fr}
Nous étudions les vagues dans un bassin peu profond.
:::

## Résumé {.unnumbered lang=fr}
```

A block that already has braces adds `lang=` to them (headings, theorems, figures);
another block is wrapped in `::: {lang=fr}` … `:::`. The language of a word is that of its
run, else of its block, else of the document.

**In Write**: Format menu → "Language of selection…" (a short list: the document's
language, the languages already used in the document, "Other…", "No language
(do not check)"). With a caret in one block and nothing selected, it sets the block. The
status bar shows the language at the caret; a click opens the same list.

**What follows from the language:**

| What | Follows | Where |
|---|---|---|
| Hyphenation, smart quotes, French spaces before `:;!?` | the language of the passage | Typst: the builder writes `#text(lang: "fr")[…]` for a run and `#set text(lang: "fr")` inside a block; `setup.rs` passes `region: "GB"` instead of dropping it |
| Spell-check dictionary | the language of the passage, with its region | section 2 |
| Printed words ("Figure", "Chapter", "References", "Abstract", theorem names) | the **document** language only | `decker-layout/words/*.toml`; a layout or journal may override |
| What decker writes until it is typed over ("New section" of slides, "term" in the index) | the **document** language | `new_section`, `new_term` in the same files |
| The red boxes in the place of what Typst refused | the **interface** language, as the window shows it now | `Call::Speak`, `in_a_box` in `decker-typeset/src/said.rs` |
| Bibliography terms ("and", "et al.", "edited by") and sorting | the document language | the CSL locale of Typst's bibliography (to verify that `text(lang)` selects it) |

The printed words stay where they are. Two words are missing and are added to every
`words/*.toml`: `and` (between the last two authors, for outputs that write it) and
`months` (twelve names, for a date decker writes itself). The date stays a free text
printed as typed; a "Today" button writes it in the document language
(`15 December 2026`, `15 décembre 2026`). The layout keeps the last word: an override in
`[layout.captions]` wins over the language's word, as today.

Rejected:

- **One language per document only** (as the old Write). Too weak for a paper with a
  French quotation or an abstract in two languages: every French word would be red.
- **A new block kind or a raw `#text(lang:)`** for a passage. Raw Typst is not seen by the
  checker or by the other outputs; a field on the existing types is read by all.

## 2. Spell checking

**Engine: `spellbook`** (pure Rust, MPL-2.0, already in the root `Cargo.lock` at 0.4.2;
MPL-2.0 is allowed by `deny.toml`). It reads the Hunspell dictionaries that LibreOffice,
Firefox and Linux use, and it gives suggestions. Small, no C toolchain, the same results
on the three systems.

Rejected:

- **`zspell`** (pure Rust, to verify: MPL-2.0). Less complete Hunspell support and
  suggestions than spellbook (to verify); no gain.
- **`hunspell` through C bindings** (`hunspell-rs`; Hunspell is MPL/GPL/LGPL, to verify).
  Needs a C++ build on Windows and macOS, foreign calls, harder packaging.
- **The system's checker** (macOS `NSSpellChecker`, Windows Spell Checking API; Linux has
  none of its own). Three code paths, each with platform code; two co-authors on two
  systems would see different red words.
- **The web view's checker.** It checks only text the web view holds in an editable
  element. decker's pages are typeset pictures; the keys go to a hidden `<textarea>`
  (`apps/ui/src/parts/Pages.svelte`) that holds nothing but the keys being typed. So it
  has nothing to check. It also cannot skip formulas or follow a passage's language.

**Dictionaries.** Bundled, compiled in with `include_str!`: **English US** (SCOWL),
**English GB** (SCOWL's `en_GB-ise`, to verify the license is SCOWL's), **French**
(Grammalecte 7.5, MPL-2.0; the old files move from `crates/deck-spell/dictionaries`). About
3 MB of text, less once compressed in the installer. Their license files go beside them
and into `THIRD-PARTY.md`. Others are added by the person: Settings → Spelling → "Add
dictionary…" copies a `name.dic` and the `name.aff` beside it into
`<config>/decker/dictionaries/` (`~/.config/decker` on Linux, `~/Library/Application
Support/decker` on macOS, `%APPDATA%\decker` on Windows). decker also reads, never writes,
the dictionaries already on the computer (LibreOffice's, `/usr/share/hunspell`), as the
old Write did. Order: the person's, then the system's, then the bundled. `fr-CA` takes
`fr_CA` if found, else `fr`. decker never downloads a dictionary. A language with no
dictionary is not checked, and the status bar says so once.

**Where it runs.** A new crate **`decker-spell`**: dictionaries, word splitting, the
rules of what is skipped. It knows `decker-text` but not sessions. The session
(`decker-session`) owns one checker per language in use, loaded the first time it is
needed, on the session's thread. After each operation it checks **only the blocks that
changed**, keeps the result per block in a cache keyed by (text, language), and loads no
dictionary on the typing path: a block whose dictionary is still loading is checked when
it is ready. A word's answer is also cached (the old `known` map).

**How results reach the window.** Not as diagnostics: there are hundreds of them and the
diagnostics list is sent whole each time. The `Delta` (`decker-session/src/open/pages.rs`)
gets a lighter field, `misspelt: Option<Vec<Misspelt>>` (`None` = unchanged), each one
`{ block, part, start, end }` in the offsets of `Position`. The window draws a red wavy
line under each range from the same geometry it uses for the selection. The word that
holds the caret while typing is not underlined. The problems list shows only a count.

**What is skipped:** formulas, code (blocks and `code` runs), raw Typst and LaTeX,
citation keys and `@label`s, labels, URLs and link addresses, words with a digit, words
in capitals (`DNS`, `PIV`), single letters, passages in `zxx`; and as known words: the
names and acronyms of `notations.toml`, the author names of `references.bib`, and the
authors in the title block.

**The person's actions** (right click on an underlined word, or `F7` for the next one):

| Action | Kept where |
|---|---|
| Up to 6 suggestions | not kept |
| Ignore once | in the session, until it closes |
| Ignore in this document | `spelling.txt` in the document's folder, one word per line, sorted: versioned with git, shared with co-authors |
| Add to my dictionary | `<config>/decker/words.txt`, one word per line, for every document |
| Language of this word / passage | the model (section 1) |

Settings → Spelling: underline misspelt words (on/off), the list of dictionaries found
and where, "Add dictionary…", open `words.txt`.

**Stage**: text boxes and notes are `Text` too; the same per-element check, the same
squiggles on the canvas, the language of `presentation.toml`. **Talk**: nothing.
**The source view** (CodeMirror): no spell checking at first. Later, the same ranges can be
mapped to the source with the map the source view already has.

**Budget** (to measure on the 300-page test document; spellbook figures to verify):

- loading a dictionary: under 200 ms, once per language, off the typing path;
- memory: under 30 MB per loaded dictionary;
- a keystroke: under 1 ms more on the session thread (one paragraph, about 150 words,
  most answers cached); typesetting is not delayed;
- opening a 300-page document (about 100,000 words, 15,000 different): under 0.5 s,
  in the background, the pages shown first.

## 3. The interface language

It is separate from the documents' languages: a French author may write in English. The
words stay in `apps/ui/src/words/`. A second language is a second table, `fr.ts`, of the
type `Words`, so the compiler lists every missing name; the English one says what each text
is (a label, a command, a hint…), the plural forms follow the language, and no sentence is
joined from pieces. French first, since the owner can check it. `words.ts` picks the table: setting "Language of the interface:
Automatic / English / Français", Automatic following the system (`navigator.language`, to
verify on WebKitGTK), kept with the other settings.

Diagnostics from Rust keep their English `message` (for the command line and the tests)
and their stable `code` (`citation.unknown`). Add to `Diagnostic` a field `values`
(name → text: the key, the label). The window looks up `diag.citation.unknown` (and
`.hint`) in the words table, fills its holes from `values`, and falls back to `message`
when the table has no entry. Rust errors that are not diagnostics stay in English.

Rejected: translating in Rust (a second table to keep in step, and the libraries would
need to know the person's language); a translation library such as Fluent (more to learn
for two languages).

## 4. Locale conventions

| Convention | Follows | Rule |
|---|---|---|
| Decimal mark and units typed in the text and in formulas | nobody | printed as typed; decker never rewrites `3.5` into `3,5` |
| Lengths and numbers in the inspector fields | fixed | stored and shown with `.` (`25mm`, `60%`); a `,` typed is read as `.` |
| Date printed in the document | the document | free text; "Today" writes it in the document language |
| Dates in the interface (versions, recovery) | the system | `toLocaleString`, as `Versions.svelte` does today |
| Sorting of bibliography | the document | the CSL style, through Typst |
| Sorting of the index, and of acronyms and symbols when the layout asks for the alphabet | the document | letters compared without case or accents; no full collation library (ICU collation data is large, to verify) |
| Paper of a new document | the system, once | Letter base in the US and Canada, else `A4 article`; then stored in the layout |
| Quotes, hyphenation, French spaces | the passage | Typst, section 1 |

## 5. Other formats

| Format | Read | Written |
|---|---|---|
| LaTeX | babel's main option (done); add `polyglossia` `\setdefaultlanguage`, `\setmainlanguage`; `\foreignlanguage{french}{…}`, `\textfrench{…}` → run; `otherlanguage` environment, `\selectlanguage` → blocks | `\usepackage[french,main=english]{babel}` with every language used; a run → `\foreignlanguage{french}{…}`; a block → `\begin{otherlanguage}{french}` |
| Word | `w:lang` of the default run style → document language (missing today); a run whose `w:lang` differs for a whole sentence or more → run language (Word marks stray runs, so shorter ones are dropped); `w:noProof` → `zxx` | default style as today; a run → `<w:lang w:val="fr-FR"/>`; `zxx` → `<w:noProof/>` |
| pandoc | `lang:` (done); `[…]{lang=fr}` and `::: {lang=fr}` (same syntax as `document.md`) | the same |
| Typst | `#set text(lang:, region:)` (add `region`); `#text(lang: "fr")[…]` → run | `text(lang:, region:)` as in section 1 |
| PowerPoint | `lang` of the text runs (`a:rPr lang`) → run language, the most common → presentation | `a:rPr lang` |

## 6. Plan

1. **Language in the model and in Typst.** `CharStyle::language`, `BlockAttrs::language`,
   their syntax in `document.md`, round-trip tests; `region` passed to Typst; the
   language list with regions; "Language of selection". Medium. `decker-text`,
   `decker-doc`, `decker-typeset`, `apps/ui`.
2. **`decker-spell`.** Port `deck-spell` onto `decker-text` texts: words, skip rules,
   bundled en-US/en-GB/fr, the folders, `words.txt` and `spelling.txt`. Medium. A
   cheaper model can do it from the old crate and the tests listed here.
3. **Spelling in the session.** Checkers per language, per-block cache, `Delta::misspelt`,
   queries (suggestions) and actions (ignore, add); the budget as a test. Medium.
   `decker-session`, `decker-host`.
4. **Spelling in the windows.** Squiggles, right-click menu, `F7`, Settings → Spelling;
   then Stage's text boxes and notes. Medium. `apps/ui`, `apps/write`, `apps/stage`.
5. **Conversions.** The table of section 5, one corpus case per line. Medium.
   `decker-convert`. A cheaper model can do it.
6. **Small words.** `and` and `months` in `words/*.toml`, "Today", Letter for US systems.
   Small. `decker-layout`, `apps/ui`. A cheaper model can do it.
7. **French interface.** `fr.ts`, the setting, `Diagnostic::values` and `diag.*` words.
   Medium (mostly translation, to be read by the owner). `apps/ui`, `decker-doc`.

**Left out for now:**

- *Grammar checking*: the usable tools (LanguageTool) are a Java server or an online
  service; too heavy.
- *Right-to-left scripts*: Typst sets them, but the caret, the selection and arrow keys
  in Write assume left to right, and would move the wrong way.
- *CJK*: the bundled fonts have no CJK glyphs (boxes are printed); the word splitter would
  take a whole sentence as one word, so these languages are not checked.

## 7. Questions for the owner

1. Bundle only English US, English GB and French (about 3 MB), others added as files?
   **Recommended: yes.**
2. Also use the dictionaries already on the computer (LibreOffice, Linux)?
   **Recommended: yes.**
3. Keep "Ignore in this document" in `spelling.txt` in the document's folder, shared
   through git with co-authors? **Recommended: yes.**
4. A new document's language: the system's, or always `en-US`?
   **Recommended: system.**
5. Translate the interface into French right after spell checking ships, or later?
   **Recommended: later** (after the parity gaps that block daily use).

## Decided (15 December)

The owner accepted the five recommended answers:

1. English (US), English (GB) and French are built in; other dictionaries are added as files.
2. The dictionaries already on the computer are used too (read, never changed).
3. "Ignore in this document" is kept in `spelling.txt` in the document's folder.
4. A new document takes the system's language.
5. The French interface comes later, not with spell checking.

## Done

**Step 1, language in the model and in Typst** (December 2026):

- `CharStyle::language` and `StyleChange::Language` (kept by "Clear formatting");
  `BlockAttrs::language`; the tag `zxx` is kept as any tag.
- `document.md`: `[words]{lang="fr"}`, `::: {lang="fr"}`, `## Title {.unnumbered lang="fr"}`.
  Differs from the note: the value is always quoted (`lang="fr"`, as every attribute decker
  writes); the reader accepts it with or without quotes, as pandoc does.
- Typst: `text(lang:, region:)` for the document (`meta.region`, also for presentations),
  for a block (wrapped in `text(...)`) and for a run. A script part of a tag
  (`sr-Latn`) is dropped; only language and region reach Typst.
- Commands: `Editor::set_block_language` / `Command::SetBlockLanguage` for a block; words
  use the existing `Restyle` with `StyleChange::Language`. Tests: round trips (property
  and examples), undo, the property test of random commands, the Typst source.
- The printed words still follow the document language only.
- Presentations: the runs of text boxes carry a language like any text; a text box has a
  `language` of its own (`ElementAttrs.language`, written as `text(lang:, region:)` around the
  element); the presentation's language reaches Typst with its region.
- Done for presentations: the engine is shared (`decker-session/src/spelling.rs`, generic over
  the owner and the place of a text); `slides/spell.rs` feeds it text boxes, placeholders, table
  cells, captions and notes, `slide_spelling.rs` tests it; Stage has squiggles on the slide and in
  the notes, the word menu, "Language of selection…", "Language of text box…", "Language of
  presentation…", the status bar, F7 and Shift+F7. Not checked: layouts and themes, footnote
  contents. Write has F7 too since 22 December (see "F7 in Write" below).
- Left for later steps: the language list with regions in the Document panel, "Language of
  selection", the status bar, the Word and LaTeX conversions (the Word reader sets no run
  language yet).

**Step 2, the crate `decker-spell`** (December 2026):

- `Folders` (the person's folder, the system's, built-in), `Folders::choose` (tag with
  region, language alone, usual region, any region), `Dictionary`, `words` (skip rules that
  depend on characters only), `Speller` (a dictionary per language loaded on first use,
  known words, `check`, `suggest`), `read_words` / `append_word` for `spelling.txt` and
  `words.txt` (sorted, one word per line, `#` comments).
- Differs from the note: English (GB) was not built in at first (it is now, see "English
  dictionaries" below). The Speller keeps no per-word cache (not needed at this speed; the
  session may add one). `check` takes plain text: the session must replace formulas, code
  and other non-language places by spaces before calling. spellbook reads UTF-8 files only;
  a system dictionary in another charset is treated as absent.
- Performance (release build, `kit/crates/decker-spell/tests/budget.rs`): loading English
  US about 9 ms, French about 37 ms (budget 200 ms); 100,000 words checked in about 25 ms
  (budget 500 ms); one paragraph of 150 words in about 0.05 ms. Memory was not measured.

**Step 3, spelling in the session** (December 2026):

- `decker-session/src/spelling.rs` (`Spelling`, one per open document) and
  `spelling_text.rs`. After a delta is built (so after typesetting, never while a key is
  applied) each text of each block (body, caption, cell, note) is compared with the copy kept
  at its last check; only a text that differs, or whose block language differs, is checked
  again. Per text, the places that are not language (formulas and every other atom, `code`
  runs, deleted tracked text) become spaces, the places of other languages too, and
  `decker-spell` is called once per language, so offsets are true. The language of a place is
  its run's, else its block's, else the document's (`en` when empty). `zxx` is not checked.
- Known words: names and acronyms of the notations, authors and editors of the bibliography,
  the title block's authors, `spelling.txt`, `words.txt`, and the words ignored once.
- `Delta::misspelt: Option<Misspellings>`: `whole` (the window forgets what it had), the
  `blocks` that differ from what the window was last told (`MisspeltBlock { block, words }`,
  each word `{ part, start, end }` in the offsets of `Position`; no words means the block is
  clean now), and `no_dictionary`, the languages with none, each said once. `ShowAll` makes the
  next one whole.
- Calls: `Suggest`, `ReplaceWord` (an ordinary `Replace` command, undoable), `IgnoreWordOnce`,
  `IgnoreWordInDocument` (appends to `spelling.txt`, written beside the file and renamed),
  `AddWordToDictionary` (`words.txt`), `SetSpelling` (on by default), `Languages`. The
  language of a selection or a block is set with the existing `Call::Run`.
- Differs from the note: the person's settings folder is not passed by the host at open:
  the session asks `decker_spell::settings_folder()` itself (`OpenDocument::use_settings_folder`
  overrides it, as the tests do). The word that holds the caret is not left out by the
  session: the window knows the caret and hides that one. A dictionary is loaded
  synchronously on the first check of a language (9 to 37 ms, once), inside the delta, not in
  the key. `spelling.txt` is read at open and on reload, and is not watched, so writing it
  cannot loop; a co-author's change is seen at the next reload. Presentations are checked
  like documents (their texts have another kind of place; to do with step 4).

**Step 4, spelling and language in the window of Write** (December 2026):

- Squiggles: the window keeps the misspelt ranges of each delta (`document/spelling.ts`, whole
  and partial reports, blocks cleaned) and draws a red wavy line under each from boxes the host
  gives (`Call::Squiggles { first, last }`, the same `Geometry::stretch` as selections, so a
  word that wraps has one box per line). The boxes are asked a moment (120 ms) after the last
  change, for the pages on screen and a half window around, and not at all when nothing is
  misspelt: nothing is asked for each key. The word the caret is in or touches is not drawn.
- Right click on a word moves the caret there (unless it is in the selection), asks `Suggest`
  once, and shows up to six suggestions, "Ignore once", "Ignore in this document", "Add to
  dictionary", then Cut, Copy, Paste and "Language of selection…". The menu key and Shift+F10
  open the same menu at the caret. There was no context menu in Write before: it is
  `parts/ContextMenu.svelte` (a plain list at a point), filled by `PageMenu.svelte`.
- Language: Format menu and palette have "Language of selection…", "Language of paragraph…" and
  "Check spelling"; the list (`LanguageMenu.svelte`) has "Same as document", "No proofing"
  (`zxx`), the languages of the document and the common ones. The status bar shows the language
  at the caret (the words', else the paragraph's, else the document's) and opens the same list;
  its "Spelling: on/off" switch is kept per person in the web view's storage
  (`settings/spelling.ts`), like the name.
- The Document panel offers English (US, UK), French (France, Canada, Switzerland), German,
  Spanish, Italian, Portuguese (Portugal, Brazil) and "Other…" with a typed tag; the tag is kept
  with its region.
- A language with no dictionary is said once in the status bar ("No dictionary for German (de):
  not checked.") with the folder to put one in (`Call::DictionaryFolder`), and can be hidden.
- Tests: the browser tests use the environment variable `DECKER_SETTINGS_FOLDER`, which
  `decker_spell::settings_folder` reads before looking at the system, so that the person's word
  list is a temporary folder.
- Differs from the note: no "Other…" in the language list of a passage (only in the Document
  panel); no F7 "next misspelt word"; no Settings page for spelling (the switch is in the status
  bar and the Format menu). Not in this step: Stage's text boxes (the session does not check
  presentations yet), the French interface, grammar.

**Step 5, languages through the conversions** (December 2026, `decker-convert`):

- One table, `decker-convert/src/languages.rs` (tested): BCP 47 tag, babel name, polyglossia
  name and variant, Word and PowerPoint tag. 31 languages and regions (English US, GB, AU, CA,
  NZ, French and Canadian French, German, Austrian, Swiss, Spanish, Italian, Portuguese,
  Brazilian, Dutch, Nordic, Slavic, Hungarian, Romanian, Catalan, Turkish, Latin). A tag that is
  not in the table is not lost inside decker; each format says what it does with it (below).
- LaTeX out: `\usepackage[others,main]{babel}` with the main language last,
  `\foreignlanguage{x}{…}` for words, `\begin{otherlanguage}{x}` for a block (a list item:
  `\foreignlanguage` inside the item). A language babel has no name for, and `zxx`, are
  written as no switch and reported once each in "what could not be written" (code
  `latex.language`); an unknown document language is written as `english` with the same
  report. LaTeX in: babel options (also the class options), `\selectlanguage`,
  `\foreignlanguage`, `otherlanguage` and `otherlanguage*`, and polyglossia
  (`\setdefaultlanguage[variant=]`, `\setotherlanguage`, `\text<lang>`, `\begin{<lang>}`).
- Word: the document language is the default of the styles (`w:lang` in `docDefaults`), a run
  or block whose language differs gets `w:lang`; `zxx` is `w:noProof`. Read back, a
  `w:lang` is tidied (`fr-FR` is `fr`, `en-US` is `en`, `fr-CA` and `pt-BR` are kept).
- pandoc Markdown: `lang:`, `[x]{lang=fr}`, `::: {lang=fr}` both ways. Typst project out:
  nothing to add (the typesetter's source already carries languages). Typst in: `#set text(lang:,
  region:)` anywhere, `text(lang: "fr")[…]` for words, blocks and `meta: ("language", "region")`.
  PowerPoint: `lang` and `noProof` on `a:rPr`, the presentation language is the one of most
  of the text when the file says none.
- Differs from the plan: LaTeX out is babel only (polyglossia is read, not written, as the
  engine decides which is installed); a block language written to Word comes back as the
  language of each run of the block, which is the same text; on reading Word, a stretch of
  fewer than four words in a language other than the document's is ignored (Word marks the
  language of a stray word by accident, and nobody wants a dozen foreign words from a typo);
  Portuguese with no region is Portugal in Word and PowerPoint (`pt-PT`), as in Typst; the
  pandoc importer used to drop the language of a block, and keeps it now. Not done: scripts
  (`sr-Latn`) in babel and Word, and mixed-language table cells in Word.

**Step 6, small words and paper by language** (December 2026):

- `decker-layout/words/<language>.toml`: English, French, German, Spanish, Italian and
  Portuguese, each complete (a test fails when a key is missing) with the names of the
  captions, parts, theorems, "References", "Contents", "Abstract", "Appendix", "Proof", the
  `and` of a list of authors (the running head and the title use it), the months and the date
  pattern (`decker_layout::date`, with `date_by_region` for the regions that order it
  otherwise, such as the United States). To add a language: copy `en.toml`, translate the
  values, add the file to `FILES` in `words.rs`; the header of `en.toml` says so. A name the
  person sets in the layout (`captions.figure_name`) still wins over the words.
- New documents only: `decker_layout::starting_for(locale)` gives the language and the base
  layout (US Letter in the United States, Canada, Mexico and the other places where Letter is
  used, A4 elsewhere; a language with no words is English). The window sends
  `navigator.language` in `Call::Create`; a document that already exists never changes.
- Differs from the note: Letter also for Mexico, Chile, Colombia and a few others, not only
  the United States and Canada. Number formats are not touched (the note does not ask).
- Left out: a "Today" button in the Document panel (it would use `decker_layout::date`; the
  panel has strings the macros work is editing, so it was not touched).
- English (GB): built in since 22 December (see "English dictionaries" below).

**English dictionaries** (22 December): SCOWL 2020.12.07, the release of the US one, from its
official archives (`third-party.md`). `en-GB` is `en_GB-ise` ("organise", "colour"), and the
registered BCP 47 variant `en-GB-oxendict` is `en_GB-ize` (the Oxford spelling "organize",
"colour", asked for by many journals): British academic writing uses both, so both are offered.
English (Canada) and (Australia) came in the same archives with the same license and are built
in too (about 550 KB each). `Folders::choose` tries a variant first (`en_GB_oxendict`), then
the region; the language lists of Write and Stage offer "English (United Kingdom, Oxford -ize)",
"English (Canada)" and "English (Australia)". New Zealand and others still take the US one.

**F7 in Write** (22 December): `Call::NextMisspelt { forward }` asks the session for the
misspelt word after the selection (F7) or before it (Shift+F7), as last checked, in the
document's order (blocks, then each block's texts, then the place): `Spelling::next_after`
(`spelling_document.rs`). Past the end it goes on from the start (and the other way), and
says so: the status bar shows "Went on from the start of the document." for a few seconds, or
"No misspelt words.". The window (`write/src/goto.ts`) selects the word, the caret at its
start, and opens the same menu a right click opens, with the suggestions. Stage keeps its own
search in the window (`slides/spelling.ts`): it already has the slides' order and the words,
and moving it to the session would not make it shorter. Stage does not open the menu after F7.
