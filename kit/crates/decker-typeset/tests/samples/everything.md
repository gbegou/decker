+++
title = "Waves in a *shallow* tank"
date = "7 December 2026"
language = "en"
keywords = ["waves", "tanks"]
affiliations = ["University of Brest", "Institute of Tides"]
abstract = """
We measure waves in a tank.
They are small."""

[[authors]]
name = "Ana Le Gall"
affiliations = [1]
email = "ana@example.org"
corresponding = true

[[authors]]
name = "Ben Okoro"
affiliations = [1, 2]

[[comments]]
id = 1
text = "Is this the right depth?"
author = "Ben"
+++

::: {.contents}
:::

# Introduction {#sec:intro}

Waves in a tank are *small*, **steep** or `coded`, and cost 5 \$ -- or 1.5 #tags.
The speed is $c = sqrt(g h)$ as in @eq:speed, see @fig:tank, @tab:runs and @sec:method.^[A note with *style*.]
A [commented passage]{.comment id="1"} and a [link](https://example.org).
Something [added]{.insertion author="Ana" date="2026-12-07T10:00:00Z"} and [removed]{.deletion author="Ana" date="2026-12-07T10:00:00Z"}.

$$ c = sqrt(g h) $$ {#eq:speed}

$$ a + b $$ {.unnumbered}

## Method {#sec:method}

- First item
- Second item

    A paragraph of the second item.

    1. Numbered inside
    2. And again
- Third item

4. Starts at four
5. Five

![The tank, seen from above.](tank.png){#fig:tank width="60%"}

| Run | Depth | Speed |
|:----|------:|:-----:|
| 1   | 0.10  | 0.99  |
| 2   | 0.20  | 1.40  |

: The runs. {#tab:runs}

```python
def speed(g, h):
    return (g * h) ** 0.5
```

: The speed of a wave. {#lst:speed}

::: {#thm:speed .theorem name="Lagrange"}
Long waves travel at $sqrt(g h)$.

Whatever their length.
:::

::: {.proof}
By the shallow water equations.
:::

> A quotation set off
> from the text.

\newpage

# Acknowledgements {.unnumbered}

Thanks to the tank, see @thm:speed and @nowhere.

# Details {#sec:details .appendix}

In the appendix, an unsound formula $sqrt(a$ and a sound one $x$.
