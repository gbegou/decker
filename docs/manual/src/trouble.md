# When something goes wrong

Look here first if decker does something you don't expect. Further down, you'll see how to [send us a
problem](#reporting-a-problem).

## Common questions

**There's a red message on my page.** decker can't read a formula or a piece of Typst. Click the message to
fix it: it tells you what decker didn't understand. **View, Problems** lists them all.
The list opens by itself the first time there's an error. Once you close it, it stays closed: click **3 problems** in the
status bar to see it again.

**There's a name in red, like `val.P`.** Your formula uses a [named value](write/values.md) that doesn't exist. Correct the
name in the formula, or open **View, Notations** and add the value.

**There's a name in red brackets, like `[fig:tank?]`.** Nothing has that label yet, or the entry isn't in your bibliography. Add
it, and the number appears. **View, Problems** lists them all.

**My slide says "Click to add a title".** That's an empty placeholder. You only see it while you edit, not in the talk or the PDF.
Type something in it, or delete it.

**I can't find an element in my talk.** It may be outside the slide, which happens in imported talks. **View, Problems**
tells you how many are, and **Show** selects them, slide by slide.

**decker doesn't save while a macro runs.** It waits for the macro to end, and then saves. If the macro has asked you something,
answer it in the **Macros panel**, or click **Cancel** there.

**My page isn't the size I wrote in the file.** decker can't make a page with a size that's zero, negative or too large for a
PDF, so it uses another one. **View, Problems** tells you which value it couldn't use and what it used instead. When you
save, that replaces your value in the file.

**Macros can't find Python.** Open the **Macros panel**. It shows which Python decker uses, and you can choose another one
there.

**I made a mistake.** Press **Ctrl+Z** as often as you need. To go back further, restore a
[version](write/versions.md).

**decker says "This window is not responding".** You tried to close a window that had stopped working. Click **Wait** if it may just
be busy, or **Close window** if it's stuck. You won't lose your unsaved changes: decker offers to recover them the next time you
open the file.

**Nothing happens when I double-click a file.** Run `decker doctor` in a terminal. It checks the installation and tells you how to
fix whatever is missing.

## Reporting a problem

Tell us what you did, what you expected and what happened instead, and send one of these files:

1. **If you can make it happen again**, choose **Help, Record problem**. The status bar shows that decker is recording. Make the
   problem happen, click **Stop and save**, and send us the file.

   ![Recording a problem](images/write-recording.png)

2. **If you can't**, choose **Help, Save diagnostics…** and send us that file. Or choose **Copy diagnostics** and
   paste the result into your message.

   ![Diagnostics in the Help menu](images/write-diagnostics.png)

3. **If the app doesn't start**, run `decker diagnose -o problem.zip` in a terminal and send us `problem.zip`.

You'll also find these commands on the start screens, under "Report problem". In decker Talk, press **F1**: they're with the
keyboard shortcuts.

**What's in the file?** Version numbers, details about your system, what decker did and when, and your files' names. Your text and
your name aren't in it. A recording can also contain pictures of the window, which do show your document, but only if you choose
**Save with screenshots…**.

decker never sends anything by itself.

## Debug mode

If we ask you for more details, choose **Help, Debug mode**. Until you turn it off, decker writes everything it does to a log file,
and the status bar shows where that file is. In debug mode, **F8** opens a panel with the latest keys and calls.
