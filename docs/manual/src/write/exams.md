# Exercises and exams

Write your questions and their solutions in one document. From it, decker makes the paper, the answer booklet and the answer key.
If you want, it makes a second [variant](../glossary.md#variant) with other numbers too.

## Start an exam

Choose **File, New exam…** and say where to keep it. You get a first question to replace, with its answer space, its solution and
its numbers. When you export, the **Edition** list has four copies: *Questions*, *Answer booklet* (to write in), *Paper with
answer spaces* (questions and spaces together) and *Answer key*.

You don't have to start there. Everything below works in any document.

decker also comes with [macros for exams](../macros.md#extensions), under **Macros, Exams**. They draw questions and numbers at
random, add a first page and a marking grid, and export all your copies at once. They need Python on your computer; nothing else on this page does,
unless it says so.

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

Click in the question and choose **Solution** in the toolbar's list, or press **Ctrl+Shift+P** and type "solution". A solution starts
under the question, after its answer space. Then write as usual. A solution can hold several paragraphs, formulas, figures, tables and lists.
In ordinary text, **Solution** turns the paragraph you're in into one.

To add the next question, press **Enter** three times at the end of the solution. After two, the cursor is
back in the question, and after three it has left the question too. Then press **Ctrl+Shift+O** for a numbered item: it gets the next number.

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

Until you ask for them, the solutions stay out of every file you export, whatever its format, and nothing in it says there were any.
References and symbols that only a solution uses are left out too. When you export, decker tells you how many solutions it left out.

To make your own copy, choose *Everything* in the **Edition** list when you export. This only applies to that file: the next
time you export, the solutions are out again.

> **Give students the file you exported, never the `.dkw` file.** The `.dkw` file always has [everything in it](../editions.md#export-an-edition).

From the command line, both copies are one line each:

```text
decker typeset exam.dkw -o paper.pdf
decker typeset exam.dkw -o key.pdf --edition all
```

## Leave room for the answers

Click in a question and choose **Insert, Answer space**. You get six ruled lines after the question. In the panel, **Form** can also
be blank paper, a box or squared paper, and you set the number of **Lines** or the **Height**. Type the **Points** there too: they're
printed at the right, such as "(2 points)".

To change a space later, click on it, or press **Down** at the end of the question: the panel shows its settings again. **Delete**
removes it.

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

For one exercise, put the cursor in it or in its heading and choose **Insert, Exercise points total**, or type
`$val.exercisePoints$`: "Exercise 1 (`$val.exercisePoints$` points)". An exercise is an **Exercise** block, or everything under a
heading. **View, Properties** shows the points too, when your cursor is in one.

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
spaces*. Check **Question text** to print the questions in the booklet too. For an answer key laid out like the booklet, choose *Answer
booklet* and show the tag `solution`: your solutions are then where the students write.

For a first page with lines for the name and the student number, choose **Macros, Exams, Add a first page** (it needs Python). You can
[use your school's page](../macros.md#change-a-macro-from-an-extension) instead of decker's. Without Python, write the page yourself: give it a tag that
only the booklet shows, and end it with a page break. In the file, the editions of such an exam are:

```toml
[editions.questions]
answers = "none"

[editions.booklet]
name = "Answer booklet"
shows = ["cover"]
answers = "booklet"

[editions.key]
name = "Answer key"
shows = ["solution"]
answers = "booklet"
question_text = true
```

Word and LaTeX files have the answer spaces too. In Markdown for pandoc, you only get them if you make a PDF or a LaTeX file from it.

## Add notes for whoever marks

Solutions work like any block that has a [tag](../editions.md): theirs is `solution`, without you typing it. You can give marking advice
the tag `marking`, and add an edition for each reader:

| Name | Shows tags |
|---|---|
| Paper | |
| Solutions for students | solution |
| Answer key | solution, marking |

For a textbook that always has its solutions, add one edition that shows `solution`.

## Add a marking grid

**Macros, Exams, Marking grid** adds a table with a line for each question, its points and an empty column for the mark. You choose
the copy it's for, usually the answer key, and only that copy prints it. Under the table, it lists the questions that have no
solution yet. Run it again when you've changed the questions, and the new grid replaces the old one. It needs Python.

## Make variant B

Two students sitting side by side can have the same questions with other numbers. This works for every number that's a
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

When you export, the **Edition** list has a copy of each edition for B, such as *Answer key B*. The letter prints wherever you write
`$val.variant$`. An exam made with **New exam…** has it in the title, so it's on the paper, the booklet and the answer key.

To make several variants at once with random numbers, choose **Macros, Exams, Draw variants**. You check the values to draw and give
the limits of each, such as `0.2 to 0.4 by 0.05`. **Draw questions from a bank** picks the questions at random too, and writes in the
answer key which seed it used, so you can draw the same ones again. Both need Python. You can also [write your own
program](../python.md#make-an-exam-from-a-bank).

## Export all the copies

Choose **File, Export as PDF…**, and **All editions** in the **Edition** list. Check the copies you want, click **Export…** and give
one file name. If you type `Midterm.pdf`, you get `Midterm - Questions.pdf`, `Midterm - Answer booklet.pdf`, `Midterm - Answer key.pdf` and so on, with one
file per variant too, such as `Midterm - Answer key B.pdf`. Editions you didn't name yourself are named in the document's language,
so a French exam gives `Midterm - Énoncé.pdf` even with English menus. The line above the pages then lists the files.

From the command line, `decker typeset midterm.dkw --all-editions` does the same.

**Macros, Exams, Export every copy** writes the same files in a folder of their own. It needs Python.

## Check that the paper and the answer key agree

**View, Problems** compares your editions, separately for each variant. It warns you when:

- a question is in one edition and not in another,
- a question's points aren't the same everywhere,
- an answer key prints a question but leaves out its solution, because of a tag you gave the solution.

A question you never wrote a solution for isn't in the list. **Macros, Exams, Check the answer key** lists those too.

## Numbers are the same in both copies

Equations, figures, tables and footnotes inside a solution have [numbers of their own](../editions.md#numbers): Equation (S1),
Figure S1. So Equation (4) in the answer key is Equation (4) in the paper too.

If only a solution cites a reference, it comes last in the answer key's reference list, so the others keep their numbers. That can't work
in two cases. If your citation style sorts the list by author, the answer key's extra entries move the numbers, and
Smith (2001) can become Smith (2001a). And in Markdown for pandoc, footnotes in solutions are counted with all the others.

If a question refers to something inside a solution, your students would see nothing there. **View, Problems** shows this as an
error. Take it out of the solution, or remove the cross-reference.
