# Typst inside decker

You never need Typst to use decker, apart from formulas. If you know it, or want something decker has no
button for, here is how far you can go.

## A piece of Typst in the text

**Insert, Raw Typst** puts a block that is printed as Typst says. Write it in the panel. For example, a gray
box:

```typst
#rect(fill: luma(230), inset: 8pt)[A box made by *Typst*.]
```

In the second field you can write what the LaTeX export puts there instead; empty, it is left out.

The drawing packages CeTZ and cetz-plot come with decker and work without a network.

## Your own definitions

Put a file `definitions.typ` in the [folder of the document](../files.md) with `#let` definitions: formulas
and raw blocks can use them, and a function of that file can be applied to words with **Format, Character
style…**. With a `.dkw` file, use **File, Save as folder…** first.

## The source

**View, Source** (Ctrl+Alt+S) shows the text of the document beside the pages. It is Markdown, with a header
for the title, the authors and the layout. Both sides can be edited, and each follows the other.

![The source beside the pages](../images/write-source.png)

This is where to do what has no button yet.

The text of the paragraph, equation or figure with the cursor is marked. A click in the text takes the pages there.
**Show in source**, in the menu of the right mouse button on a page, opens the panel at that place.

**Typst** and **LaTeX**, at the top of the panel, show what [the Typst export](export.md#typst-projects) and
[the LaTeX export](export.md) write, a moment after each change. They follow the cursor in the same way. They can
be read but not edited: decker writes them from the document. **Copy** copies the whole text.

![The Typst of the document, at the equation with the cursor](../images/write-source-typst.png)

## A project in Typst

decker Write also opens a `.typ` file, or a folder with a `main.typ`. You then edit the source, with the pages
beside it. The menus are short, since the text is no decker document; to make it one,
[import it](import.md).
