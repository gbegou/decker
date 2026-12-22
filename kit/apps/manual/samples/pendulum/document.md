+++
title = "The period of a pendulum at large amplitude"
language = "en-GB"
keywords = ["pendulum", "non-linear oscillation"]
bibliography = ["references.bib"]
affiliations = ["Department of Physics, University of Brest"]
abstract = """
The period of a pendulum is often said not to depend on its amplitude.
We time a pendulum of one metre at nine amplitudes and compare it with the exact period."""

[[authors]]
name = "Ana Lopes"
affiliations = [1]
email = "ana@example.org"
corresponding = true

[[authors]]
name = "Jonas Weber"
affiliations = [1]
+++

# Introduction {#sec:intro}

A pendulum that swings a little keeps time: its period depends on its length only.
Swung further, it slows down, and the difference is easy to measure with a stopwatch [@nelson1986].
This paper measures it up to an amplitude of 120°.

# The exact period {#sec:theory}

For small swings the period is

$$ period_0 = 2 pi sqrt(length / g) $$ {#eq:small}

where $length$ is the length and $g$ the acceleration of gravity.
At an amplitude $amplitude$ the period is longer [@baker2005; @lima2006]:

$$ period = period_0 (1 + amplitude^2 / 16 + 11 amplitude^4 / 3072 + dots.c) $$ {#eq:series}

We compute the whole series with the @agm, which needs four steps.

# Measurements {#sec:results}

The pendulum of @fig:setup is a steel ball on a thin rod.
We let it go from rest and time ten swings.

![The pendulum: a ball at the end of a rod of length $length$.](figures/pendulum.png){#fig:setup width="35%"}

@fig:period and @tab:period give the period over that of small swings, @eq:small.

![The period against the amplitude: exact, to second order, and measured.](figures/period.png){#fig:period width="75%"}

| Amplitude | Exact | Measured |
|:----------|------:|---------:|
| 30°       | 1.017 |    1.019 |
| 60°       | 1.073 |    1.071 |
| 90°       | 1.180 |    1.172 |
| 120°      | 1.373 |    1.369 |

: The period, over that of small swings. {#tab:period}

The second order is good to one part in a hundred up to 70° or so; beyond, the next term of @eq:series is needed.

# Conclusion

At 90° the period is 18 % longer than for small swings.
No clock should swing that far.

::: {#refs}
:::
