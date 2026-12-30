# Exercises and exams

Write your questions and their solutions in one document. decker prints the paper, the answer booklet and the key from it, and
a second variant with other numbers if you want one.

## Start an exam

Choose **File, New exam…** and say where to keep it. You get a first question to replace, with its answer space, its solution and
its numbers. When you export, the **Edition** list has four copies: *Questions*, *Answers* (the booklet to write in), *Single booklet* and *Key*.

You don't have to start there. Everything below works in any document.

## Pick questions from a bank

A bank is a document like any other, with questions you want to use again. Write each one as an item of a numbered list, or as an
exercise (**Exercise** in the toolbar's list). Put its answer space and its solution in it, and its numbers in the bank's
[named values](values.md).

In your exam, click where the questions should go, choose **Insert, Questions from bank…**, and pick the bank. Check the questions
you want, and click **Insert**. If your banks are in one folder, the list at the top takes you from one to another.

Each question comes with its solution, answer space, pictures, values, notations and references. The bank doesn't change, and
nothing links the two afterwards, so you can edit the question in your exam.

If your exam already has a value with the same name but another number, decker gives the new one another name, such as `Db` for `D`,
and tells you. The question's formulas follow.

To find questions faster, put them under headings and give them [tags](../editions.md#say-who-gets-a-block), such as `easy`. The
search box looks at both. Tags on a question in the bank stay in the bank, since in your exam they'd hide it.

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

> **Give students the file you exported, never the `.dkw` file.** Your solutions are in it, whatever edition you chose last, and
> so are its older versions.

From the command line, both copies are one line each:

```text
decker typeset exam.dkw -o paper.pdf
decker typeset exam.dkw -o key.pdf --edition all
```

## Leave room for the answers

Click in a question and choose **Insert, Answer space**. You get six ruled lines after the question. In the panel, **Form** can also
be blank paper, a box or squared paper, and you set the number of **Lines** or the **Height**. Type the **Points** there too: they're
printed at the right, such as "(2 points)".

A question always stays on the same page as its answer space. If a question has parts, give each part its own space: then a part
can go to the next page, but it's never cut from its lines.

In the file, a question with its space looks like this:

```markdown
1.  How fast does the water leave the tank?

    ::: {.answer lines="8" points="2"}
    :::
```

Write `height="5cm"`, `box="5cm"` or `squares="5cm"` for the other forms, and `space="none"` for a question that needs no room but has
points. If you forget a question, **View, Problems** tells you: it warns about each one without a space when others beside it have one.

In the copy with the solutions, each solution replaces the space.

## Add up the points

Choose **Insert, Points total** where you want the total, or type `$val.points$`. If your questions add up to 20, it prints 20, so
you can write "Total: `$val.points$` points" or "/ `$val.points$`". It follows when you change a question, and each edition adds up
only the questions it shows. You also see each edition's total in **View, Document and layout**, under **Editions**.

If you add a value named `points` to `values.toml`, that value is printed instead of the total, and **View, Problems** tells you.

If a question has parts, give points to the parts or to the question, not to both: decker would count them twice.

**View, Problems** lists the questions without points as soon as others have some.

## Print an answer booklet

Some teachers hand out the questions, and a second booklet to write in. As soon as your exam has answer spaces, the **Edition**
list has both when you export:

| Edition | What it prints |
|---|---|
| Without tagged blocks | The questions, with a space under each one |
| Questions | The questions alone |
| Answer booklet | The spaces alone, each with its question number and points |
| Everything | The questions with their solutions |

The numbers are the same in all four. The answer booklet keeps your section headings, so students can find their way.

If you add [editions](../editions.md) of your own, each has an **Answers** list: *Under each question*, *Answer booklet* or *No answer
spaces*. Check **Question text** to print the questions in the booklet too. For a key laid out like the booklet, choose *Answer
booklet* and show the tag `solution`: your solutions are then where the students write.

To put something of your own in the booklet, such as a first page with a line for the name, give it a tag that only the booklet shows, and
end it with a page break. In the file, the editions of such an exam are:

```toml
[editions.questions]
answers = "none"

[editions.booklet]
name = "Answer booklet"
shows = ["cover"]
answers = "booklet"

[editions.key]
shows = ["solution"]
answers = "booklet"
question_text = true
```

Word and LaTeX files have the answer spaces too. In Markdown for pandoc, you only get them if you make a PDF or a LaTeX file from it.

## Add notes for whoever marks

Solutions work like any other [edition](../editions.md): they have the tag `solution` without you typing it. So you can add blocks of
your own, such as marking advice with the tag `marking`, and say who gets what:

| Name | Shows tags |
|---|---|
| Paper | |
| Solutions for students | solution |
| Key | solution marking |

For a textbook that always has its solutions, add one edition that shows `solution`.

## Make variant B

Your neighbor's paper can have the same questions with other numbers. This works for every number that's a
[named value](values.md).

Open **View, Notations**, and click **New variant** next to **Values**. The list now shows variant B. Click **Edit** next to a
value, and give it the number for B. Whatever you don't change is the same as in variant A.

Your answers follow if decker [computes them](values.md#let-decker-compute-a-value). In variant B, the flow rate below comes from B's
diameter:

```toml
[values.Q]
compute = "pi * D^2 / 4 * U"
unit = "m^3/s"
digits = 2
```

When you export, the **Edition** list has a copy of each edition for B, such as *Key B*. The letter prints wherever you write
`$val.variant$`. An exam made with **New exam…** has it in the title, so it's on the paper, the booklet and the key.

To draw the questions and the numbers at random, use [Python](../python.md#make-an-exam-from-a-bank).

## Check that the paper and the key agree

**View, Problems** compares your editions, separately for each variant. It warns you when:

- a question is in one edition and not in another,
- a question's points aren't the same everywhere,
- a key prints a question but leaves out its solution, because of a tag you gave the solution.

A question you never wrote a solution for isn't in the list.

## Numbers are the same in both copies

What you number inside a solution has numbers of its own: Equation (S1), Figure S1, Table S1, footnote S1. So a formula that is
Equation (4) in the key is Equation (4) in the paper too.

If only a solution cites a reference, it comes last in the key's reference list, so the others keep their numbers. That can't work
in two cases. In a style that sorts its list by author, the key's list has more entries than the paper's, so numbers move, and
Smith (2001) can become Smith (2001a). And Markdown for pandoc has no footnotes with a mark of their own, so pandoc counts them all together.

If a question refers to something inside a solution, your students would see nothing there. **View, Problems** shows this as an
error. Take it out of the solution, or remove the cross-reference.
