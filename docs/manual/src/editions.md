# Editions

Sometimes two readers need two copies of the same work. Your client gets a report, and your team gets the same report with
the costs in it. Your students get an exam, and your colleagues get it with the answers. Keep everything in one file, and make
an edition for each reader.

It works the same way everywhere:

- You put **tags** on what isn't for everyone. A tag is a word you make up, such as `in-house`. Name it after the copy
  that shows it.
- An **[edition](glossary.md#edition)** shows some tags. It prints whatever has one of them, and everything without a tag.

So something without tags is always there, and you only tag the exceptions.

## Documents

### Say who gets a block

Click in the paragraph, or select several blocks. Choose **Format, Show in…**, and type a tag. If your document has tags
already, click one instead. A block can have several.

![A paragraph for one edition](images/write-show-in.png)

A new block gets tags by itself in two cases: you press **Enter** at the end of a tagged block, or you insert it between two
blocks with the same tags.

Tags add up when one block is inside another. A paragraph tagged `long` inside a part tagged `in-house` is only in the editions
that show both. The panel tells you when what you selected is inside a tagged part.

If you press **Backspace** between two paragraphs with different tags, decker doesn't join them: the words of one would end up in
copies they aren't meant for. It doesn't paste a tagged block into a table cell, a caption or a note either.

### Add your editions

Open **View, Document and layout**, and click **Add edition** under **Editions**. Give it a name, and list the tags it shows.
For the report, you'd have two:

| Name | Shows tags |
|---|---|
| For the client | |
| In-house | in-house |

![The two editions in the document panel](images/write-editions.png)

If you don't choose an edition when you export, you get the first one. So put the copy that's safe to send first. **Make default** moves
an edition to the top.

An edition can also have a **Values file**, if it prints other [named values](write/values.md#make-a-variant).

Your tags are listed under the editions. To rename one, type the new name there: decker changes it on every block and in every edition.

### Numbers

Equations, figures, tables, notes and theorems in a tagged block have numbers of their own, starting with the tag's first
letter: an equation tagged `in-house` is Equation (I1). That way, Equation (3) is the same equation in every copy. Headings in
a tagged block have no number.

Equations that share a number there are (I1a) and (I1b). If a block has several tags, the letter comes from the first one that
the edition shows.

To use another letter, type it next to the tag in the **Tags** list. If you'd rather count a tag with everything else, check
**Number with the rest**: the numbers after it then differ from one copy to the next.

## Slides

Every presentation has two editions from the start: the **Talk**, which you present, and the **Handout**, which you print. **Show in** in the
panel has a button for each. Choose nothing, and the slide is in both.

| Show in | In the talk | In the handout | Mark in the strip |
|---|---|---|---|
| nothing | yes | yes | |
| Talk | yes | no | T |
| Handout | no | yes | H |
| Draft | no | no | D |

The **⋯** button of a slide and the **Slide** menu have the same choices. If you select several slides in the strip, you change them together.

A slide goes in or out whole, so you can't tag one of its text boxes. If your handout needs a fuller slide than your talk,
[duplicate the slide](stage/slides.md) and make one for each.

### A short version of your talk

You have an hour's talk, and a workshop gives you twenty minutes. Instead of making a copy, add an edition:

1. Click an empty part of a slide, scroll down the panel to **Editions** and click **Add edition**. Call it "Short". Its tag
   is then `short`.
2. Go to a slide the short talk can do without, and click **Talk** and **Handout** under **Show in**.
3. If the short talk needs a slide of its own, such as a summary of what you skipped, click **short** there.

An edition numbers its own slides 1, 2, 3. It can also have a **Values file**, if it prints other
[named values](write/values.md#make-a-variant).

## Exams

Solutions have the tag `solution` without you typing it, so they stay out of the paper your students get. When you export, you can choose
the paper, the solutions or an answer booklet without adding any edition. [Exercises and exams](write/exams.md) explains how.

## Presenting

decker Talk presents the talk, unless you're looking at another edition in decker Stage when you start. You can also
[change editions while you present](talk/presenting.md#presenting-another-edition).

## Look at an edition

Choose **View, Edition…**. The pages dim what that edition leaves out, and in decker Stage the slides it doesn't have turn pale. Choose
*Everything*, or *Every slide*, to see it all again.

While you look at an edition:

- **Copy** leaves out what's dimmed, and decker tells you how many parts it left out. If everything you selected is dimmed, you get it
  anyway. If you copy a few words from a tagged paragraph, they lose its tags and take those of the paragraph you paste them in.
- **Cut** takes everything you selected, so nothing gets lost.
- The Typst and LaTeX [sources](source.md) show that edition. The decker source is your file, so it always has everything.
  The panel tells you which one you're reading.

## Export an edition

decker asks which **Edition** you want when there's a choice, whatever the format. *Everything* leaves nothing out.

![The edition in the PDF box](images/write-pdf-edition.png)

To export several editions as PDF, choose **All editions** at the end of the list, and check the ones you want. You choose the
file name once: `survey.pdf` becomes `survey - In-house.pdf` and so on. If some of these files are already in the folder,
decker asks before it replaces them. Afterwards, the line above the pages lists what it wrote.

![All editions in the PDF box](images/write-pdf-all.png)

In a presentation, *Every slide* isn't checked at first, because it has your drafts. Nor is *Everything* in a document with
editions of your own. Check it if you want that copy too.

What an edition leaves out isn't in the file at all: not the text, not its pictures, comments or speaker notes, and not the references that
nothing else cites. In decker Write, a line above the pages tells you how many parts it left out.

> **Send the file you exported, not your document.** The `.dkw` or `.dks` file has every edition in it, and its older versions too. So does
> a document you [share](write/versions.md). Your values files and any Typst or LaTeX code of your own have no tags: the code is copied
> into Typst and LaTeX exports as you wrote it.

From the command line, use the name between the brackets in the file, such as `in-house`:

```text
decker typeset survey.dkw -o survey.pdf
decker typeset survey.dkw -o survey-in-house.pdf --edition in-house
decker typeset pier-talk.dks --per-click --edition short
decker typeset survey.dkw --all-editions
```

`--all-editions` writes one file for each edition, such as `survey-in-house.pdf`.

## In the file

A document has its editions between the `+++` lines:

```markdown
+++
title = "Survey of the north pier"

[editions.client]
name = "For the client"

[editions.in-house]
name = "In-house"
shows = ["in-house"]

[tags.in-house]
letter = "N"
+++

The pier can stay open. Two piles need repair before winter.

::: {only="in-house"}
We found the first crack late, so the dive cost twice what we planned:

$$ C = 2 times 4200 " €". $$ {#eq:cost}
:::

We'll come back in April.
```

What you choose under **Show in** is written `only`. To number a tag with the rest, write `apart = false` under
`[tags.in-house]`. In a presentation, a slide has [`only = ["short"]`](slide-source.md).

## What decker checks

**View, Problems** shows an error when a cross-reference points to something an edition leaves out, and it names the edition. Give both
blocks the same tags, or remove the cross-reference. It also warns you about a tag that no edition shows, since a typo would
leave that block or slide out of every copy.

If you and a co-author put the same block in different editions, decker doesn't guess: you choose when you
[receive their changes](write/versions.md).
