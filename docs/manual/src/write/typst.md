# Typst inside decker

Apart from formulas, you never need to know Typst to use decker. If you do know it, or you want something
decker has no button for, here's what you can do.

## Typst code in your text

Choose **Insert, Raw Typst** and type your code in the panel. decker runs it and prints the result on the page. For
example, this makes a gray box:

```typst
#rect(fill: luma(230), inset: 8pt)[A box made by *Typst*.]
```

Rules you write with `#set` or `#show`, and names you define with `#let`, stop at the end of the block. So
`#set text(size: 7pt)` followed by a sentence makes that sentence small and leaves the next paragraph alone. If you want
a rule to apply to everything after it, check **From here on**. This block, for example, indents your
paragraphs from there to the end:

```typst
#set par(first-line-indent: 1em)
```

If a block has nothing but rules and you haven't checked **From here on**, it does nothing, and **View, Problems**
tells you so.

The second field is for LaTeX code to use instead when you export to LaTeX. If you leave it empty, the
LaTeX export leaves the block out.

You can use the CeTZ and cetz-plot drawing packages, which come with decker and work offline.

You can open a document from anybody: Typst code in it can't freeze decker. If a piece of code is slow,
you see your pages without it in the meantime. After ten seconds decker asks whether to keep waiting.
**Stop** leaves that piece out, and **View, Problems** tells you which one it was. Code that would fill your
computer's memory is stopped without asking.

## Your own definitions

If you use the same code often, put it in a file called `definitions.typ` in the [document folder](../files.md), as `#let`
definitions. You can then use them in formulas and in raw Typst. You can also apply your own functions to selected text
with **Format, Character style…**.

For example, this definition prints points in bold at the right margin:

```typst
#let pts(it) = h(1fr) + strong(it)
```

Select "6 points" in a heading, choose **Format, Character style…** and type `pts`. In the source, that's
`# Gate [6 points]{style="pts"}`. For a whole paragraph, write the function's name in `custom-style`:

```markdown
::: {custom-style="key"}
Boxed words.
:::
```

If your document is a `.dkw` file, choose **File, Save as folder…** first.

## The source

**View, Source** (Ctrl+Alt+S) shows your document's text next to the pages. It's Markdown, with a header for the title,
the authors and the layout. You can edit either side, and the other one follows. This is also how you do
things decker has no button for yet: [Writing in the source](../source.md) shows what to type.

![The source beside the pages](../images/write-source.png)

decker marks the paragraph, equation or figure the cursor is in. Click in the source and the pages move to that
place. To go the other way, right-click on a page and choose **Show in source**.

To see what your document looks like in other formats, click **Typst** or **LaTeX** at the top of the panel. They show
what [the Typst export](export.md#typst-projects) and [the LaTeX export](export.md) would contain, updated a moment after
each change. You can't edit these two, but **Copy** copies the whole text.

![The document in Typst, at the equation with the cursor](../images/write-source-typst.png)

## A project in Typst

decker Write can also open a `.typ` file, or a folder with a `main.typ`. You edit the code with the pages next to
it. Most menu commands need a decker document, so the menus are short here. To turn your project into a decker
document, [import it](import.md).
