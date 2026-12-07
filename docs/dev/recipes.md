# Recipes

How to add one more of something that already exists. Each recipe lists **every** place to
touch; if you find another, the design is at fault and should be fixed.

Recipes are written with the stage that builds what they describe; those still to come are
listed so that the frame is known.

## Add a test case to the corpus

1. Pick the folder under `kit/tests/corpus/` (its `README.md` lists them).
2. Add a file `what-it-shows.case`: a description, then the parts the folder expects.
3. Run `cargo test` in `kit/`.

## To come

| Recipe | Written in stage |
|---|---|
| Add a kind of block to the document | 2 |
| Add an inline element | 2 |
| Add an operation | 2 |
| Add a layout option | 3 |
| Add a journal | 3, completed in 7 |
| Add a diagnostic (a check of the document) | 4 |
| Add a command (menu, shortcut, help, completion) | 5 |
| Add a LaTeX command or environment the importer understands | 7 |
| Add an export format | 7 |
| Add a kind of slide element | 8 |
