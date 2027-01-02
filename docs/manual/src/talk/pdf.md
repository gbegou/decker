# Presenting a PDF

decker Talk can present any PDF, such as slides you've made with LaTeX.

![A PDF in decker Talk](../images/talk-pdf.png)

Click **Open…**, or drop the file on the window. Each page is a slide. The shortcuts, the pen, the covers and rehearsing
all work as usual.

## Notes

Click **Edit note** to write a note for the current page. Press **Escape** to close the box without changing the note. If you go to another page first, decker keeps what you wrote. It saves your notes in a text file next to the PDF: for
`talk.pdf`, that's `talk.notes.md`.

If you made the slides with LaTeX Beamer and put your notes on the right half of each page, decker recognizes that. If it
gets it wrong, click **Notes on right half**.

You can also make a PDF and its notes file from a decker presentation, with
`decker typeset talk.dks --per-click --notes`.
