# Comments and tracked changes

![Tracked changes and a comment](../images/write-review.png)

## Comments

Select some text and press **Ctrl+Alt+M**. Type your comment and click **Add**. decker marks the text and shows the
comment in the **Changes and comments** panel, which you can open from the View menu.

A PDF highlights the passages with open comments, but doesn't show the comments themselves. For a clean PDF, resolve or
delete them first.

Your co-authors can **Reply** there. When you've dealt with a comment, **Resolve** puts it aside, and **Delete**
removes it for good. To find the comment on a marked passage, put the cursor in the passage: the panel goes to
it.

## Tracked changes

Turn on **Review, Track changes** (Ctrl+Shift+T), and decker keeps a record of what everyone changes. New text is
underlined and deleted text struck through, each with a name and a date. When you change a formula, a code listing or a
picture, the old one stays above the new one, struck through.

Formatting, options such as a figure's width, and table rows and columns aren't tracked: they change right away.

**Accept** or **Reject** changes one by one in the panel, or all at once from the Review menu. In the same menu, **Next
change** and **Previous change** take you through them in the text.

While tracking is on, the status bar says so and shows how many changes are waiting. Click there to open the panel.

decker signs your changes with the name you gave on the start screen or under **File, Settings…**. If you haven't
given one, it asks when you start tracking.

If an [assistant](../assistant.md) proposes a change to the layout, that waits in the panel too, with the options it
would change and a preview page. Layout changes you make yourself aren't tracked: they apply right away.

The same goes for the title, the authors and the other fields at the top. If an assistant or a script changes one while tracking is
on, the panel shows what you have now and what it would become.

If you delete a figure or a section while tracking, references to it are struck through too. They keep the number they had.

A PDF shows the tracked changes as you see them on the page, and decker warns you before it exports one. Accept or
reject them all before you make the final PDF.

## With someone who uses Word

1. Choose **File, Export as Word…** and send them the file. They see your tracked changes and comments as
   Word's own, and can work as they always do.
2. When it comes back, open your document and choose **File, Merge Word file…**.

Their edits show up in your document as tracked changes, signed with their name. If several people used Word's Track
Changes, each change keeps its author. Your formulas, citations, notations and figures stay as they were.

It works with LibreOffice too. LibreOffice writes a width for every picture and table column, even if nobody touched them. So decker ignores
the widths you hadn't set yourself, and you won't see it if your co-author resized one of those.
