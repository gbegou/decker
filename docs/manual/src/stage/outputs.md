# Handouts and other outputs

These are in the File menu:

| Export | What you get |
|---|---|
| **Export as PDF…** (Ctrl+Shift+E) | A PDF, for printing, reading or presenting. |
| **Export as PowerPoint…** | A `.pptx` you can edit, with builds and transitions. |
| **Export slides (PNG)…**, **Export slides (SVG)…** | A folder with one picture per slide. |
| **Export as Typst project…** | A folder that Typst can typeset without decker. |

When the export is done, a line under the toolbar says where the file is. Click **Open** to see it, or **Show in folder**.

## PDF

First, choose which slides you want:

| Slides | What you get |
|---|---|
| **Handout** | One page per slide, with all builds showing. Slides marked "Talk only" and drafts are left out. |
| **Talk** | One page per click, for presenting on a computer without decker. |
| **All slides** | Everything, to read through. |
| **Speaker notes** | Every slide with its notes underneath, on A4. Slides marked "Handout only" are there too, since you may have written notes for them; drafts are left out. |

To print a handout, choose 2, 4 or 6 under **Slides per page**: you get A4 pages with that many slides. Check **Lines for
notes** to leave your audience room to write next to each slide.

decker remembers your choice for this presentation. The standard, the tags and the metadata work as in decker
Write: see [PDF options](../write/export.md#pdf-options).

If you check **Anonymous file**, that also applies to PowerPoint and to slides you save as pictures. The files then have no
title, author or date, and decker removes the camera data from pictures and videos.

A PDF can't play videos, so it shows the poster frame instead. To give a talk with videos, use
[decker Talk](../talk/presenting.md).

### Export an edition

If you made [editions](slides.md#a-short-version-of-your-talk), the box also has an **Edition** list. *As chosen above* gives you the
usual slides. Choose an edition to get its slides instead, as a handout, one page per click or with your notes. PowerPoint files,
pictures and Typst projects ask you too.

What an edition leaves out isn't in the file at all, speaker notes included.

## PowerPoint

The file has your talk's slides. If some slides aren't in it (drafts, or slides for the handout only), decker asks which
**Edition** you want. *Every slide* writes those too, as hidden slides: PowerPoint skips them when you present, but anyone with the file
can show them.

If you plan to import the file into decker again, choose *Every slide*, or you'd lose the slides that aren't in the talk. They all come
back as handout only, drafts too.

Look through the file before you send it. In particular:

- **Fonts.** A PDF contains its fonts, but a PowerPoint file only names them. On a computer without Fira Sans, PowerPoint uses
  another font, usually Calibri or Arial, and lines may break in different places. You can install Fira Sans there for free
  from [fonts.google.com](https://fonts.google.com/specimen/Fira+Sans), or set your theme to Arial before you
  export.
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
