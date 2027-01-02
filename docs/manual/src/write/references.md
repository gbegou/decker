# Cross-references and citations

Type **@** where you want to refer to something. A list opens with everything you can point to: equations,
figures, tables, sections, acronyms, notations, and the entries in your bibliography.

![The list that opens after @](../images/write-complete.png)

Keep typing to shorten the list:

| You type | You find |
|---|---|
| `@energy` | a label, from a few of its letters |
| `@tank seen` | a figure or table, from words in its caption |
| `@fig:tank` | the same, but only among the figures |
| `@2` | anything with that number |
| `@orbach foam` | a paper, from its author, its year or words in its title |
| `@C_d` | a notation, from its symbol (`@Cd` works too) |
| `@disch` | a notation or an acronym, from its name or a word in its description |

Once you've typed something, the list also looks in your [bibliography library](../library/bibliography.md) and your
[notation library](../library/notations.md). Choose something from there, and decker adds it to the document.

Choose with **↑** and **↓**, and press **Enter**. decker writes "Equation (2)", "Figure 1" or "[3]", and corrects the
numbers when things move.

You can also open the list with **Insert, Citation or cross-reference**. Changed your mind? Press **Escape**: the list
closes and nothing stays in your text.

You can refer to something you haven't written yet: type `[@fig:tank]`, and the reference gets its number as soon as a
figure has the label `fig:tank`. Until then it's red on the page, and **View, Problems** says that no figure has this label.

## Labels

Everything you refer to has a label: a name that never prints. You don't need to write one first. Things without a
label are in the **@** list too, and decker gives them one when you choose them.

To pick the name yourself, select the figure, table or equation (or put the cursor in the heading) and fill in
**Label** under **Properties**. From an equation's formula field, press **Tab** to get there. The gray text in the
empty field is the label decker would use.

| What you label | Where decker takes the label from | Example |
|---|---|---|
| **Section**, **figure**, **table**, **code**, **theorem** | its title, caption or name: the first two words, without small ones like "the" and "of" | `fig:wave-tank` |
| **Figure** without a caption | the picture's file name | `fig:map` |
| **Equation** that defines one of your [notations](notations.md) | the notation's name | `eq:energy` |
| **Equation** that defines a symbol, such as `E = m c^2` | the symbol | `eq:E` |
| **Anything else** | its section | `eq:method`, `eq:method-2` |

Labels can contain letters, digits and `: . _ -`, and must start and end with a letter or a digit. Each one must be
different from every other label, citation key and acronym. If you name them as LaTeX users do, they're easier to
find: `eq:energy`, `fig:setup`, `tab:results`.

**If you change a label**, decker updates every cross-reference to it, including those in captions, tables and
notes. A single undo reverses it all. decker doesn't touch raw Typst, though: if it still uses the old label, **View,
Problems** tells you where. You can't remove a label that's in use.

You can't refer to remarks, examples and proofs, because they have no number.

**To see all your labels**, choose **View, Show labels**. Each one appears in the margin beside what it names, with
[index entries](writing.md#footnotes-contents-index) in italics. Click one to edit it in **Properties**. They only show
on the screen, never in a PDF or on paper.

![Labels in the margin](../images/write-labels.png)

You'll find the same labels in the source (**View, Source**) and in LaTeX, Typst and Markdown exports.

## Changing one

Double-click a cross-reference or a citation to select it. In the panel you can then:

- for a **citation**, cite other entries with it, or point to a place in the paper ("p. 12");
- for a **cross-reference**, change its **Format**. Each choice shows what it prints there, with the real number and page: for an equation, choose "(2.3)" to
  write "from (2.3) we get" instead of "from Equation (2.3) we get". The first one follows the
  [layout](layout.md#captions-and-cross-references), which sets the format of all the others;
- point a cross-reference to several things. Type their labels in **Refers to**, with commas between them: `fig:tank, fig:pump`
  prints "Figures 1 and 2", and three in a row print "Figures 1–3".

Some numbered styles (APS, Nature, Elsevier) have no way to show a page. There, decker prints it after the
number: "[1] (p. 3)". Words you add before a citation go where the style wants them: "(see Smith, 2022)" in most
styles, "see [1]" in IEEE.

APA joins two authors with "&" in brackets and with a word in your sentence: "Roe and Doe (2001)", or "Roe et Doe
(2001)" in French.

## If numbering slows you down

decker renumbers sections, equations, figures and tables as you type. In a document with hundreds of pages, that
can take a second or two when you add an equation near the start. If you'd rather choose when it happens, turn on
**Edit, Number on demand**. The setting is saved with the document.

- Existing numbers stay as they are. Anything new shows **•** instead of a number, and so do cross-references to it.
- The status bar says **Numbers out of date** while some are waiting.
- Press **F9**, or click that message, to update them all.
- Exported files always have the right numbers, whatever the pages show: decker updates them first.

How much time you save depends on the document:

- [With chapters](layout.md#changing-the-layout), adding an equation is nearly as quick as typing a letter. decker keeps
  the chapter you're writing up to date, and only the others wait.
- **Without chapters, you only gain part of the time.** Adding an equation takes about half as long as before, because
  decker still has to lay out all the pages after it.
- Adding a citation takes as long as it did.

Page numbers, footnotes and citation numbers are always up to date.

## Broken cross-references and citations

If your bibliography is still empty, the list tells you how to fill it. If it doesn't find what you type after **@**, it
says so. A paper must be in your [bibliography](bibliography.md)
before you can cite it. If you didn't mean to refer to anything, as with a user name, type a space to keep the text
as it is. If the list is still open, because decker did find something, press **Escape**.

If a cross-reference points to a label that doesn't exist, or a citation to an entry you don't have, you see the name in
red, such as `[fig:tank?]`. That's fine while you're writing: as soon as something has that label, the number takes its
place. Until then, **View, Problems** lists it, and it's red in the PDF too. On [the command line](../command-line.md), `decker check` lists them too.
