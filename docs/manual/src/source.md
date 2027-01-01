# Writing in the source

Everything you do in decker Write ends up in `document.md`, a text file in pandoc's Markdown. You can edit it in
decker, with **View, Source**, or in any text editor if you keep the document as a
[folder](files.md#a-folder-instead-of-a-file). This page shows what to type.

The [header](files.md#the-document-header) comes first. Below it, leave an empty line between one paragraph, figure or table and the next.

If you're not sure how to write something, do it on the page and see what appears in the source.

## Text

| You type | You get |
|---|---|
| `**bold**`, `*italic*`, `~~struck out~~` | bold, italic, struck out |
| `x^2^`, `H~2~O` | superscript, subscript |
| `[Ana]{.smallcaps}`, `[this]{.underline}` | small caps, underlined |
| `[warm]{color="#c00000"}`, `[note]{highlight="#ffff00"}` | a color, a highlight |
| `[our site](https://example.org)` | a link |
| `$E = m c^2$` | a formula, in [Typst's math](write/formulas.md) |
| `` `T_max` `` | code |

To print one of these signs as it is, put a backslash before it: `\*`, `\$`, `\@`, `\[`.

A line break in the source counts as a space. decker puts each sentence on its own line, which makes changes
easier to compare. To break a line on the page, end it with a backslash.

### Footnotes

Write the note where its number goes, in `^[…]`:

```markdown
The rod is steel.^[A wooden one bends too much.]
```

### Citations

```markdown
Large swings are slower [@nelson1986].
Others agree [see @baker2005, p. 3; @lima2006].
@nelson1986 measured it first.
```

The first gives "(Nelson, 1986)" or "[1]", depending on the style. Without brackets, as in the last line, the
author's name is part of your sentence. To leave the name out, write `[-@nelson1986]`.

Some keys look like labels, such as `eq:0` or `fig:smith`, and decker reads `@eq:0` as a cross-reference. To cite that entry, write
`[[@eq:0]]{.cite}`, or `[@eq:0]{.cite}` when the author's name is part of the sentence. You don't need to think about this if you
pick the entry from the list: decker writes it for you.

### Cross-references

Give things a label in `{#…}`, then refer to them with `@`:

| You type | You get |
|---|---|
| `@fig:tank` | Figure 3 |
| `-@fig:tank` | 3 |
| `[@eq:energy]{.parens}` | (2.3) |
| `[@fig:tank]{.word}`, `{.short}` | Figure 3, Fig. 3 |
| `[@sec:method]{.title}` | the section's title |
| `[@fig:tank]{.page}` | its page number |
| `[@fig:tank]{.with-page}` | Figure 3 on page 12 |
| `[@fig:tank; @fig:pump]` | Figures 3 and 4 |

### Acronyms and index entries

`@agm` prints an acronym you've defined, in full the first time. To choose the form yourself, write `[@agm]{.short}`,
`[@agm]{.long}` or `[@agm]{.plural}`.

`[]{.index entry="tide!spring"}` adds "spring" under "tide" in the index. It prints nothing where you put it.

## Headings

```markdown
# Methods {#sec:methods}

## The tank

# Acknowledgments {.unnumbered}

# Raw measurements {#sec:raw .appendix}
```

One `#` is the top level, `##` the next, and so on. `{.unnumbered}` leaves the number out. `{.appendix}` starts the
appendices: that heading and the ones after it are lettered A, B…

## Lists and quotations

```markdown
- Weigh the ball.
    - Use the small scale.
- Measure the rod.

1. Let go.
2. Start the watch.

> Give me a place to stand, and I shall move the Earth.
```

Indent by four spaces for each level. A paragraph or an equation indented this way under an item belongs to it.

## Theorems and the like

```markdown
::: {#thm:stokes .theorem name="Stokes"}
The flux equals the circulation.
:::
```

`name` is optional. Instead of `.theorem` you can write `.lemma`, `.proposition`, `.corollary`, `.definition`,
`.remark`, `.example` or `.proof`. Common ones such as `.conjecture`, `.hypothesis` and `.exercise` work too.

For a kind of your own, add `kind`. This one prints as "Postulate 1.":

```markdown
::: {.theorem kind="postulate"}
Two bodies never share a place.
:::
```

A `.solution` holds the answer to an exercise. Your exports leave it out unless you
[ask for it](write/exams.md#give-the-paper-without-the-solutions).

An `.answer` is [room to write](write/exams.md#leave-room-for-the-answers), so it stays empty: `::: {.answer lines="6" points="2"}`, then `:::`.

To keep other blocks for some of your readers, put them in `::: {only="in-house"}`, and say which [editions](editions.md)
show that tag. `only` is what the menus call **Show in**.

If decker doesn't know the name after the dot, as in `::: {.toc}`, it prints the text inside as usual and tells you
in **View, Problems**.

## Equations

```markdown
$$ T_0 = 2 pi sqrt(ell / g) $$ {#eq:small}

$$ E = 1/2 m v^2 $$ {.unnumbered}
```

A long equation can take several lines, between two lines with `$$` alone. The label goes after the last `$$`.

Add `.aligned` to line an equation up with the one right above it. With `.lettered` on the first, they share a number:

```markdown
$$ u = 2 x $$ {#eq:u .lettered}

$$ v = -2 y $$ {#eq:v .aligned}
```

These print as (1a) and (1b), with the two `=` one under the other.

## Figures

```markdown
![The wave tank.](figures/tank.jpg){#fig:tank width="60%" alt="A long glass tank, half full."}
```

The text in brackets is the caption, and `width` is a percentage of the text width. In a document with columns, add
`.wide` in the braces to span them all: the figure then moves to the top of a page.

`place="bottom"` sends the figure down to the foot. You can also write `top`, `nearest` (top or foot), `page` (a page
of its own) or `here`. It works for tables too.

### Several pictures in one figure

```markdown
::: {#fig:views .subfigures}
![From the side.](figures/side.png){#fig:side}
![From above.](figures/above.png){#fig:above}

The tank from two sides.
:::
```

To give a picture more room than the other, say its width: `{#fig:side width="70%"}` is 70% of the figure. A picture that
doesn't fit beside the others starts a new line.

Each picture gets a letter, (a), (b)… The last line is the caption for the whole figure. You can refer to the whole
figure with `@fig:views` or to one picture with `@fig:side`.

## Tables

```markdown
| Swing | Exact | Measured |
|:------|:-----:|---------:|
| 30°   | 1.017 |    1.019 |
| 60°   | 1.073 |    1.071 |

: The period at two amplitudes. {#tab:period}
```

The colons in the second line set the alignment: left, center, right. The caption goes below, after `: `.

The rest goes in the caption's braces:

| You add | What it does |
|---|---|
| `widths="40% 30% 30%"` | sets the column widths; write `-` for a column as wide as its content |
| `header=2` | makes the first two rows header rows |
| `spans="0,1,1,2"` | merges cells: row, column, how many rows, how many columns |

Rows and columns in `spans` count from 0, so `0,1,1,2` starts in the first row and the second column, and covers one
row and two columns. Separate several merges with spaces. For example, this table has "Period" above two columns:

```markdown
| Swing | Period |          |
|:------|:------:|:--------:|
|       | Exact  | Measured |
| 30°   | 1.017  | 1.019    |

: The period, with a heading above two columns. {#tab:merged header=2 spans="0,1,1,2 0,0,2,1"}
```

For a table without a header row, leave the cells in the first line empty.

### On a landscape page

To give a figure or a table its own page, turned sideways, add `.landscape` to its braces:

```markdown
| Run | Depth (m) | Speed (m/s) |
|:----|----------:|------------:|
| 1   | 0.4       | 1.98        |

: All the runs. {#tab:runs .landscape}
```

Text has no braces of its own, so put it between `:::` lines:

```markdown
::: {.landscape}
This paragraph is on a page turned sideways.
:::
```

## Code

````markdown
```python
print(2 * pi * sqrt(length / g))
```

: The period in one line. {#lst:period}
````

## Contents, lists and the bibliography

decker fills these in for you. Each one is a pair of lines:

```markdown
::: {.contents}
:::
```

| You type | You get |
|---|---|
| `::: {.contents}` | the table of contents |
| `::: {.figures}`, `::: {.tables}`, `::: {.listings}` | the figures, the tables, the code listings |
| `::: {.symbols}`, `::: {.acronyms}` | your notations, your acronyms |
| `::: {.credits}` | the picture credits |
| `::: {.index}` | the index |
| `::: {#refs}` | the bibliography |

To start a new page, write `\newpage` on a line by itself.

If you [keep chapters in files](write/chapters.md), `document.md` only marks where each one goes:

```markdown
::: {.chapter file="chapters/tank.md"}
:::
```

## Another language

The document language is `language = "en-GB"` in the header. For a few words, or for a whole paragraph:

```markdown
They call it [la houle]{lang="fr"}.

::: {lang="fr"}
La houle se propage sans vent.
:::
```

Headings, figures, tables and equations take `lang="fr"` in their own braces. On a heading, `lang` is for
the title only. Write `# Results {section-lang="en"}` to change the language of everything under it as well.

Use `lang="zxx"` for text in no language, such as a data sample, so that decker doesn't check its spelling.

## Raw Typst and LaTeX

````markdown
```{=typst}
#rect(fill: luma(230), inset: 8pt)[A box made by *Typst*.]
```
```{=latex}
\fbox{A box made by \LaTeX.}
```
````

decker prints the Typst part on the pages. The LaTeX part takes its place when you export to LaTeX. Leave no
empty line between the two, or decker reads them as two separate blocks. You can leave the LaTeX part out.

Rules such as `#set text(size: 7pt)` end with the block. Write ```` ```{=typst .from-here} ```` to apply them to
everything that follows.

## Names decker doesn't know

You can add names of your own, for a script to read later:

```markdown
[2 points]{.pts}
```

decker keeps them when it saves, and when you receive a co-author's changes. They don't change the pages, so
**View, Problems** lists each name once, in case it's a typo. The same goes for fields in the title block, in
`[layout]` and in `notations.toml`.

## The notations file

`notations.toml` holds your [notations and acronyms](write/notations.md). You can edit it by hand too:

```toml
languages = ["en", "fr"]

[groups.greek]
title = { en = "Greek letters", fr = "Lettres grecques" }

[notations.velocity]
symbol = "u"
description = { en = "Velocity", fr = "Vitesse" }
units = "m/s"

[notations.angle]
group = "greek"
symbol = { typst = "theta", latex = "\\theta" }
description = { en = "Angle", fr = "Angle" }

[notations.norm]
symbol = { typst = "abs(#1)", latex = "|#1|" }
description = "Norm"

[acronyms.agm]
short = "AGM"
long = "arithmetic-geometric mean"

[abbreviations.approx]
short = "approx."
long = "approximately"
```

- The first language in `languages` is the one decker falls back on.
- Write a value once if it's always the same, or list it by language: `{ en = "Velocity", fr = "Vitesse" }`.
- When Typst and LaTeX need different code, give both: `{ typst = "theta", latex = "\\theta" }`.
- `#1`, `#2`… stand for arguments. With the file above, `norm(x)` prints |*x*|.
- `units`, `description` and `group` are for the printed lists. The lists print the entries as
  they come in the file. If you've chosen alphabetical order in the layout, `sort = "a"` puts an entry where the letter a goes.
- An acronym prints in full the first time. An abbreviation is always short.

To change how several symbols look at once, define a style and use it:

```toml
[styles.vect]
template = { typst = "bold(#1)", latex = "\\mathbf{#1}" }

[notations.force]
style = "vect"
symbol = "F"
description = "Force"
```
