# Glossary

Some everyday words mean something precise in decker. If you wonder what an edition is, or how a version differs from a
variant, look here. Each word has a short explanation and a link to the page that says more.

[Acronym](#acronym) · [Alt text](#alt-text) · [Anonymous copy](#anonymous-copy) · [Answer booklet](#answer-booklet) ·
[Answer key](#answer-key) · [Answer space](#answer-space) · [Assistant](#assistant) · [Audience window](#presenter-view) ·
[Bank](#question-bank) · [Base layout](#layout) · [Bibliography](#entry) · [Block](#block) · [Build](#build) · [Caption](#caption-and-credit) ·
[Chapter file](#chapter-file) · [Citation](#citation) · [Citation key](#citation-key) · [Click](#click) ·
[Companion files](#document-folder) · [Computed value](#computed-value) · [Conflict](#conflict) · [Credit](#caption-and-credit) ·
[Cross-reference](#cross-reference) · [Definitions file](#definitions-file) · [.dkl, .dks, .dkw](#dkw-and-dks) ·
[Document folder](#document-folder) · [Draft](#draft) · [Edition](#edition) · [Element](#element) · [Entry](#entry) · [Every slide, Everything](#edition) ·
[Extension](#extension) · [Handout](#talk-and-handout) · [Keyword](#keyword) · [Label](#label) · [Layout](#layout) ·
[Library](#your-library) · [List of symbols](#symbol) · [Macro](#macro) · [Manager](#manager) · [Named value](#named-value) · [Notation](#notation) ·
[Notes](#notes) · [Outline](#outline) · [Panel](#panel) · [Placeholder](#placeholder) · [Poster frame](#poster-frame) ·
[Presenter view](#presenter-view) · [Problems](#problems) · [Properties](#panel) · [Proposal](#proposal) · [Receive](#send-and-receive) · [Section](#section) · [Send](#send-and-receive) ·
[Shared place](#shared-place) · [Show in](#show-in) · [Solution](#solution) · [Source](#source) ·
[Speaker notes](#notes) · [Strip](#strip) · [Subfigure](#panel) ·
[Summary](#summary) · [Symbol](#symbol) · [Tag](#tag) · [Talk](#talk-and-handout) · [Template](#template) · [Theme](#theme) ·
[Tracked change](#tracked-change) · [Values file](#values-file) · [Variant](#variant) · [Version](#version)

## Editions and exams

### Edition

A copy of your work for one kind of reader, such as the client or your team. You keep a single file, and each edition
prints what its reader should see. *Everything* leaves nothing out; for slides, it's called *Every slide*. See [Editions](editions.md).

### Tag

A word you make up, such as `in-house`, and put on whatever isn't for everyone. An edition prints what has one of its
tags, and everything that has none. (**Accessibility tags** in the PDF options are something else: they help screen
readers. To find an entry or a notation, you give it [keywords](#keyword).) See [Editions](editions.md).

### Show in

The command that puts tags on a paragraph or a slide. Type `in-house` there, and only the editions that show this tag will
have it. If you give several tags, an edition needs to show only one of them. In the file, this is written `only`.
See [Say who gets a block](editions.md#say-who-gets-a-block).

### Talk and handout

The two editions every presentation has. You present the talk and print the handout. A backup slide can be in the
handout only, for example. See [Who sees a slide](stage/slides.md#who-sees-a-slide).

### Draft

A slide you're not ready to show. It stays in decker Stage, out of the talk and the handout. Only the edition *Every
slide* prints it. See [Who sees a slide](stage/slides.md#who-sees-a-slide).

### Variant

The same document with other numbers, usually an exam, so that neighbors can't copy from each other. An edition chooses
which parts to print; a variant changes the numbers. You can combine them: *Answer key B* is the edition *Answer key* with variant B's
numbers. See [Make variant B](write/exams.md#make-variant-b).

### Solution

A block that answers the question above it. It has the tag `solution` without you typing it, so it stays out of your
files until you ask for it. See [Write a solution](write/exams.md#write-a-solution).

### Answer space

Room under a question for the student to write: lines, blank paper, a box or squares. It can carry the question's
points. See [Leave room for the answers](write/exams.md#leave-room-for-the-answers).

### Answer booklet

An edition with the answer spaces alone, each with its question number, to hand out beside the questions. If you'd rather have
everything in one, print the *Paper with answer spaces*. See [Print an answer
booklet](write/exams.md#print-an-answer-booklet).

### Answer key

The copy with the solutions, for whoever marks. A [citation key](#citation-key) is something else: a name in your
bibliography. See [Start an exam](write/exams.md#start-an-exam).

### Question bank

An ordinary document where you keep questions to use again. When you pick one, decker copies it into your exam, with its
solution and its values. See [Pick questions from a bank](write/exams.md#pick-questions-from-a-bank).

## Documents

### Block

Something that stands by itself in a document: a paragraph, a heading, an equation, a figure, a table.

### Chapter file

One chapter of a long document, saved in a file of its own. You still see one document. See [A thesis in chapter
files](write/chapters.md).

### Template

A document that **File, New from template** copies to start yours, such as a report, a letter or an exam. See
[Start from a template](macros.md#start-from-a-template).

### Layout

In decker Write, how your pages look: paper, margins, fonts, numbering. You start from a **base layout**, such as a journal's,
**Thesis** or **Book**, and change what you like. In decker Stage, a layout is a type of slide,
such as "Title and content". See [Page layout and journals](write/layout.md) and [Layouts and themes](stage/layouts.md).

### Label

A name for a figure, a table, an equation or a section, such as `fig:tank`. It never prints: cross-references use it.
See [Labels](write/references.md#labels).

### Cross-reference

A pointer to something in your document, such as "Figure 3". decker keeps the number right. A pointer to somebody else's
work is a [citation](#citation). See [Cross-references and citations](write/references.md).

### Caption and credit

The caption says what a figure shows, and the credit says who made the picture. decker can store both with the picture, so they
come along when you use it again. You can also choose [how captions look](write/layout.md#captions-and-cross-references). See
[Picture captions and credits](write/figures.md#picture-captions-and-credits).

### Alt text

What a picture shows, in words, for people who can't see it. A screen reader reads it aloud. It isn't the caption, which
everyone reads. See [A figure](write/figures.md#a-figure).

### Outline

Your headings, listed on the left in decker Write. On a slide, an outline lists your sections. See
[Writing](write/writing.md) and [Adding and moving slides](stage/slides.md#adding-and-moving-slides).

### Source

Your document as plain text, the way decker saves it. You can read and edit it beside the pages with **View, Source**.
See [Writing in the source](source.md).

### Panel

The column on the right where you change what you've selected. **View, Properties** shows or hides it. In a figure with
several pictures, each picture is called a panel too, (a), (b)…, or a **Subfigure** in the caption settings. See [Writing](write/writing.md) and [A figure](write/figures.md#a-figure).

### Problems

What decker thinks you should look at: a cross-reference to a figure you deleted, a formula it can't read, a question
without points. The list is under **View, Problems**. See [When something goes wrong](trouble.md).

## Science

### Entry

One item in your bibliography, which is the list of works you can cite: an article, a book, a thesis. See [The bibliography](write/bibliography.md).

### Citation

The mark in your text that points to an entry. It prints as "[3]" or "(Nelson, 1986)", depending on your citation style.
See [Citing](write/bibliography.md#citing).

### Citation key

The short name you cite an entry by, such as `nelson1986`. It never prints. An exam's
[answer key](#answer-key) is something else. See [Citation keys](library/bibliography.md#citation-keys).

### Keyword

A word you give an entry or a notation, so you can find it later. It changes nothing in what you print; for that, use a
[tag](#tag). See [Keywords](write/bibliography.md#keywords).

### Summary

Your own notes on a paper, kept in your library. They aren't printed. See
[Summaries](library/bibliography.md#summaries).

### Notation

A symbol with a name, a meaning and units. You type `amplitude`, and decker prints *θ₀*. See [Notations and
acronyms](write/notations.md).

### Symbol

What a notation prints: *θ₀* in the example above. The **List of symbols** shows every notation you used, with its
meaning. See [Notations and acronyms](write/notations.md).

### Acronym

A short form that decker spells out the first time you use it. See [Notations and acronyms](write/notations.md).

### Named value

A number you name once and use everywhere. `val.D1` prints 0.250 m in your text, your tables and your formulas. See
[Named values](write/values.md).

### Computed value

A named value that decker works out from others. Type `= pi * D1^2 / 4`, and the area follows the diameter. See [Let
decker compute a value](write/values.md#let-decker-compute-a-value).

### Values file

The file with your named values, `values.toml`. A variant has one of its own, such as `values-B.toml`, with only the numbers that
change. See [Make a variant](write/values.md#make-a-variant).

### Your library

The one `.bib` file, or the one notations file, that you use for all your documents. If you've used other programs, you
may call it your master library. A document keeps its own copy of what it takes from there, so your co-authors don't
need your library. See [Your bibliography library](library/bibliography.md) and [Your notation
library](library/notations.md). You can also keep the pictures you use often in a folder: see [Your picture
library](library/pictures.md).

### Manager

The window where you edit a document's bibliography, or its notations and values. **View, Bibliography** and **View,
Notations** open them. Your library has windows of its own, in decker Library. See [The
bibliography](write/bibliography.md).

### Definitions file

`definitions.typ`, a file for your own Typst functions. You only need it if you write Typst. See [Your own
definitions](write/typst.md#your-own-definitions).

## Slides

### Element

Anything you put on a slide: a text, a picture, a formula, an arrow, a chart. See [What goes on a
slide](stage/elements.md).

### Theme

The fonts, colors, background and logo that all your slides share. Layouts are made on a theme. See [Layouts and
themes](stage/layouts.md).

### Placeholder

A dashed box where a layout expects your title or your text. An empty one says "Click to add a title", and your audience
never sees it. See [Layouts and themes](stage/layouts.md).

### Poster frame

The still picture that stands for a video where it can't play, as in a PDF. See [What goes on a slide](stage/elements.md).

### Strip

The column of small slides at the left in decker Stage. See [Slides](stage/slides.md).

### Section

In a presentation, a group of slides with a name. In a document, a section is what comes under a heading. See
[Sections](stage/slides.md#sections).

### Build

Something that changes on a slide while you talk: an element appears, moves or changes color. PowerPoint calls it an
animation. See [Builds](stage/builds.md).

### Click

One press on the arrow key, the mouse or your clicker while you present. A slide with three clicks takes three presses
before the next one comes. Several builds can share a click. See [Builds](stage/builds.md).

### Notes

On slides, what you'll read while you present; your audience doesn't see them. The full name is **Speaker notes**. In a
document, notes are footnotes. See [Speaker notes](stage/slides.md#speaker-notes) and
[Footnotes](write/writing.md#footnotes-contents-index).

### Presenter view

Your own screen during a talk, with the current slide, the next click, your notes and the time. Your audience sees only the
slide, in the **Audience window**. See [Presenting](talk/presenting.md).

## Working with others

### Version

Your document as it was when you clicked **Save version**, to compare with or go back to. Ctrl+S saves the file without
making a version. For the same exam with other numbers, see [variant](#variant). See
[Versions](write/versions.md#versions).

### Shared place

The folder or git repository where your copy and your co-authors' copies meet. See [Working with
others](write/versions.md#working-with-others).

### Send and receive

**Send** puts your changes in the shared place. **Receive changes** brings in the others', as tracked changes. (**Send
to library** is different: it copies an entry, a notation or a picture to your own library.) See [Working with
others](write/versions.md#working-with-others).

### Tracked change

An edit that stays marked, with its author's name, until someone accepts or rejects it. See [Tracked
changes](write/review.md#tracked-changes).

### Conflict

A place where you and a co-author changed the same words. decker keeps both until you choose. See [When you both changed
the same thing](write/versions.md#when-you-both-changed-the-same-thing).

### Anonymous copy

A copy for a blind review. When you export, **Hide authors** takes the names off the page, and **Anonymous file** takes
them out of the file's properties. You need both, and decker doesn't look for names in your text. See [For a blind
review](write/export.md#for-a-blind-review).

### Assistant

An AI program, such as Claude Code or Cursor, that you've connected to decker. It edits your document when you ask, and
you can undo what it does. See [Working with an AI assistant](assistant.md).

### Proposal

A change that waits for your yes, usually from an assistant. It's shown as a tracked change, or beside the entry in your
library. See [Tracked changes](write/review.md#tracked-changes).

## Files

### .dkw and .dks

A document (`.dkw`) and a presentation (`.dks`). Each file holds everything it needs: text, pictures, bibliography and
versions. A `.dkl` file has layouts and themes, but no slides. See [Files and formats](files.md).

### Document folder

The same document as an ordinary folder. The text is in `document.md`. Its companion files sit next to it:
`references.bib` for the bibliography, `notations.toml`, `values.toml`, and the pictures in `figures`. See [A folder
instead of a file](files.md#a-folder-instead-of-a-file).

### Macro

A small Python program that works on the document you have open. See [Macros](macros.md).

### Extension

A folder that adds macros and templates to decker for one kind of work, such as exams. See [Extensions](macros.md#extensions).
