# Pictures: their caption and their credit

A picture has a caption and a credit of its own, whether or not a page prints them. This page says where they are
kept, what a figure or a slide prints, and what was chosen among other ways.

The aim: say once whose a photograph is, and find it wherever the photograph goes, and in one list at the end of a
talk or of a thesis.

## What belongs to what

| | Belongs to | Kept in |
|---|---|---|
| **Picture caption**, **Credit**, **License**, **Link** | the file of the picture, wherever it is used | `[[pictures]]`, once |
| The words printed under it | the figure, or the place on the slide | the figure, the element |
| Whether the credit is printed, and where | the figure, or the place on the slide | `credit="under"`, `credit = "corner"` |
| **Alt text** | the figure, or the place on the slide: it says what the picture shows *here*, to those who cannot see it | `alt` |

Alt text and caption stay apart: a caption tells a reader who sees the picture what to think of it, and is
no use to one who does not.

## In the file

In the header of `document.md`, and in `presentation.toml`:

```toml
[[pictures]]
file = "figures/tank.jpg"
caption = "The wave tank of *Brest*, in 1998."
credit = "Ana Le Gall, Ifremer"
license = "CC BY 4.0"
link = "https://example.org/tank"
```

What is empty is not written, and a picture nothing is said of has no table. The file is named as figures and
slides name it. In the model, this is `PictureInfo` in `Metadata::pictures` (`decker-doc/src/picture_info.rs`), the
same for a document and a presentation.

Being in the file of the document, they are in what already works: one step of undo, the versions, the copy kept
after a crash, **Save as**, a packed file, a chapter kept in a file of its own (the text of the document keeps
them for all the chapters). Two other ways were left aside:

- **a small file beside each picture** (`tank.jpg.toml`): it would not be undone with the rest, a co-author who
  sends back `document.md` alone would lose it, and a picture is often in a folder another program writes;
- **in the picture itself** (EXIF, XMP): decker does not write in the pictures of a person, and half the formats have
  no place for it. It is read as a start instead.

A drawing made on the canvas has pictures of its own, and what is known of those is in the drawing.

## The caption: one rule

**The words under a figure are the figure's. They start as the caption of the picture, and follow it until somebody
writes others there.**

- **Show caption** puts the caption of the picture under the figure. A figure added of a picture that has a
  caption already has it from the start.
- While the words are the same, a change of **Picture caption** changes them everywhere, in one step of undo.
- Words written on the page stay: they are of this figure, and the caption of the picture does not change with them.
- Without the check, no words are printed. If the picture had no caption, it takes the words, so that nothing
  is lost.

So what is printed is always what the figure holds: the numbers, the cross-references, the list of figures and the exports have
nothing new to know. The other way, a figure that prints words it does not hold, was left aside: a click on them would lead
nowhere, and each export would have to fill them in.

On a slide the rule is the same, but a picture is added without its caption: slides seldom print one.

## The credit: where it is printed

The credit is one line: the author and the license (`Ana Le Gall, CC BY 4.0`), which leads to the link. With a link alone, the
address is printed. Nothing is put before it: who wants "Photo:" writes it in **Credit**, in the language of the
document. **Show credit** is off for a new picture.

| Position | In Write | In Stage |
|---|---|---|
| **Under picture** | small, at the right, above the caption | the same |
| **Slide corner** | | very small, at the lower right corner of the slide |
| **Slide footer** | | the same, in the middle; or where the layout says `{{credits}}` |

The credits of a corner or of a foot are gathered: one line for the slide, each credit once. They stand on a veil of the
color of the slide, since what is behind may be the photograph itself. They are there from the first click, even when the picture
comes later.

## Where it goes

- **Reuse slides** and `decker copy` bring what is known of the pictures they bring, under the new name when a
  picture takes one. A picture known at both ends keeps what is said of it here.
- **Merging** the copy of a co-author takes what they changed, picture by picture.
- **Copy and paste** within a file keeps everything, since the picture is the same file. From one file to another, neither the picture
  nor what is known of it goes along, as before: **Reuse slides** does that.
- A **chapter opened alone** shows them; they are changed in the document, as the title is.

## In the code

| | |
|---|---|
| the data and its words in the files | `decker-doc/src/picture_info.rs` |
| the two commands, `SetPictureInfo` (a change of some fields) and `ShowPictureCaption` | `decker-doc/src/edit/pictures.rs`, `decker-slides/src/edit/pictures.rs` |
| the pages | `decker-typeset/src/write/credits.rs`, `slides/credits.rs`; `credited`, `captioned`, `foot-credits` in `template/` |
| the panel, the same in both apps | `ui/src/parts/inspect/PictureCredit.svelte` |
| a field that loses nothing typed in it: a late answer does not write over it, and saving sends it first | `ui/src/parts/inspect/KeptField.svelte` |

## To come

A **Credits** slide and a list of picture credits; the author, copyright and description a photograph has in its file, offered as
a start; the exports and imports other than the PDF; Python and the assistants.
