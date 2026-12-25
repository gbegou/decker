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

## Give a chapter to a co-author

Each person has a copy of the whole thesis, and writes in their own chapter.

- **With Send and Receive changes** ([working with others](versions.md#working-with-others)): share the thesis as any
  document. Their changes come as tracked changes, in whatever chapter they are. When you both changed the same words,
  decker counts these places and names the files of their chapters.
- **With git**, or for someone who writes in another program: a chapter is a Markdown file. Pictures are named from the
  folder of the thesis (`figures/tank.png`), not from `chapters/`.

When a chapter file changes while the thesis is open, decker reads that chapter again and leaves alone what you are
writing in the others. If you were writing in that very chapter, it asks, and names it.

## When a chapter cannot be read

If a file is missing, was moved, or is damaged, the thesis opens all the same. **Chapter not read** stands in the place
of the chapter, and [**View, Problems**](../trouble.md) says why. decker writes nothing in that file. Put it back, and the chapter comes
back by itself; or remove the title that stands for it if the chapter is no more.

## With an older decker

An older decker, one without the command **Keep chapters in files**, does not know such documents:

- **A `.dkw` file** with chapters in files does not open there: it says that the file was saved by a newer version. Nothing
  is changed. Documents without such chapters still open.
- **A folder does open, and must not be saved there**: the chapters are empty, and a save takes the names of their files
  out of `document.md`. The chapter files are not touched.

Before you send a thesis to someone who has an older decker, choose **Keep chapters in files** again, which puts the
chapters back in the main file, and save.

If an older decker did save the folder, open it with the new one. In **View, Source**, each chapter is left as
`::: {.chapter}`: write the name of its file again, `::: {.chapter file="chapters/tank.md"}`, save, and open the
document again.
