# Cross-references and citations

Type **@** where you want to refer to something. A list opens with everything you can name: the
equations, figures, tables and sections, your acronyms, and the entries of your bibliography.

![The list that opens after @](../images/write-complete.png)

Type a few letters of the label or of the caption, or the number, to shorten the list: `@energy`, `@tank`, `@2`.
Choose with **↑** and **↓**, and press **Enter**. decker
writes "Equation (2)", "Figure 1", "[3]", and keeps the numbers right when things move.

## Labels

decker refers to a thing by its label, a name that is never printed. You do not have to write one first: what
has none is offered too, and gets a label when you choose it.

To choose the name yourself, select the thing (or put the cursor in the heading) and write its **Label** in
**Properties**. For an equation, press **Tab** in the formula to go there. The field shows in gray the label decker
would give. Nothing is written until you type a label or refer to the thing.

| | The label decker gives | |
|---|---|---|
| **Section**, **figure**, **table**, **code**, **theorem** | from its title, caption or name | `fig:wave-tank` |
| **Figure** without a caption | the name of its picture | `fig:map` |
| **Equation** of one of your [notations](notations.md) | the name of the notation | `eq:energy` |
| **Equation** of one symbol, as `E = m c^2` | the symbol | `eq:E` |
| **Anything else** | from its section | `eq:method`, `eq:method-2` |

A label is made of letters, digits and `: . _ -`, and starts and ends with a letter or a digit. It cannot be the
label of something else, a citation key or an acronym. The habit of LaTeX helps to find them: `eq:energy`,
`fig:setup`, `tab:results`.

**When you change a label**, every cross-reference to it follows, in captions, tables and notes too. One undo takes
it all back. Raw Typst is not changed: if it uses the old label, **View, Problems** says where. A label that is
used cannot be removed.

Remarks, examples and proofs have no number, so there is nothing to refer to.

**To see all the labels**, choose **View, Show labels**. Each is written in the margin beside the thing it names, with the
[index entries](writing.md#footnotes-contents-index) in italics. A click on one opens its field in **Properties**. They are on the screen only,
never in a PDF or in print. A thing without a label shows nothing.

![Labels in the margin](../images/write-labels.png)

The labels are the same in the source (**View, Source**), and in the LaTeX, Typst and Markdown exports.

## Changing one

Double-click a cross-reference or a citation to select it. The panel then offers:

- for a **citation**: other entries to cite with it, and a place in the paper ("p. 12");
- for a **cross-reference**: its form, for example the number alone.

Some numbered styles (APS, Nature, Elsevier) have no room for a place in the paper: decker prints it after the
number, "[1] (p. 3)". Words before a citation go where the
style puts them: "(see Smith, 2022)" in most, "see [1]" in that of the IEEE.

## Numbers that wait

decker numbers sections, equations, figures and tables as you type, and you have nothing to do. In a document of
some hundred pages, an equation added at the start then takes a second or two to change all the numbers after it. To
do that only when you ask, choose **Edit, Number on demand**. The choice is kept in the document.

- What has a number keeps it. What you add shows **•** in its place, and so does a cross-reference to it.
- The status bar says **Numbers out of date** as long as some are.
- **F9** brings them all up to date, and so does a click on those words.
- An exported file always has the right numbers: the pages are updated first.

The gain depends on the document:

- [With chapters](layout.md#changing-the-layout), an equation costs little more than a letter. The chapter you write
  in stays right by itself, and the other chapters wait.
- **Without chapters the gain is partial.** An equation takes about half the time it took, still more than a letter,
  because all the pages after it are laid out again. A new citation takes as long as before.

Page numbers, footnotes and the numbers of cited works are always up to date.

## When it leads nowhere

When nothing has the name you type after **@**, the list says so: an entry must be in the
[bibliography](bibliography.md) before it can be cited. Type a space to keep the text as it is, for example a
user name.

A cross-reference to a label that does not exist, or a citation of an unknown entry, is marked in the text
and listed in **View, Problems**. `decker check` lists them too, on
[the command line](../command-line.md).
