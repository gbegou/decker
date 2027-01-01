# Translating the interface

What decker says can be translated without touching the code. Each language is one file,
[`kit/apps/ui/src/words/languages/fr.po`](../../kit/apps/ui/src/words/languages/fr.po) for French, in the gettext format
that [Poedit](https://poedit.net) and most translation programs open. A text editor does too.

## Add a language

1. Find the code of your language: `de` for German, `pt-BR` for Portuguese in Brazil.
2. In `kit/apps`, run `npm ci` once, then `npm run words:update -- de`. It writes `languages/de.po`, with nothing translated yet.
3. Decide how you say decker's own words, and write that down in `docs/dev/glossary-de.md`: copy the
   [French one](glossary-fr.md) and change its right-hand columns.
4. Translate the `msgstr` lines, in any order. What is still empty shows in English.
5. Run `npm run words:check -- de`, then [start decker Write from the code](building.md#running-decker-write-while-working-on-it):
   the language is in the list on the start screen.
6. Send the two files. There is no list to add your language to, and no code to write.

You don't have to finish. A file with the menus done is worth sending.

## An entry

```po
#. command
#: review
msgctxt "acceptAll"
msgid "Accept all changes"
msgstr "Accepter toutes les modifications"
```

- `msgid` is the English, `msgstr` your translation. Change only that one.
- `#.` says what the text is. The kinds are those of [the words of the interface](wording.md): a `command` is in a menu or
  on a button, a `label` is beside a field, `help` shows when the mouse rests on a command.
- `#:` says where it is from. The ones that end in `.rs` are sentences of the Rust code: problems, reasons, and the
  names of the steps to undo, what a command prints in a terminal, the menu of a Mac. They have no `msgctxt`.
- The names that start with `installer.` are said by the Windows installer.
- A name that ends in `@slides` is the same text where it speaks of a presentation.
- A line that starts with `# ` is yours, for a note to the next translator. The update keeps it.

**Holes.** `{name}` is filled in while decker runs. Your translation needs the same ones, in any order. `{count}` is always a number, and
`{app}` the name of an app ("decker Write"):

| English | French |
|---|---|
| `Exported to {path}` | `Exporté vers {path}` |
| `{count} {count\|page\|pages}` | `{count} {count\|page\|pages}` |
| `{count} not added` | `{count} non {count\|ajouté\|ajoutés}` |

**One or several.** `{count|page|pages}` picks a word by the number: the first for one, the second for the rest. Your
language decides what counts as one, so French says "0 page". You can use it with any number in the sentence, even
where English doesn't. A language with more forms lists them all, in this order, without those it lacks: zero, one, two,
few, many, other. Polish has `{count|strona|strony|stron|strony}`.

**Gender and elision.** There is nothing for them: the name in a hole may be anything. Turn the sentence round.
"`{name}` was deleted" can be "`Supprimé : {name}`", and "the changes to `{name}`" can put the name between quotation marks.

## Check it

| In `kit/apps` | |
|---|---|
| `npm run words:check -- fr` | lists what isn't translated, and where the English changed since |
| `npm run words:check` | the check of every language; it fails when the holes of a translation aren't those of its English |
| `npm run words:update -- fr` | adds the new texts, drops those that are gone, and marks the ones whose English changed |

A marked text has a line `#, fuzzy` and one with the old English. Correct the translation if it needs it, then delete
those two lines. Poedit does it when you confirm the text.

The continuous integration fails on wrong holes and never on a missing translation: whoever changes an English text
doesn't have to speak your language. A translation goes on showing when its English has changed, if its holes still fit.
A Rust sentence that was reworded shows in English until the update is run: the update finds its old translation by the words
the two have in common, and marks it like the others.

## Tone

Write what a program in your language says, not what the English says word for word.

- Look up the usual word first, in LibreOffice for menus and in Zotero for bibliographies, in your language.
- Give one word to one thing, the one in your glossary, everywhere.
- Keep it as short as the English. A label that is much longer may be cut; look at it in the program.
- Speak to the reader the way your language does in software. French says *vous*, and names a command by its infinitive.
- Leave alone what a person types or reads elsewhere: `.bib`, `author:roe`, `$x^2$`, `Ctrl`, the names Typst, LaTeX, Zotero,
  and decker's own, in lower case even at the start of a sentence.
- A menu named in a sentence has the name it has in your menus: `Insertion ▸ Bibliothèque de références`.

French spaces and apostrophes are put right by `words:update`: type ordinary ones. To have the same for your language,
add it to `SIGNS` in [`translations.mjs`](../../kit/apps/words/translations.mjs).

## How it works

English is in the code, in the tables of `kit/apps/ui/src/words/`, and is what shows when a translation is missing. A
window loads the file of its language and nothing else. `say("acceptAll")` finds the translation by its name. A Rust sentence
arrives whole and in English, so that the logs and the assistants all have the same one; `told()` finds
the entry it was made from ([`catalog.ts`](../../kit/apps/ui/src/words/catalog.ts)), and translates the parts in its holes the same way.

**Without a window**, the crate [`decker-words`](../../kit/crates/decker-words/src/lib.rs) does the same in Rust, from the same
files, which are inside the program: for the commands in a terminal, the menu of a Mac and the box that says a window can't open.
A command prints with `tell!` or `told()`, and a number with its noun with `counted`, which gives both forms whole. What
another program reads (`decker host`, `decker mcp`, `decker serve`) is always in English. `DECKER_LANGUAGE` goes before the
person's choice, for scripts and tests.

**The Windows installer** has its English in [`windows.nsi`](../../kit/installer/windows.nsi). `windows.mjs` writes the other
languages for it, those NSIS knows, and Windows' own language chooses. The names of file types stay in the language they were
installed in.

**Why gettext.** The file keeps the English beside each translation, so a program can tell that it changed, and a translator
needs nothing else open. Translators know the format, and Poedit and Weblate read it. TOML or JSON would be a little
nicer to read but have neither. Fluent handles gender better, but few people know it and it has no such editor.
The one thing we do our own way is the plural: it stays inside the text, because gettext's own needs a second
form of entry for one word in a sentence, and can't have two numbers in one.

**The language shown** is the first of the system's that decker has, or the one the person chose: on the start screen, in
**File, Settings…**, in the options of decker Library or in the help of decker Talk. It is kept in `settings.toml` for all
four programs, and changes at once. It has nothing to do with [the language of a document](architecture/spelling.md).

**Rust sentences are found by reading the code** ([`rust.mjs`](../../kit/apps/words/rust.mjs)). A new one that starts with a capital and
has a few words needs nothing. A piece of a sentence ("the disk is full") must be listed in
[`rust_fragments.txt`](../../kit/apps/words/rust_fragments.txt), and the window must show it through `told()`. The reasons why
a formula could not be converted are found by the code too (`REASON`).

The macros of an extension keep their translations in the extension: `translated` and `[words.fr]` in its `extension.toml`
([Words of a macro](architecture/extensions.md#words-of-a-macro)). Those of Exams use the same [glossary](glossary-fr.md).

## Still in English

- the help of the commands (`--help`) and what is wrong with their arguments: the library that reads them writes half of it itself, in English
- the assistants' tools
- `decker doctor`, `decker diagnose` and logs, which are sent to the developers
- the words the search of commands also finds ("print" for *Export as PDF*)
- the messages of Typst about code
- the manual
