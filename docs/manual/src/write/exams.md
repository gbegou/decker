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

Every file you export leaves the solutions out, whatever its format, and nothing in it says there were any. A reference
that only a solution cites isn't in the exported `.bib` file, and a symbol that only a solution uses isn't in the list of symbols. When you
export, decker tells you how many it left out.

To make your own copy, choose *Everything* in the **Edition** list when you export. This only counts for that one file: the next
time you export, the solutions are out again.

From the command line, both copies are one line each:

```text
decker typeset exam.dkw -o paper.pdf
decker typeset exam.dkw -o key.pdf --edition all
```

## Add notes for whoever marks

Solutions work like any other [edition](editions.md): they have the tag `solution` without you typing it. So you can add blocks of
your own, such as marking advice with the tag `marking`, and say who gets what:

| Name | Shows tags |
|---|---|
| Paper | |
| Solutions for students | solution |
| Key | solution marking |

For a textbook that always has its solutions, add one edition that shows `solution`.

## Give each group other numbers

Write the numbers in your questions as [named values](values.md), and keep one file of values for each variant. The
questions stay the same, and each paper prints its own numbers:

```text
decker typeset exam -o paper-B.pdf --values values-B.toml
decker typeset exam -o key-B.pdf --values values-B.toml --edition all
```

## Numbers are the same in both copies

What you number inside a solution has numbers of its own: Equation (S1), Figure S1, Table S1, footnote S1. So a formula that is
Equation (4) in the key is Equation (4) in the paper too.

If only a solution cites a reference, it comes last in the key's reference list, so the others keep their numbers. That can't work
in two cases. In a style that sorts its list by author, the key's list has more entries than the paper's, so numbers move, and
Smith (2001) can become Smith (2001a). And Markdown for pandoc has no footnotes with a mark of their own, so pandoc counts them all together.

If a question refers to something inside a solution, your students would see nothing there. **View, Problems** shows this as an
error. Take it out of the solution, or remove the cross-reference.
