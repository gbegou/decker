# Versions and working with others

## Versions

Save a version when you reach a point you may want to come back to: "sent to the group", "submitted".
Versions are kept inside the document file, so they travel with it.

Open the panel with **File, Versions**, say in a few words what changed if you like, and click
**Save version**.

![Two versions](../images/write-versions.png)

Each version in the list has two buttons:

- **Compare** shows what has changed since then, on pages of its own.
- **Restore** puts the document back as it was. decker saves what you have now as a version first,
  so you can always change your mind.

![What changed since a version](../images/write-compare.png)

A comparison only shows; it never touches your document. New words are underlined and removed ones struck out, each with
the name of whoever wrote it. The list beside the pages also has what the pages can't mark: a new
title, a layout option, a picture that was replaced. **Previous change** and **Next change** take you from one to the
next. **Export as PDF…** saves the marked pages, for a reviewer who wants to see what you did. **Close comparison** or
Esc takes you back.

Saving with Ctrl+S only writes the file. It doesn't make a version.

Stage has the same panel for presentations, but without **Sharing**. There, **Compare** lists the
[slides that changed](../stage/slides.md#versions).

## Working with others

Each of you works on your own copy, and the copies meet in a **shared place**. That can be a folder you
can all reach, such as a network drive or a synchronized folder, or a git repository.

**To share a document**, open the same panel, enter the folder or the repository's web
address under **Sharing**, and click **Share**. A repository's address has to start with `https://`: the `ssh` one
doesn't work. Then click **Send**: until you do, there is nothing for the others to join. **Send** gives them the
document with all its versions, so they can read older ones too.

**To join one**, choose **Join shared document…** on the start screen. Enter the folder or web address you were
given, click **Download copy…**, and choose where to save your copy. decker suggests the document's title as the file name.

From then on, you both use two buttons:

- **Send** gives your changes to the others. If you have unsaved changes, decker saves them as a
  version first.
- **Receive changes** brings theirs in, as tracked changes with their names. Accept or reject
  them, then send. decker tells you how many wait for you, or that there's nothing left to decide because the others
  already accepted everything.

Before it receives, decker saves what you have as a version. If the result isn't what you wanted, use
Undo, or **Restore** that version.

## Without opening decker

The same buttons exist as commands, which is handy in a script:

```text
decker share report.dkw /shared/report        choose where you share it
decker send report.dkw
decker join /shared/report ben.dkw            your co-author does this once
decker receive report.dkw                     says what arrived and what to look at
decker review report.dkw                      lists what waits for you
decker review report.dkw --accept             accepts all the changes
```

See [The command line](../command-line.md#versions-and-co-authors), or [Python](../python.md#versions-and-co-authors).

## When you both changed the same thing

There's no need to take turns. Say a paragraph has three sentences. You correct the first while Ben
rewrites the last: you get both. The same goes for two rows of a table, and for a caption you reword under a picture Ben replaced.

After **Receive changes**, a line above the pages tells you what to look at. A *conflict* is a place where you both changed
the same words, so decker can't keep both. Nothing is lost: both versions are in your document until you choose. What it says
you *kept* is your own version, where you both changed something outside the text.

- **You both changed the same words.** You wrote "0.52 of the chord" and Ben wrote "48 % of the chord". The page shows
  yours struck out and Ben's inserted. Accept to take Ben's, or reject to keep yours. When both of you change
  a number, decker always asks.
- **You both changed a sentence, in different words.** Both changes are in. Read the sentence again, as
  it may need a third touch.
- **Ben moved a section.** The line says so ("Section 3.2 moved after Section 4.1"), and it's
  already moved in your copy, with your edits in it. Nothing marks it on the page, so use Undo if you disagree.
  It tells you the same way when he changed the title block or the layout.
- **You both changed something outside the text**, such as an entry in the bibliography. Yours stays, and you choose
  under **Review, Changes and comments**. The next section shows how.
- **You both used one name for two things.** You added a paper as `ito2001`, and so did Ben, but his is another
  paper. Both are in, and his is now `ito2001ice`. His citations follow. decker does the same with two pictures.

If one of you deletes a paragraph that the other edits or comments on, it stays until you choose.

Comments travel too, with their replies. Once one of you resolves a comment, it's resolved for both.

**Send** waits until you've accepted or rejected what you received. Otherwise Ben would get his own words back as if you
were proposing them. Your own tracked changes can go at any time: that's how you suggest something to him.

## What happens to the files beside the text

Entries and notations you add on both sides are all there after **Receive changes**. Here is how each kind of file is
brought together:

| What | How your copies are combined |
|---|---|
| Bibliography (`.bib`) | entry by entry, and field by field: you add the DOI, Ben corrects the year, you get both |
| Notations and acronyms | one by one, by name. If one of you renames a notation, the formulas the other wrote follow |
| Title, authors, keywords and other fields at the top | field by field |
| Layout | option by option. The panel tells you that the layout has changed. When you both set the same option, Ben's waits as a [proposal](review.md) |
| Captions and credits kept with a picture | picture by picture |
| Chapters in files of their own | with the text, as tracked changes |
| Python macros, data (`.csv`), text and LaTeX files, `definitions.typ` | line by line |
| Pictures, drawings, PDFs and anything else | the whole file |

When you both changed the same entry, notation, field, line or picture, decker doesn't pick a winner. It keeps yours for
now and shows a card with both under **Review, Changes and comments**:

- **Keep mine** drops Ben's.
- **Take theirs** replaces yours.
- **Keep both** adds Ben's beside yours under another name. You'll find it for entries, notations and files.

The card shows a reference as it prints, a symbol as it looks, and the fields that differ. Click **Source** to see what your
files contain instead.

![Choosing between two versions of an entry](../images/write-choices.png)

Suppose you both replaced `tank.png`. Until you choose, Ben's picture sits next to yours as `tank-ben.png`, so you can
open both and compare. Undo takes back a choice, and it takes back everything you received, files included.

## If your folder is already a git repository

You can save versions in a folder you manage with git yourself. A version is then an ordinary commit, with only the
document's own files in it: the text, chapters, bibliography, notations, figures and macros. Your other files stay out, and so
do the ones git ignores.

If you've already cloned the repository from somewhere, sharing the document somewhere else doesn't touch your `origin`. decker
adds a second remote called `decker`.

You can also merge with git. When it can't decide, it writes both versions in the file, between lines that start with
`<<<<<<<` and `>>>>>>>`. Open the document in decker: it reads the two versions, shows the other person's as tracked
changes, and removes those lines the next time you save. Until then, `decker check` reports them as an error, so they never
end up in a PDF unnoticed. In `references.bib`, `notations.toml` or `definitions.typ`, correct them by hand; **Problems** gives you
the line.

## Signing in, and addresses

If the repository asks you to sign in, enter your user name and an access token in the panel, then
click **Try again**.

Sometimes a document you receive already has a sharing address in it. decker shows you the address and
won't use it until you click **Use address**. Do that only if you know whose it is. decker remembers your answer for this
document.

Ask everyone to fill in their name first, on the start screen or under **File, Settings…**. That's
how you'll know who changed what.

If you're writing a thesis together, you can keep [one file per chapter](chapters.md), so that each of
you works in your own.
