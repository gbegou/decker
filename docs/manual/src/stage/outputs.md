# Handouts and other outputs

In the File menu:

| Export | What you get |
|---|---|
| **Export as PDF…** (Ctrl+Shift+E) | A PDF of the slides you choose, below. |
| **Export as PowerPoint…** | A `.pptx` you can edit, with builds and transitions. |
| **Export slides (PNG)…**, **Export slides (SVG)…** | A folder with one picture for each slide. |
| **Export as Typst project…** | A folder that Typst alone can typeset. |

The box of the PDF asks which slides:

| Slides | What you get |
|---|---|
| **Handout** | One page for each slide, all builds shown. Slides marked "talk only" and drafts are left out. |
| **Talk** | One page for each click. For a computer without decker. |
| **All slides** | To read through. |
| **Speaker notes** | Each slide of the talk with its notes under it, on A4. |

The presentation keeps your choice for the next time. The standard, the tags and the metadata are those of decker
Write: see
[PDF options](../write/export.md#pdf-options).

**Anonymous file** in the PDF box also holds for PowerPoint and for slides saved as pictures: no title, author or date, and
the pictures and videos without what the camera wrote.

A PDF carries its fonts and looks the same everywhere. A PowerPoint file only names them: on a computer without
Fira Sans, PowerPoint shows another font (usually Calibri or Arial), and lines may break elsewhere. Fira Sans is free, at
[fonts.google.com](https://fonts.google.com/specimen/Fira+Sans); install it there, or choose Arial as the font of the theme
before exporting.

In a PowerPoint file:

- citations and the list of references are written as text, by number or by author and year as in your style;
- MP4 videos are in the file and play. PowerPoint plays no WebM: when the same video is beside it as an MP4
  (`media/tide.mp4` for `media/tide.webm`), that one is in the file; if not, the poster frame takes its place and Problems
  says what to do;
- a footer that shows the section or the title of the slide is written on each slide, since PowerPoint cannot fill it in;
- a chart, made here or imported, is a chart of PowerPoint: **Edit Data** there opens its numbers. If you wrote in its Typst source
  more than its names, colors and numbers, or turned it, it is a picture;
- a plot or another Typst drawing is a picture, sharp at any size. Import the file in decker and you can edit it again.

Look at the file before you send it.

A PDF does not play videos: it shows the poster frame. To give a talk with videos,
use [decker Talk](../talk/presenting.md).
