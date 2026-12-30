# Editions

Sometimes two readers need two copies of the same document. Your client gets a report, and your team gets the same report with
the costs in it. Keep both in one document, and make an edition for each.

## Say who gets a block

Click in the paragraph, or select several blocks. Choose **Format, Only in**, and type a tag, such as `internal`. A tag is a
word you make up. A block can have several, with spaces between them.

A block with tags is only printed in the editions that show one of its tags. A block without tags is always printed. A new
block gets tags by itself in two cases: you press **Enter** at the end of a tagged block, or you insert it between two blocks with the
same tags.

Tags add up when one block is inside another. A paragraph tagged `long` inside a part tagged `internal` is only in the editions
that show both. The panel tells you when what you selected is inside a tagged part.

If you press **Backspace** between two paragraphs with different tags, decker doesn't join them: the words of one would end up in
copies they aren't meant for. It doesn't paste a tagged block into a table cell, a caption or a note either.

## Add your editions

Open **View, Document and layout**, and click **Add edition** under **Editions**. Give it a name, and list the tags it shows.
For the report, you'd have two:

| Name | Shows tags |
|---|---|
| For the client | |
| Internal | internal |

If you don't choose an edition when you export, you get the first one. So put the copy that's safe to send first. **Make default** moves
an edition to the top.

An edition can also have a **Values file**, if it prints other [named values](values.md#make-a-variant).

## Export one

When your document has editions, decker asks which **Edition** you want each time you export, whatever the format. *Everything*
leaves nothing out.

What an edition leaves out isn't in the file at all: not the text, not its pictures or comments, and not the references that nothing else
cites. decker tells you how many parts it left out.

> **Send the file you exported, not your document.** The `.dkw` file has every edition in it, and its older versions too. So does a
> document you [share](versions.md). Your values files and any Typst or LaTeX code of your own have no tags: the code is copied
> into Typst and LaTeX exports as you wrote it.

From the command line, use the name between the brackets in the file, such as `internal`:

```text
decker typeset survey.dkw -o survey.pdf
decker typeset survey.dkw -o survey-internal.pdf --edition internal
```

To check a copy before you send it, choose **View, Edition**. The pages dim what that edition leaves out.

## In the file

```markdown
+++
title = "Survey of the north pier"

[editions.client]
name = "For the client"

[editions.internal]
name = "Internal"
shows = ["internal"]
+++

The pier can stay open. Two piles need repair before winter.

::: {only="internal"}
We found the first crack late, so the dive cost twice what we planned:

$$ C = 2 times 4200 " €". $$ {#eq:cost}
:::

We'll come back in April.
```

## Numbers

Equations, figures, tables, notes and theorems in a tagged block have numbers of their own, starting with the tag's first letter: the cost
above is Equation (I1). Equations that share a number there are (I1a) and (I1b). That way, Equation (3) is the same
equation in every copy. Headings in a tagged block have no number. If a block has several tags, the first one that the edition shows gives the letter.

To choose another letter, or to number a tag with everything else, add this between the `+++` lines:

```toml
[tags.internal]
letter = "N"

[tags.draft]
apart = false
```

[Solutions](exams.md) have the letter S, and `[tags.solution]` changes it.

## What decker checks

**View, Problems** shows an error when a cross-reference points to something an edition leaves out, and it names the edition. Give both
blocks the same tags, or remove the cross-reference. It also warns you about a tag that no edition shows, since a typing mistake would
leave that block out of every copy.

If you and a co-author put the same block in different editions, decker doesn't guess: you choose when you
[receive their changes](versions.md).

Presentations have editions too: see [A short version of your talk](../stage/slides.md#a-short-version-of-your-talk).
