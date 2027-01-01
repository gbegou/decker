# Your picture library

If you use the same pictures again and again (your lab's logo, a photo of the setup, a sketch you're proud of), you can keep them in
a picture library. Each one stays there with its caption, its credit and its keywords, so you type them once.

You don't need one. A picture works the same in a document whether it's in your library or not.

![A picture library](../images/library-pictures.png)

## Creating it

Choose **Pictures** when decker Library starts, or run `decker library pictures` in a terminal. The first time, click
**New library…** and choose a name: decker makes a folder with that name. Your pictures go in it, beside a small file,
`pictures.toml`, that holds the captions and credits. It's an ordinary folder, so you can back it up or sync it.

If you have a picture library already, on another computer for example, click **Choose pictures.toml…** and pick that file in its folder.

## Adding pictures

- Drop picture files on the window, or click **Add pictures…**. decker copies them into the folder.
- In a document or a presentation, select a picture and click **Send to library** under its credit. Its caption, credit and
  alt text go along. The caption is the one in **Picture caption**. If that's empty, decker takes what you typed under the figure.

If you send a picture that's already there, decker doesn't copy it twice. It fills in what the library didn't know. If
the library has another caption or credit, decker asks before it replaces anything.

## Finding one

**Search** looks through file names, captions, credits, alt texts and keywords. Click a keyword to see only the pictures that have it.

If a document is chosen at the top of the window, **In document** marks the pictures it already has.

Click a picture to see what the library knows about it. You can change any field, and decker saves it when you leave the
field. **Undo** takes it back.

**Remove from library** takes the picture off the list. The file stays in the folder; delete it there if you want it gone.

## Using one

Open your document or presentation, place the cursor or go to the slide, and choose **Insert, Picture from library…**. In the
library, double-click the picture, or select it and click **Insert**.

The document gets its own copy, with the caption, the credit and the alt text. If its license asks you to name the
author, as CC BY does, decker also checks **Show credit** and the library window says so. Your co-authors don't need your library,
and nothing in the document changes if you edit the library later.

## When the library changes

Say you correct a credit in the library. The next time you select that picture in a document, the panel shows what your
library says. Click **Use library version** to take it, or just carry on: decker changes nothing until you click. If your
library has another caption, it also replaces the one you typed under the picture. **Undo** brings yours back.
