# Theory {#ch:theory}

The depth is that of @eq:depth, the tank that of @fig:tank, and the method that of @sec:measured.

## Shallow water {#sec:shallow}

$$ c = sqrt(g h) $$ {#eq:speed}

::: {#thm:speed .theorem name="Lagrange"}
Long waves travel at $sqrt(g h)$.
:::

```python
def speed(g, h):
    return (g * h) ** 0.5
```

: The speed of a wave. {#lst:speed}

As @thm:speed and @lst:speed say, with the @cfd again.
