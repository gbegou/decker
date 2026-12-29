# Formulas

- To put a formula in a sentence, press **Ctrl+M**.
- To put a numbered equation on its own line, press **Ctrl+Shift+M**.

Either way, a panel opens with `x` as an example, already selected. Type over it and press **Enter**: you're back
in the text, just after the formula.

To change a formula later, double-click it. For an equation on its own line, one click is enough.

![An equation and its panel](../images/write-formula.png)

## How to write one

You write formulas in Typst's math syntax, which is close to how you'd read them aloud:

| You type | You get |
|---|---|
| `E = m c^2` | a power (keep the space between `m` and `c`) |
| `x_i`, `x_(i j)` | subscripts; the parentheses group and don't print |
| `a / b`, `(a + b) / c` | a fraction |
| `sqrt(x)`, `root(3, x)` | roots |
| `alpha`, `Omega`, `partial`, `infinity` | Greek letters and symbols, by name |
| `sum_(i=1)^n x_i`, `integral_0^1 f(x) dif x` | sums and integrals |
| `vec(a, b)`, `mat(1, 2; 3, 4)` | a vector, a matrix |
| `"if" x > 0` | ordinary words, in quotes |
| `"Re" = 5000` | a name of several letters, upright; `Re` without quotes prints ℜ, the real part |
| `arrow(u)`, `bold(u)`, `hat(u)` | an arrow, bold, a hat |

Typst reads letters typed together as one name, so for a product write `a b`, not `ab`. The
[Typst reference](https://typst.app/docs/reference/math/) lists every symbol.

If decker can't read your formula, you'll see a red message in its place until you fix it. That also happens for a
moment while you're typing a long name. The text around it isn't affected. **View, Problems** lists
any formulas that still need fixing; click one to go there.

## Decimal commas

If you write in French, German or another language that uses a decimal comma, type numbers the usual way: `$x = 0,5$`.
If the words around the formula have a language of their own, decker goes by that one, otherwise by your document's.

A comma can also separate items in a list, so put a space after it there:

| You type | You get |
|---|---|
| `0,5` | the number 0,5 |
| `1, 2` | a list; with three items or more, `1,2,3` works too |
| `[0 ; 1]` | an interval (`[0,1]` would print the number 0,1) |
| `a_(1,2)`, `x^(0,5)` | two subscripts, but a number in a power |
| `sqrt(0,5)`, `abs(0,5)` | the number, in a function that takes one value |
| `vec("0,5", 2)` | the number, in a function that takes several: use quotes |

In English, a comma always separates.

## From LaTeX

If you know LaTeX, type or paste it in the field: `\frac{a}{b}` becomes `a/b` when you press Enter. You can
also paste a formula from a LaTeX file (`$…$`, `\[…\]`, `\begin{equation}…`) straight into the text. Displayed
equations keep their own line.

## Numbers and labels

To remove an equation's number, turn off **Numbered** in the panel. To [refer to an equation](references.md), give it a
**label**, such as `eq:energy`.

If a long equation leaves no room for its number, the number moves to the next line, as in LaTeX. If the equation is
wider than the text itself, you'll see it in **View, Problems**. Type `\` where you'd like a new line to start.

## Several equations in a row

Write each equation on its own line with **Ctrl+Shift+M**. Select the second one, and in its panel turn on **Line up with the
equation above**: the two move closer together, their equal signs one under the other. Do the same for a third, and so
on. Each keeps its number and its label. decker lines them up at the first `=`, or `<`, or `≈`. To choose another
place, type `&` there, as in `a + b &= c`.

If you'd rather have one number with letters, as in (3a) and (3b), turn on **Number with letters (1a, 1b)** in the
first equation.

In LaTeX, equations in a row become an `align`. In Word, they keep their numbers, but each one is centered, because Word can't
line up equations that have a number each.

## Formulas for a screen reader

People who listen to your PDF hear each formula in words. decker writes those words for you if your text is in English,
French, German or Spanish. In other languages, the screen reader gets the symbols themselves.

For an equation on its own line, the panel shows the words in gray under **Alt text**. Type your own when the meaning
tells more than the symbols, for example "mass is conserved".

## Symbols you use everywhere

Define a symbol once, as a [notation](notations.md), and then type its name in your formulas. In this
manual's pictures, for example, `period` prints as *T*.
