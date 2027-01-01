# Handouts and other outputs

These are in the File menu:

| Export | What you get |
|---|---|
| **Export as PDF…** (Ctrl+Shift+E, or Ctrl+P) | A PDF, for printing, reading or presenting. |
| **Export as PowerPoint…** | A `.pptx` you can edit, with builds and transitions. |
| **Export slides (PNG)…**, **Export slides (SVG)…** | A folder with one picture per slide. |
| **Export as Typst project…** | A folder that Typst can typeset without decker. |

When the export is done, a line under the toolbar says where the file is. Click **Open** to see it, or **Show in folder**.

## PDF

![The PDF options for slides](../images/stage-pdf.png)

Under **Edition**, choose which slides you want. *Talk* and *Handout* are always there, *Every slide* has your drafts too, and
you can add [editions](../editions.md#slides) of your own. *All editions* writes [a PDF of each](../editions.md#export-an-edition), so you get the talk and the handout in one go. What an edition leaves out isn't in the file at all, speaker notes included. Once the
PDF is written, the line under the toolbar says how many slides were left out, and whether they were drafts. So it does for
PowerPoint, pictures and a Typst project.

Under **Pages**, choose what goes on each page:

| Pages | What you get |
|---|---|
| **One per slide** | The slides with all builds showing. |
| **One per click** | Slides that build as you go through the pages, for presenting on a computer without decker. |
| **Several slides per page** | 2, 4 or 6 slides on each A4 page. Check **Lines for notes** to leave your audience room to write. |
| **With speaker notes** | Each slide with its notes underneath, on A4. |

Until you choose an edition, decker picks the talk for **One per click** and **With speaker notes**, and the handout for the others.

decker remembers the pages for this presentation, but not the edition. The standard, the tags and the metadata work as in decker
Write: see [PDF options](../write/export.md#pdf-options).

If you check **Anonymous file**, that also applies to PowerPoint and to slides you save as pictures. The files then have no
title, author or date, and decker removes the camera data from pictures and videos.

A PDF can't play videos, so it shows the poster frame instead. To give a talk with videos, use
[decker Talk](../talk/presenting.md).

## PowerPoint

decker asks which **Edition** you want, and proposes the talk. *Every slide* also writes the slides that aren't in the talk, as hidden slides:
PowerPoint skips them when you present, but anyone with the file can show them. For pictures and Typst projects, it proposes
the handout.

If you plan to import the file into decker again, choose *Every slide*, or you'd lose the slides that aren't in the talk. They all come
back in the handout only, drafts too.

Look through the file before you send it. In particular:

- **Fonts.** A PDF contains its fonts, but a PowerPoint file only names them. On a computer without Fira Sans, PowerPoint uses
  another font, usually Calibri or Arial, and lines may break in different places. You can install Fira Sans there for free
  from [fonts.google.com](https://fonts.google.com/specimen/Fira+Sans), or set your theme to Arial before you
  export. Arabic is in [Noto Naskh Arabic](https://fonts.google.com/noto/specimen/Noto+Naskh+Arabic).
- **Quotation marks** are the same as in your PDF, in the language of each passage: “tank”, „tank“ or « tank ». If you import
  the file into decker again, you get back the straight ones you typed.
- **Citations** and the bibliography become ordinary text, in your citation style.
- **Formulas** are real PowerPoint formulas that you can edit there. Programs that can't read them, such as LibreOffice, show
  a picture instead.
- **Lines and arrows** that touch a box are attached to it, so they follow when you move the box.
- **Videos** play if they're MP4. PowerPoint can't play WebM, so if there's an MP4 copy next to the WebM file
  (`media/tide.mp4` for `media/tide.webm`), decker uses that. Otherwise you get the poster frame, and **Problems** tells
  you what to do.
- **Footers** that show the section or the slide title become ordinary text on each slide, because PowerPoint can't
  fill them in.
- **Slide numbers** are the same as in the PDF. If the file has hidden slides, decker writes the numbers as ordinary
  text, because PowerPoint counts hidden slides too: its own slide panel may say 14 for your slide 12. The numbers then
  stay as they are if you move slides in PowerPoint.
- **Charts** are real PowerPoint charts: use **Edit Data** to change the numbers. If you've rotated a chart, or changed more
  in its Typst source than names, colors and numbers, it becomes a picture instead.
- **Plots** and other Typst drawings become pictures that stay sharp at any size. If you import the file into decker again, you
  can still edit them.
