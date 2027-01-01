// The words of the boxes that ask for a file or a folder: the kinds of files, by the name
// the boxes of the system show, and the titles of the boxes.
// Part of the English table (en.ts); each text says what it is (kinds.ts).

import { command, heading, name, option, type Table } from "./kinds";

export const files = {
  // Kinds of files; the endings are written after them (`fileFilter` in backend/files.ts).
  "file.document": option("decker document"),
  "file.presentation": option("decker presentation"),
  "file.layouts": option("decker layouts"),
  "file.notations": option("decker notations"),
  "file.pictureLibrary": option("Picture library"),
  "file.deckerFiles": option("decker files"),
  "file.documentFolder": option("Document folder"),
  "file.presentationFolder": option("Presentation folder"),
  "file.typst": option("Typst"),
  "file.importable": option("LaTeX, Markdown, Typst, Word"),
  "file.word": option("Word"),
  "file.powerPoint": option("PowerPoint"),
  "file.reusable": option("Presentations and layouts"),
  "file.presentable": option("Presentations and PDF"),
  "file.pictures": option("Pictures"),
  "file.videos": option("Videos"),
  "file.pdf": option("PDF"),
  "file.any": option("File"),
  "file.png": option("PNG picture"),
  "file.svg": option("SVG picture"),
  "file.zip": option("Zip archive"),
  "file.latex": option("LaTeX"),
  "file.bibtex": option("BibTeX"),
  "file.papers": option("PDF, BibTeX, RIS"),
  "file.libraries": option("Libraries"),
  "file.folder": option("Folder"),
  // The titles of the boxes, and the name proposed for what is new.
  "file.openFolder": command("Open folder"),
  "file.saveAsFolder": command("Save as folder"),
  "file.newDocument": heading("New document"),
  "file.newPresentation": heading("New presentation"),
  "file.newLibrary": heading("New library"),
  "file.untitled": name("Untitled"),
  "file.exam": name("Exam"),
  // Asked for in a browser, which cannot show the boxes of the system.
  "file.path": heading("Path: {kind}"),
} satisfies Table;
