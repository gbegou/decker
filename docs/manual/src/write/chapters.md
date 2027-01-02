# A thesis in chapter files

You can keep each chapter of a long document in its own file. You still see and write one document, with one set of
page numbers, cross-references and exports, and one bibliography. The difference is on disk: decker only saves the
chapters you changed, so two people can write two chapters without touching the same file.

![A document with its chapters in files](../images/write-chapters.png)

## Start a thesis

1. On the start screen, make a new document. In **View, Document and layout**, choose the
   [**Thesis**](layout.md#writing-a-thesis-or-a-book) layout.
2. Choose **File, Save as folder…** if you want to see the chapter files. A `.dkw` file works as well: the same files
   are inside it.
3. Type your chapter titles as **Heading 1**, and add **Insert, Table of contents** at the start. You don't need
   to add the bibliography: decker prints it at the end.
4. Turn on **Edit, Keep chapters in files**, then save.

The folder now contains:

| | |
|---|---|
| `document.md` | the title block, the layout, anything before the first chapter, and the chapter list |
| `chapters/tank.md` | one chapter, named after its label or its title |
| `references.bib`, `notations.toml`, `figures/` | what all the chapters share |
| `chapters/.places` | the page each chapter starts on, so that one opened or built alone has the right page numbers. decker writes it. If a page number looks wrong, delete this file: it comes back with the right pages |

A chapter runs from one Heading 1 to the next. The bibliography, the index and any other lists at the end stay in
`document.md`. So does a chapter you add later, until you choose the command again.

## Split a document you have

- **All of it**: choose **Edit, Keep chapters in files**. The command has a check mark when every chapter has its own
  file. Choose it again to put them all back in the main file.
- **One chapter**: right-click it in the outline and choose **Keep in own file** or **Keep in main file**. Chapters
  with their own file have a small page icon next to the title.
- **Rename a file**: put the cursor in the chapter's heading and change **File name** in the panel. If you only change
  the chapter's title, the file keeps its name.

The files change when you save, and you can undo any of this. It isn't only for theses: in a paper, each section
counts as a chapter.

**View, Source** still shows the whole text. At the top, it says which file the cursor is in.

## Open one chapter alone

In a long thesis, a window with just one chapter opens and types as fast as a short paper.

Put the cursor in the chapter and choose **Edit, Open chapter alone**, or right-click it in the outline. decker reads
the chapter from its file, so if you have unsaved changes it asks to save them first. You can also open
the chapter file (`chapters/tank.md`) directly, without opening the thesis.

Sections, equations and figures keep the numbers they have in the thesis, and **@** offers labels from the other
chapters too. If something in another chapter isn't in that list, it has no label yet: open its chapter and give it one.
Page and line numbers are the ones from the last time you had the whole thesis open.

- **Saving** writes this chapter only. If the thesis is open too, its window shows what you saved. **Edit, Undo** there no
  longer takes back older changes to this chapter: undo them in the chapter's own window.
- **Some things belong to the whole thesis**, so you change them in the main document: the title block, the layout,
  tracked changes, file names, and any label another chapter refers to. **File, Open main document** takes you
  there.
- **Exports ask what you want**: **Chapter only**, or **Whole document**, with this chapter as you see it now and the
  others as you last saved them. A chapter exported alone keeps its numbers from the thesis.
- **To use the chapter elsewhere in decker**, open it: you can't import a chapter file, because its pictures and its
  bibliography are with the thesis.
- **File, Close** closes this window. The thesis stays open in its own.
- **Versions** you save here cover the whole thesis, but **Restore** only brings back this chapter. If you've deleted
  one of its pictures since, restore the version in the main document to get the picture back.

You can also work on a single chapter from the [command line](../command-line.md#pdf), from
[Python](../python.md#chapters-in-files) or with an [assistant](../assistant.md#a-session).

## Give a chapter to a co-author

Each of you has a copy of the whole thesis and writes in your own chapter.

- **With Send and Receive changes** ([working with others](versions.md#working-with-others)): share the thesis like any
  other document. Your co-authors' edits arrive as tracked changes, whichever chapter they're in. If you both changed
  the same words, decker counts those places and tells you which chapter files they're in.
- **With git, or another editor**: each chapter is a Markdown file ([how to write one](../source.md)). Give picture paths
  from the thesis folder (`figures/tank.png`), not from `chapters/`.

If a chapter file changes while you have the thesis open, decker reads it again and leaves the rest of your work alone.
If it's the chapter you're writing in, decker asks you first.

## Keep the thesis in a synchronized folder

**One person, two computers.** You can keep the thesis, as a folder or a `.dkw` file, in a folder that Dropbox or a
similar program copies between your computers. Before you switch computers, save and let that program finish. If you left
the thesis open on the first computer, decker picks up what you saved on the other.

Unsaved work stays on the computer where you typed it. If that computer crashes, decker offers to recover the work
there, not on the other one.

**Two people at once.** This works with a folder, as long as you write in different chapters. (A `.dkw` is a
single file, so share it another way.) If you both work on the same chapter, it depends on timing:

- If the other person's file has already arrived when you save, decker asks before it replaces anything.
- If you both save before the files are copied, decker can't tell. The synchronizing program keeps one of the
  two and usually puts the other next to it under a different name. decker doesn't read that second file, so you'd have to
  copy over the changes in it yourself.

To write in the same chapters, use Send and Receive changes instead. That combines what you both wrote.

## When a chapter cannot be read

If a chapter file is missing, moved or damaged, your thesis still opens. You'll see **Chapter not read** where the
chapter should be, and [**View, Problems**](../trouble.md) tells you why. decker won't write to that file. Put it
back, and the chapter returns by itself. If you no longer want the chapter, delete its placeholder title.

## With an older decker

If your version of decker doesn't have **Keep chapters in files**, it can't read these documents. Before you send your
thesis to someone with an older version, turn the command off to put the chapters back in the main file, and save.
