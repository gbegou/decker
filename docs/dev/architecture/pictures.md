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
- Words written on the page stay: they are of this figure, and the caption of the picture does not change with them. One button
  replaces them, since it shows them beside what it would write: **Use library version** ([below](#the-library)). The window then
  sends the words printed under the picture (`PictureChange::printed`), and the figures that have these take the new ones.
- Without the check, no words are printed. If the picture had no caption, it takes the words, so that nothing
  is lost.

So what is printed is always what the figure holds: the numbers, the cross-references, the list of figures and the exports have
nothing new to know. The other way, a figure that prints words it does not hold, was left aside: a click on them would lead
nowhere, and each export would have to fill them in.

On a slide the rule is the same, but a picture is added without its caption: slides seldom print one. The words
under a picture that is turned turn with it, along its lower edge, on the pages, in the PDF and in PowerPoint.

## The credit: where it is printed

The credit is one line: the author and the license (`Ana Le Gall, CC BY 4.0`), which leads to the link. With a link alone, the
address is printed. Nothing is put before it: who wants "Photo:" writes it in **Credit**, in the language of the
document. **Show credit** is off for a new picture.

| Position | In Write | In Stage |
|---|---|---|
| **Under picture** | small, at the right, between the picture and its caption | the same, inside the box of the element, clear of its edge |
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
| the pages | `decker-typeset/src/write/credits.rs`, `slides/credits.rs`; `credited`, `captioned`, `foot-credits`, `picture-credits` in `template/` |
| the list | `decker-doc/src/credits.rs`, `decker-slides/src/credits.rs` |
| the other formats | `decker-convert/src/credits.rs`, `pptx/credits.rs` |
| what a file says of itself | `decker-session/src/folder/told.rs` |
| the panel, the same in both apps | `ui/src/parts/inspect/PictureCredit.svelte` |
| a field that loses nothing typed in it, as in all the panels (see [apps.md](apps.md)) | `ui/src/document/kept.svelte.ts` |

## The list of the credits

`::: {.credits}` in a document (**List of picture credits**), an element `type = "credits"` in a presentation (**Picture credits**, **New credits
slide**). It has one entry for each different credit, with all its places: *Figure 1, 3b. Ana Le Gall, CC BY 4.0, example.org/tank*, or
*Slide 3, 5. …*. The pictures of a layout come last, without a slide. Every picture *used* that has a credit is there, printed beside it
or not: this is what lets a talk keep its slides bare and still say whose the photographs are. The address is
printed, without its `https://`, since a printed page has no link to follow.

The pictures inside a drawing are not in the list of the document: what is known of them is in the drawing.

## What the file of a picture says

Cameras, photo agencies and drawing programs write an author, a copyright and a description in the file: XMP, IPTC and EXIF in JPEG, PNG and
WebP, the metadata of an SVG. The panel shows it, for the fields that are still empty, with a button, **Fill from file**
(`Call::PictureSays`, `decker-session/src/folder/told.rs`). It is not taken by itself: a file often says the name of the owner of the
camera or "OLYMPUS DIGITAL CAMERA", and a name put on a page unasked is worse than none. The files are read here;
nothing is sent.

## An anonymous document

With **Hide authors**, a credit that names one of the authors (their family name, as a word) is left out of the pages, the list and
every export. The credits of other people stay: leaving them out would break the license, and tells nothing.
**Anonymous file** alone changes no page, as for the title block. In other formats than PDF it also keeps the hidden credits of
PowerPoint pictures out of their descriptions. A presentation has no **Hide authors**: what is written on its slides stays.

## The library

A person can keep the pictures they use often in a library, with their captions and credits. It is optional: most pictures
are never in one, and nothing may depend on it. A document takes a **copy** of the file and of the words, and does not
know where they came from.

It is a folder: the pictures, and `pictures.toml`, which has the `[[pictures]]` of a document with two more fields, `alt` and
`keywords`. The name of the file never changes: it tells a library of pictures from a file of notations. The words are not in the picture
files, for the reasons above, and a folder can be synced and looked at without decker.

- **To the library** (`ManagerCall::SendPicture`): the host reads the file and what the title block says of it, and opens the library for
  that one change. The caption printed under the figure goes along when the picture has none of its own
  (`PictureInfo::captioned`): a reader sees one caption. A picture that is there already, byte for byte, is found whatever its name: empty fields
  are filled, and what differs is named in the answer for the person to decide (`OpenLibrary::keep_picture`).
- **From the library** (`ManagerCall::Use`, the call of the entries too): the errand carries the path of the library instead of a text, and
  the program that has the document reads the pictures. The copy, what is known of it and the figure are one step of
  undo (`insert_library_pictures`, in `open/` and `slides/`). What the document says already of the same picture stays. A credit is printed at once when its license asks for it
  (`Credit::must_be_shown`), and the answer says so.
- **What the library says since** (`ManagerCall::PictureThere`): the panel of a picture asks whether the library has the same file and
  what it says otherwise, and asks again when the library changes. The answer is a line with a button
  (`parts/inspect/PictureLibrary.svelte`), never a change: a caption often differs on purpose. The alt text is not compared, since a
  document has one for each figure.
- **In document** (`ManagerCall::PicturesIn`): the document lists the paths of its pictures, and the library compares the files, by length
  and then byte for byte. The names are of no use, since a copy may have another.
- **Removing** takes the entry out and leaves the file: Undo brings back the words, and a file it could not bring back would be lost.
- **Small pictures** are drawn by Typst, which reads every format a page can show and runs nothing an SVG holds. The host keeps them
  until the file changes. The window asks for one when it comes in sight.

What a library of pictures shares with the two others is told in [the managers](managers.md#one-base-for-three-libraries).

## In the other formats

| | Credit under the picture | Picture caption | List |
|---|---|---|---|
| Word | a paragraph in the style *Picture Credit*, read back | the title of the picture, read back | paragraphs in the style *Picture Credits*, read back |
| PowerPoint | a text box in a group with the picture and its caption; corner and footer as a text box over the slide. A credit not printed is at the end of the description | the title of the picture, read back | a text box |
| LaTeX | a small line under the picture | as the figure prints it | an unnumbered section |
| Typst | as on the pages, read back | the same | the same |
| Markdown for pandoc | in parentheses after the caption | as the figure prints it | paragraphs under a heading |

The lists and the texts of PowerPoint are plain texts: they no longer follow the pictures. HTML put on the clipboard has the
captions, not the credits.

Python: `doc.picture(file)`, `figure.picture()`, `element.picture`, with `caption`, `credit`, `license`, `link`. Assistants: `pictures` in
`set_head` and `change_presentation`.
