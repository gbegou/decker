# Languages and spelling

Which language a word is in, and what follows from it.

The language of a text is a BCP 47 tag with its region (`en-GB`, `fr`), in three places, the
nearest winning: the document (`Metadata::language`, written `language = "en-GB"` in the
header of `document.md`), a block (`BlockAttrs::language`, written `lang="fr"` among the
braces of the block or in a `::: {lang="fr"}` wrapper) and a run of words
(`CharStyle::language`, written `[words]{lang="fr"}`). The tag `zxx` means "no language, do
not check". A run's language is not a style: "Clear formatting" keeps it, as it keeps a
link. It is set with `StyleChange::Language` (command `Restyle`) for words and
`Editor::set_block_language` (command `SetBlockLanguage`) for a block; both undo as any
edit. The typesetter writes `text(lang:, region:)` for the document (`setup.rs`), a block
(`blocks.rs`) and a run (`inline.rs`); the region is no longer dropped. The words decker
prints ("Figure", "Contents", the "and" of authors, months) follow the language of the document
(`decker-layout/words`, six languages, how to add one in `en.toml`); a name set in the layout
wins. A new document takes its language and paper from the system's locale
(`decker_layout::starting_for`, sent by the window in `Call::Create`). Every conversion in
`decker-convert` keeps the languages of the document, blocks and words through one table
(`languages.rs`: babel, polyglossia, Word); an unknown tag is reported where a format cannot
write it. Presentations get the region too; their text boxes carry runs with
languages like any text. The design is `docs/dev/language.md`.

`decker-spell` knows nothing of sessions or windows: given a Hunspell dictionary (found in
the person's folder, the system's, or the built-in ones), it answers `check(text, language)`
with the ranges of misspelt words, `suggest`, and reads and appends the two word lists
(`spelling.txt` of a document, `words.txt` of the person).

The session (`decker-session/src/spelling.rs`) does the rest. It keeps, for each text of
each block, the text as last checked and the misspelt ranges; when a delta is built, only the
texts that differ are checked again. What is not language (formulas and other atoms, code,
deleted text, other languages) is blanked first so that offsets stay true. The delta carries
`misspelt`: only the blocks whose result differs from what the window was last told, as
ranges of `Position` offsets, plus the languages that have no dictionary (said once). The
window draws squiggles from the geometry it already has. Questions and actions are calls
(`Suggest`, `ReplaceWord`, `IgnoreWordOnce`, `IgnoreWordInDocument`, `AddWordToDictionary`,
`SetSpelling`, `Languages`, `Squiggles`, `DictionaryFolder`; `decker-host/src/spelling.rs`).
Presentations use the same engine (`Checker`, generic over the owner and the site of a text):
`slides/spell.rs` feeds it the text of boxes, cells, captions and notes, and the slides delta
carries `misspelt` addressed by slide, element and part. The same calls serve both kinds: `Suggest`
and `ReplaceWord` take a `SpellPlace` (a document position or a slide site), the host routes by the
kind of the open session, and `Squiggles` for a presentation means slide ranks.

The window of Write keeps the reported ranges (`apps/ui/src/document/spelling.ts`, `spell.svelte.ts`)
but not their geometry: a moment after the pages change it asks `Squiggles` for the boxes of the
misspelt words on the pages it shows (the same `Geometry::stretch` as a selection), and draws them
in `Pages.svelte`, leaving out the word the caret touches. Right click and the menu key open
`PageMenu.svelte`; the languages are chosen in `LanguageMenu.svelte`. The environment variable
`DECKER_SETTINGS_FOLDER` replaces the person's settings folder (word list, dictionaries), for tests.
