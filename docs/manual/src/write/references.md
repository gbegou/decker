# Cross-references and citations

Type **@** where you want to refer to something. A list opens with everything you can name: the
equations, figures, tables and sections, your acronyms, and the entries of your bibliography.

![The list that opens after @](../images/write-complete.png)

Type a few letters to shorten the list, choose with **↑** and **↓**, and press **Enter**. decker writes
"Equation (2)", "Figure 1", "[3]", and keeps the numbers right when things move.

## Labels

decker refers to a thing by its label, a name only you see. What has none yet is offered with one made from
its words, such as `fig:the-wave-tank` or `sec:method`, and gets it when you choose it: you never have to
write a label first.

To choose the name yourself, click the thing (or put the cursor in the heading) and write its **label** in the
panel. The habit of LaTeX helps to find them: `eq:energy`, `fig:setup`, `tab:results`.

## Changing one

Double-click a cross-reference or a citation to select it. The panel then offers:

- for a **citation**: other entries to cite with it, and a place in the paper ("p. 12");
- for a **cross-reference**: its form, for example the number alone.

## When it leads nowhere

When nothing has the name you type after **@**, the list says so: an entry must be in the
[bibliography](bibliography.md) before it can be cited. Type a space to keep the text as it is, for example a
user name.

A cross-reference to a label that does not exist, or a citation of an unknown entry, is marked in the text
and listed in **View, Problems**. `decker check` lists them too, on
[the command line](../command-line.md).
