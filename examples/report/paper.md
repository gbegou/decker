+++
title = "Waves in a tank"
date = "May 2026"
language = "en"
keywords = ["surface waves", "dispersion"]
affiliations = ["Department of Waves, University of Somewhere", "Institute of Heat"]
abstract = "We measure how fast waves travel in a tank, from shallow to deep water, and compare with the dispersion relation $omega^2 = g k tanh(k h)$."

[[authors]]
name = "Ada Lovelace"
affiliations = [0]
email = "ada@example.org"
corresponding = true

[[authors]]
name = "Joseph Fourier"
affiliations = [0, 1]
+++

# Introduction {#sec:intro}

In shallow water the speed depends on depth only, $c = sqrt(g h)$, while in deep water it depends on the wavelength. **Long waves** feel the bottom first, and a tank of *finite depth* shows both regimes as the frequency of the wavemaker is raised.

# Method

The tank is fitted with:

- a wavemaker at one end;
- probes every metre, read at 100 Hz;
  - two of them near the beach.

![The tank, of depth $h$: waves travel at speed $c$ from the wavemaker to the beach.](figures/tank.fig.json){#fig:tank}

The frequency and the wavenumber are tied by @eq:dispersion, discussed in @sec:intro.

$$ omega^2 = g k tanh(k h) $$ {#eq:dispersion}

In the two limits,

$$
c &= sqrt(g h) quad "for" k h << 1, \
c &= sqrt(g / k) quad "for" k h >> 1.
$$ {-}

# Results

| Depth (cm) | Speed (m/s) |
|------------|-------------|
| 2          | 0.44        |
| 10         | 0.99        |
Table: Measured speeds. {#tab:speeds}

The speeds of @tab:speeds follow the shallow-water law within 2 %.

# Acknowledgements {-}

We thank the workshop for the tank.
