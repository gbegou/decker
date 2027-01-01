+++
title = "Midterm & second session"
language = "en"
date = "2026-12-28"
bibliography = ["references.bib"]

[[authors]]
name = "Ana Le Gall"
affiliations = []

[editions.paper]
name = "Paper"

[editions.key]
name = "Key"
shows = ["solution", "marking"]

[layout.headings]
numbering = "Problem 1"

[layout.lists]
numbering = "(a)(i)"

[layout.notes]
numbering = "*"

[layout.captions]
label = "short"

[layout.references]
form = "short"

[layout.numbering]
equations_by_section = true
equations_left = true

[layout.running]
header = { left = "{title}, {authors}", right = "{section}" }
footer = { left = "Set A 100 %", center = "{page} / {pages}" }
first_page_header = true
+++

# Gate {#sec:gate}

A gate of width $b = 2 thin "m"$ holds water.^[Fresh water.]

1. Find the force.

    $$ F = 1/2 rho g b h^2 $$ {#eq:force}

    ::: {.solution name="by hand"}
    From the pressure at the foot [@ruiz], @eq:foot:^[In still water.]

    $$ p = rho g h $$ {#eq:foot}

    1. The mean is half of it, as @thm:mean says.

    ::: {.lemma #thm:mean}
    The mean of a line is that of its ends.
    :::
    :::

    ::: {.answer squares="4cm" points="2"}
    :::

2. Find the moment.
    1. At the hinge.

        ::: {.answer lines="30" points="1.5"}
        :::

    2. At the foot.

        ::: {.answer box="2cm"}
        :::

::: {only="marking"}
Take a point off for a moment about the foot, which is

$$ M = F h / 3, $$ {#eq:marking}

as in @eq:marking.^[Two points when no unit is given.]

3. A question for the next class only.

    $$ T = 2 $$
:::

The text goes on after it.

\newpage

# Notes on @eq:force {.unnumbered}

See @sec:gate and @sec:twice.

## Twice {#sec:twice}

Again [@moreau].^[As before.]

# Tables {#sec:tables .appendix}

## Water {.appendix}

The end.
