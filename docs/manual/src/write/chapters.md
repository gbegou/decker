# A thesis in chapter files

A long document can keep each chapter in a file of its own. You still write in one document: the pages, the numbers,
the cross-references, the bibliography and the exports are those of the whole. What changes is on the disk: a save writes
only the chapters you changed, and two people who write two chapters change two files.

![A document with its chapters in files](../images/write-chapters.png)

## Start a thesis

1. On the start screen, make a new document. In **View, Document and layout**, choose the
   [**Thesis**](layout.md#writing-a-thesis-or-a-book) template.
2. **File, Save as folder…**: the chapters are then files that you can see. A `.dkw` file works as well, and holds
   the same files inside it.
3. Write the titles of the chapters with **Heading 1**, and put **Insert, Table of contents** at the start. The
   bibliography is printed at the end by itself.
4. **Edit, Keep chapters in files**, then save.

The folder now has:

| | |
|---|---|
| `document.md` | the title block, the layout, what comes before the first chapter, the list of the chapters |
| `chapters/tank.md` | one chapter, named after the label or the title of its heading |
| `references.bib`, `notations.toml`, `figures/` | shared by all the chapters |

A chapter goes from its heading 1 to the next one. The bibliography, the index and the other lists at the end stay in
`document.md`. A new chapter goes in `document.md` too, until you choose the command again.

## Split a document you have

- **All of it**: **Edit, Keep chapters in files**. The command is ticked when every chapter has its file; choose it again
  and they all go back in the main file.
- **One chapter**: right-click it in the outline, **Keep in own file** or **Keep in main file**. A sheet beside the title
  shows a chapter that has its file.
- **Another name**: put the cursor in the heading. **File name**, in the panel at the right, can be changed. Changing the
  title of the chapter does not rename its file.

The files change when you save, and Undo works as for any change. Any document can be split, also a paper: a chapter is
then a section.

**View, Source** shows the text of the whole, and says at the top which file the text at the cursor is kept in.

## Open one chapter alone

In a long thesis, a window with a single chapter opens and types as fast as a short paper.

Put the cursor in the chapter and choose **Edit, Open chapter alone**, or right-click it in the outline. The chapter is read from its file: if the thesis has
changes, decker first asks to save them.

Or open the file of the chapter (`chapters/tank.md`) as you open a document: the thesis itself need not be open.

The window has the pages of that chapter, with the numbers they have in the thesis: its sections, formulas and figures go
on from the chapters before, and **@** offers the labels of the others. A heading, a figure or an equation of another chapter that nothing refers to yet
has no label in the file, and is not in this list: give it one in its own chapter first. The numbers of pages and lines are those of the last time the
whole thesis was open.

- **Saving** writes this chapter only. When the thesis is open beside, its window shows what you saved.
- **What is common to the chapters** is changed in the main document: the title block, the layout, tracked changes, the
  names of the files, a label that another chapter refers to. **File, Open main document** shows it.
- **Exports are of the whole thesis**, with this chapter as you see it and the others as they were last saved. To export
  its pages alone, choose **File, Export as PDF…**, then **Chapter only**.
- **File, Close** closes the window of the chapter. The thesis stays open in its own.
- **A version** saved here is one of the whole thesis. **Restore** brings back this chapter only: a picture that was
  removed since comes back with the whole thesis, restored in the main document.

The [command line](../command-line.md#pdf), [Python](../python.md#chapters-in-files) and
[assistants](../assistant.md#a-session) can work on one chapter too.

## Give a chapter to a co-author

Each person has a copy of the whole thesis, and writes in their own chapter.

- **With Send and Receive changes** ([working with others](versions.md#working-with-others)): share the thesis as any
  document. Their changes come as tracked changes, in whatever chapter they are. When you both changed the same words,
  decker counts these places and names the files of their chapters.
- **With git**, or for someone who writes in another program: a chapter is a Markdown file. Pictures are named from the
  folder of the thesis (`figures/tank.png`), not from `chapters/`.

When a chapter file changes while the thesis is open, decker reads that chapter again and leaves alone what you are
writing in the others. If you were writing in that very chapter, it asks, and names it.

## Keep the thesis in a synchronized folder

**One person, two computers.** The folder of the thesis, or its `.dkw` file, can be in a folder that a program copies from
one computer to the other. Before you change computers, save, and let that program finish. If the thesis is still open on
the first computer when you come back to it, decker reads there what you saved on the other.

What you have not saved stays on the computer where you typed it. After a crash, it is offered when you open the thesis on
that computer, not on the other.

**Two people at once.** With a folder, this works as long as you write in different chapters, since each save writes only
the chapters that changed. (A `.dkw` is one file: share it another way.) In the same chapter, it depends on what has arrived:

- if the file of the other person is there when you save, decker asks before it replaces anything;
- if you both save before the files are copied, decker cannot know. The program that copies them keeps one of the two, and
  usually puts the other beside it under another name. decker does not read that one: the changes in it are for you to
  bring over.

To write in the same chapters, use Send and Receive changes, which bring the changes of both together.

## When a chapter cannot be read

If a file is missing, was moved, or is damaged, the thesis opens all the same. **Chapter not read** stands in the place
of the chapter, and [**View, Problems**](../trouble.md) says why. decker writes nothing in that file. Put it back, and the chapter comes
back by itself; or remove the title that stands for it if the chapter is no more.

## With an older decker

An older decker, one without the command **Keep chapters in files**, does not read such documents. Before you send a
thesis to someone who has one, choose the command again, which puts the chapters back in the main file, and save.
