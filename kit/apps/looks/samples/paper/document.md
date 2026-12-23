+++
title = "Resonant amplification of internal tides over a stratified ridge"
language = "en"
bibliography = ["references.bib"]
keywords = ["internal waves", "stratified flows", "topographic effects"]
affiliations = ["Institute of Fluid Mechanics, Toulouse", "Department of Physics, University of Bergen"]
abstract = """
Internal tides carry a large part of the energy that keeps the deep ocean mixed. We measure, in a rotating tank, the waves radiated by an oscillating flow over a Gaussian ridge, and show that the energy flux has a sharp maximum when the slope of the ridge matches the angle of the waves. A linear theory without adjustable parameter predicts the position of the maximum within 4 %.
"""

[[authors]]
name = "Ana Lopes"
affiliations = [1]
email = "ana.lopes@example.org"
corresponding = true

[[authors]]
name = "Marc Vidal"
affiliations = [2]
+++

# Introduction {#sec:introduction}

The barotropic tide, when it flows over the relief of the ocean floor, radiates internal waves in the stratified water above. Their breaking supplies about half of the power needed to maintain the abyssal circulation [@garrett2007; @munk1998]. How much of the tide is converted depends on the ratio of the **slope of the relief** to the slope of the wave rays, and near the critical value $gamma = 1$ the linear theory of @bell1975 *diverges*.

Laboratory measurements near this value are scarce.^[The difficulty is to separate the radiated waves from those reflected by the walls of the tank.] We report here experiments at a fixed stratification, where the forcing frequency $omega$ is swept across resonance. @sec:setup describes the tank and @sec:results the results.

# Experimental set-up {#sec:setup}

The tank is 6 m long and is filled with salt water of constant buoyancy frequency $N$. A ridge of height $h_0$ oscillates at the bottom with the velocity $U(t) = U_0 cos omega t$. Three numbers govern the flow:

- the excursion parameter $U_0 \/ omega L$, kept below 0.1;
- the ratio of the slopes $gamma$, varied from 0.4 to 1.8;
- the Reynolds number, always above $2 times 10^3$.

## Governing equations

In the linear, inviscid limit the stream function $psi$ of the radiated waves satisfies

$$ (partial^2)/(partial t^2) nabla^2 psi + N^2 (partial^2 psi)/(partial x^2) = 0, $$ {#eq:waves}

with $psi = U(t) h(x)$ on the relief. The solutions of @eq:waves of frequency $omega$ propagate along rays inclined at an angle $theta$ to the horizontal, where

$$ sin theta = omega / N, quad quad P = (pi)/(4) rho_0 U_0^2 h_0^2 N sqrt(1 - omega^2 / N^2). $$ {#eq:flux}

![The tank, seen from the side. The ridge (dark) oscillates horizontally; the rays leave it at the angle $theta$.](tank.svg){#fig:tank width=70%}

# Results {#sec:results}

The measured flux is given in @tab:flux for the four series. The maximum is reached at $gamma = 1.02 plus.minus 0.03$, as the theory predicts.

| Series | $omega \/ N$ | $gamma$ | $P$ (mW/m) | Theory |
|:-------|-----:|-----:|-----:|-----:|
| A | 0.31 | 0.62 | 1.8 | 1.7 |
| B | 0.42 | 0.88 | 3.9 | 3.6 |
| C | 0.47 | 1.02 | 6.4 | 6.6 |
| D | 0.58 | 1.38 | 2.9 | 2.7 |

: Energy flux radiated on each side of the ridge. {#tab:flux}

## Reduction of the data

1. The velocity field is measured by particle image velocimetry.
2. The pressure is integrated from the momentum equation.
3. The flux $chevron.l p' bold(u)' chevron.r$ is averaged over ten periods.

The last step takes a few lines of Python:

```python
def flux(p, u, period):
    """Mean of p'u' over whole periods, in W/m."""
    n = len(p) // period * period
    return np.mean(p[:n] * u[:n], axis=0)
```

: The average over whole periods. {#lst:flux}

::: {#thm:bound .theorem name="Upper bound"}
For a relief of finite height the flux radiated at the critical slope is bounded by $2 P$.
:::

> The ocean is not a tank, but it obeys the same equations.

# Conclusion

The conversion of the tide is largest at the critical slope and stays finite there. The measurements agree with the linear theory up to $gamma approx 0.9$, and the bound above holds in every series.

::: {#refs}
:::
