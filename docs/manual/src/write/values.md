# Named values

A diameter that appears in your text, in a table and in three formulas is easy to forget in one of them. Give it a name
instead, and write the number once. Next time it changes, every page follows.

This is also how you make variants of an [exam](exams.md): the same questions with other numbers.

## Add a value

Open **View, Notations**. Your values are at the bottom, under your notations. Click **New value** and fill in:

- **Name**: letters and digits, starting with a letter, such as `D1`.
- **Value**: the number. It can also be a word, such as `water`.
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

Numbers follow your document's language, so `val.D1` prints 0,250 m in French. Numbers from a million up, or smaller than
0.0001, are written with a power of ten.

If you change a value's name, your formulas change with it. **View, Problems** lists any name you use that has no value,
and the values you never use.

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
```

If your document is a single file, use the window or [Python](../python.md#named-values) instead.

## Make a variant

Copy `values.toml` to `values-B.toml` and change the numbers. When you export a PDF, the
[PDF options](export.md#pdf-options) now have a **Values** list: choose `values-B.toml` there. From the command line:

```text
decker typeset exam -o paper-A.pdf
decker typeset exam -o paper-B.pdf --values values-B.toml
```

`decker export` takes `--values` too. If the other file lacks a value your document uses, decker tells you which one, and
exports nothing.

## What your readers get

An exported file, whatever its format, holds the numbers and not their names. A value nothing prints, such as an answer
you've computed, isn't in it.
