# Exercises and exams

You can write a question and its solution in one document, and give your students a copy without the solutions.

## Write a solution

Under a question, choose **Solution** in the toolbar's list, or press **Ctrl+Shift+P** and type "solution".
Then write as usual. A solution can hold several paragraphs, formulas, figures, tables and lists. To leave it, press
**Enter** twice.

In the file, a solution is a block like a theorem:

```markdown
1.  A pump lifts 3 kg of water per second, 10 m up. What power does it need?

    ::: {.solution}
    The power is

    $$ P = dot(m) g h = 294 " W". $$ {#eq:power}
    :::
```

Indent it with four spaces to keep it in the question's list item, as above. To say more than "Solution", add a name:
`::: {.solution name="by hand"}` prints as "Solution (by hand)."

decker Write always shows your solutions, with a gray bar at their left.

## Give the paper without the solutions

Every file you export leaves the solutions out, whatever its format, and nothing in it says there were any. When you
export, decker tells you how many it left out.

To make your own copy, export a PDF and check **Solutions** in the [PDF options](export.md#pdf-options). This only counts
for that one file: the next time you export, the solutions are out again.

From the command line, both copies are one line each:

```text
decker typeset exam.dkw -o paper.pdf
decker typeset exam.dkw -o key.pdf --solutions show
```

`--solutions show` works with `decker export` too, for a key in Word or LaTeX.

If you want a document that always shows its solutions, such as a textbook, add this line at the top of its file,
between the `+++` lines:

```toml
solutions = "show"
```

## Numbers are the same in both copies

What you number inside a solution has numbers of its own: Equation (S1), Figure S1, Table S1. So a formula that is
Equation (4) in the key is Equation (4) in the paper too.

If a question refers to something inside a solution, your students would see nothing there. **View, Problems** shows this as an
error. Take it out of the solution, or remove the cross-reference.
