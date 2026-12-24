# Formulas

- **Ctrl+M** puts a formula in the line.
- **Ctrl+Shift+M** makes an equation of its own, numbered.

Both open the panel with an example, `x`, already selected: type over it, and press **Enter** when
done. A double click on a formula in a line, or a click on an equation, opens it again.

![An equation and its panel](../images/write-formula.png)

**Enter** ends the formula and takes you back to the text, just after it.

## How to write one

Formulas are written in Typst's math, which is close to what you would say aloud:

| You type | You get |
|---|---|
| `E = m c^2` | a power; the space between `m` and `c` matters |
| `x_i`, `x_(i j)` | indices; brackets group and are not printed |
| `a / b`, `(a + b) / c` | a fraction |
| `sqrt(x)`, `root(3, x)` | roots |
| `alpha`, `Omega`, `partial`, `infinity` | Greek letters and signs by their names |
| `sum_(i=1)^n x_i`, `integral_0^1 f(x) dif x` | sums and integrals |
| `vec(a, b)`, `mat(1, 2; 3, 4)` | a vector, a matrix |
| `"if" x > 0` | words, between quotes |
| `arrow(u)`, `bold(u)`, `hat(u)` | marks on a letter |

Two letters together are a name: write `a b` for a product, not `ab`. The
[Typst reference](https://typst.app/docs/reference/math/) has the whole list of signs.

When decker cannot read a formula, a red message takes its place until you correct it, also for a moment while you
type a long name. The text around it stays. **View, Problems** lists these places; a click goes there.

## From LaTeX

You can type or paste LaTeX in the field: `\frac{a}{b}` becomes `a/b` when you press Enter. A formula copied
from a LaTeX file (`$…$`, `\[…\]`, `\begin{equation}…`) and pasted in the text becomes a formula of decker, on a
line of its own when it was so in LaTeX.

## Numbers and labels

In the panel, **Numbered** switches the number off. Write a **label**, such as `eq:energy`, to
[refer to it](references.md).

## Formulas for a screen reader

A PDF carries words for each formula, for people who listen to it: decker makes them from the formula, in English,
French, German or Spanish, as the text is. In other languages it gives the signs themselves.

For a formula on its own line, the panel shows these words in gray under **Alt text**. Type others when the meaning says
more than the signs, such as "the mass is conserved".

## Symbols you use everywhere

Define the symbol once, as a [notation](notations.md), and write its name in formulas: in the
pictures of this manual, `period` prints as *T*.
