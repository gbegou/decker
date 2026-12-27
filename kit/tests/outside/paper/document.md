+++
title = "A thesis on *waves* & tanks: 100 % of <them>"
date = "2026-12-24"
language = "en"
keywords = ["waves & tanks", "énergie"]
bibliography = ["references.bib"]
affiliations = ["Université de Brest", "Institute of Tides & Co"]
abstract = """
We measure $h_0$ in a tank & find < 5 %.

A second paragraph of the abstract."""

[file]
subject = "Waves & tides"
date = "2026-12-24"

[[authors]]
name = "Ana Le Gall"
affiliations = [1]
email = "ana@example.org"
orcid = "0000-0002-1825-0097"
corresponding = true

[[authors]]
name = "Zoë Müller-Łukasz"
affiliations = [1, 2]

[[comments]]
id = 1
text = "Is this the right depth? <&>"
author = "Ben & Co"
date = "2026-12-07T10:00:00Z"

[[comments]]
id = 2
text = "A reply to nobody."
author = "Zoë"

[layout.page]
two_sided = true
title_page = true

[layout.symbols]
links = true

[layout.headings]
chapters = true

[layout.numbering]
equations_by_section = true
figures_by_section = true
roman_front_matter = true

[layout.running]
page_numbers = true
header = { left = "{section}", right = "{title}" }

[[pictures]]
file = "tank.png"
caption = "The tank & its *waves*"
credit = "Zoé <Dubois> & Co"
license = "CC BY 4.0"
link = "https://example.org/tank?a=1&b=2"
+++

# Abstract {.unnumbered}

Résumé: a page before the first chapter.

::: {.contents}
:::

::: {.figures}
:::

::: {.tables}
:::

# Introduction {#sec:intro}

Waves are *small*, **steep**, ***both***, ~~struck~~, x^2^, H~2~O, `coded <tag> & more`, [under]{.underline}, [Caps]{.smallcaps}, [red]{color="#c00000"} and [lit]{highlight="#ffff00"}.
The speed is $c = sqrt(g h)$ as in @eq:speed, see @fig:tank, @fig:two, @fig:two-a, @tab:runs, @tab:merged, @lst:speed, @thm:speed and @sec:method on page [@sec:method]{.page}, number -@sec:method.^[A note with *style*, a formula $x^2$ and a citation [@knuth1984].]
A [commented passage]{.comment id="1"} and a [link](https://example.org/a?b=1&c=2).
Something [added]{.insertion author="Ana & Co" date="2026-12-07T10:00:00Z"} and [removed text]{.deletion author="Ana & Co" date="2026-12-07T10:00:00Z"}; [a second comment]{.comment id="2"}.
As @knuth1984 says [see @knuth1984, p. 3; @lamport1994], [-@knuth1984] or @lamport1994 [p. 7].
A line\
broken. The @cfd, then @cfd again, [@cfd]{.long}. Tides[]{.index entry="tide!spring"} and waves[]{.index entry="wave"}.
Des mots [en français : « oui »]{lang="fr"}, 日本語, العربية, emoji 🌊 and non breaking space.

$$ c = sqrt(g h) $$ {#eq:speed}

$$ layer.thickness + layer.reynolds(x) $$ {.unnumbered}

$$ mat(a, b; c, d) vec(x, y) = cases(1 "if" x > 0, 0 "otherwise") $$ {#eq:mat}

$$
integral_0^infinity e^(-x^2) dif x &= sqrt(pi) / 2 \
sum_(n=1)^N n &= (N(N+1)) / 2
$$ {#eq:lines}

$$ norm(velocity) = hat(x) + tilde(y) + overline(z w) + underbrace(a+b, "sum") + binom(n, k) + root(3, x) + abs(x) + bold(A) + cal(L) + RR + dot(x) + arrow(v) $$ {#eq:many}

## Method {#sec:method}

- First item
- Second item

    A paragraph of the second item.

    1. Numbered inside
    2. And again

        - Third level
- Third item

4. Starts at four
5. Five

Between lists.

1. A new list from one
2. Two

![The tank & its *waves*, at $h_0$.](tank.png){#fig:tank width="60%" alt="A long tank with a wave in it" credit="under"}

::: {#fig:two .subfigures}
![From the side](tank.png){#fig:two-a alt="The tank from the side" credit="under"}
![From above](flux.svg){alt="Three arrows into a box"}

Two panels.
:::

| Run | Depth | Speed |
|:----|------:|:-----:|
| 1   | 0.10  | $c_1$ |
| 2   | **0.20**  | 1.40  |

: The runs. {#tab:runs widths="30% 30% 40%"}

| Group | A | B | C |
|:----|------:|:-----:|:---|
| | a1 | b1 | c1 |
| x | merged | | c2 |
| y | | | c3 |
| z | 1 | 2 | 3 |

: Merged cells. {#tab:merged header=2 spans="0,0,2,1 2,1,2,2"}

```python
def speed(g, h):
    # a comment <&>
    return (g * h) ** 0.5
```

: The speed of a wave. {#lst:speed}

### Third level

#### Fourth level

Text under it.

# Results {#sec:results}

::: {#thm:speed .theorem name="Lagrange"}
Long waves travel at $sqrt(g h)$.

Whatever their length.
:::

::: {.proof}
By the shallow water equations.
:::

> A quotation set off
> from the text.

$$ E = m c^2 $$ {#eq:energy}

See @eq:energy.

\newpage

# Acknowledgements {.unnumbered}

Thanks.

# Details {#sec:details .appendix}

In the appendix, @fig:app and @eq:app.

$$ x = y $$ {#eq:app}

![In the appendix.](tank.png){#fig:app width="30%" alt="The tank again"}

::: {.symbols}
:::

::: {.acronyms}
:::

::: {.credits}
:::

::: {.index}
:::

::: {#refs}
:::
