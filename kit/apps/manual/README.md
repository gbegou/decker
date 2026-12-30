# The pictures and the keys of the manual

The [manual](../../../docs/manual/src/index.md) shows the running programs. Its pictures are never edited by hand:
a script starts the programs on a sample paper and a sample talk, does what the page says, and takes them.

In `kit/apps`, after `npm ci` and `cargo build -p decker`:

```text
npm run manual:pictures                     takes every picture (a few minutes)
npm run manual:pictures -- write-figure     takes one, or several
npm run manual:keys                         writes the page of commands and keys
npm run manual:keys -- --check              fails when that page is stale (part of check.mjs)
```

It needs Python with Pillow, to make the files small, and a Chromium: `npx playwright install chromium`, or its
path in `DECKER_CHROMIUM`.

| File | What |
|---|---|
| `samples/` | the paper, the talk, a report with two editions (`pier`) and two libraries (`small-library` lacks some of the paper's entries); `figures.py` draws the figures |
| `rig.mjs` | starts `decker serve`, the pages and the browser; copies the samples in a temporary folder |
| `shots.mjs` | one entry per picture: what to do before taking it |
| `keys.mjs` | writes `docs/manual/src/keys.md` from the table of commands |

**A new picture**: add an entry to `pictures` in `shots.mjs`, take it, **look at it**, show it in a page.
`check-docs.mjs` fails for a picture that no page shows. **When the look of a program changes**, take them all again
and look at each: a script can take a perfect picture of the wrong moment.
