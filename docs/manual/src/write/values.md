# Named values

A diameter that appears in your text, in a table and in three formulas is easy to forget in one of them. Give it a name
instead, and write the number once. Next time it changes, every page follows.

This is also how you make [variants](../glossary.md#variant) of an [exam](exams.md): the same questions with other numbers.

## Add a value

Open **View, Notations**. Your values are at the bottom, under your notations. Click **New value** and fill in:

- **Name**: letters and digits, starting with a letter, such as `D1`.
- **Value**: the number. It can also be a word, such as `water`, or a [computation](#let-decker-compute-a-value).
- **Unit**: type it as it comes, like `m`, `kg m^-3` or `m^2/s`, or leave it empty.
- **Significant figures**: how many to print. If you leave it empty, decker prints the number as you typed it.
- **Meaning**: a reminder for you. It never prints.

## Use it

Click **Insert** next to the value, or type its name in a formula:

| You type | It prints |
|---|---|
| `val.D1` | 0.250 m |
| `num.D1` | 0.250 |

In a sentence, put it between dollar signs, because a value only works inside a formula: "The pipe is `$val.D1$` wide."
Use `num` where the unit would get in the way, as in `$A = pi num.D1^2 / 4$`.

Numbers follow your document's language, so `val.D1` prints 0,250 m in French. Numbers from a million up, or below 0.0001,
print with a power of ten.

If you change a value's name, your formulas change with it. If you type a name that has no value,
the formula turns red in your text, such as `val.P`, and **View, Problems** says "No value is named P." An equation
on a line of its own says it on the page, in a red box. Correct the name, or add the value. **Problems** also lists the values you never use.

## Let decker compute a value

Type `=` in the **Value** field, then the computation, with your other values by name:

```text
= pi * D1^2 / 4 * U1
```

When you change `D1`, the result follows. You can use `+`, `-`, `*`, `/`, `^`, brackets, `pi`, `sqrt`, `exp`, `ln`, `sin`, `cos` and
`tan`, with angles in radians. A computed value can use another one, and decker doesn't round in between.

decker doesn't check units. Give your values in units that go together, such as meters and seconds, and type the result's
unit yourself. If you leave **Significant figures** empty, you get three.

For anything longer, such as a table to read or an equation to solve, compute it in [Python](../python.md#named-values).

## The values file

decker keeps your values in `values.toml`, next to your text. You can edit it by hand too:

```toml
[values.D1]
value = 0.25
unit = "m"
digits = 3
description = "inlet diameter"

[values.fluid]
value = "water"

[values.A]
compute = "pi * D1^2 / 4"
unit = "m^2"
```

If your document is a single file, use the window or [Python](../python.md#named-values) instead.

## Make a variant

Click **New variant**. decker makes `values-B.toml`, and the list beside the button lets you go from one variant to the other. Change the
numbers that are different in B. The file holds only those:

```toml
[values]
variant = "B"

[values.D1]
value = 0.3
```

Everything else comes from `values.toml`: the other numbers, and each value's unit and significant figures. Computed values are
computed again with B's numbers. To go back to the first number, click **Use main value**.

`$val.variant$` prints the letter, A or B.

If your document has [editions](../editions.md), the **Edition** list also has a copy of each one that prints B. Otherwise, choose
`values-B.toml` under **Values** in the [PDF options](export.md#pdf-options). From the command line:

```text
decker typeset exam -o paper-A.pdf
decker typeset exam -o paper-B.pdf --values values-B.toml
```

`decker export` takes `--values` too. If you misspell a name in `values-B.toml`, decker tells you which one, and exports nothing.

## What your readers get

An exported file has the numbers but not their names, whatever its format. If a value doesn't print anywhere, such as an
answer you've only computed, it isn't in the file.
