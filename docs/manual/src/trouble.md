# When something goes wrong

## Common questions

**A red message is in my page.** A formula or a piece of Typst cannot be read. Click it and correct it: the message
says what is not understood. **View, Problems** lists all of them.

**A citation or a cross-reference shows no number.** Its key or its label does not exist: see **View, Problems**.

**"Click to add a title" is on my slide.** It marks an empty place for text, and shows only while you work: it is neither
in the talk nor in the PDF. Type there, or delete the box.

**The page has not the size written in the file.** A size no page can be made with (0, negative, larger than a PDF can
be) is not used when a file written by hand is read: **View, Problems** says which, and what is used instead. Saving
writes what is used.

**The macros do not find Python.** Open the **Macros panel**: it says which Python it uses and lets you choose another.

**I made a mistake.** **Ctrl+Z**, as many times as you need. For something older, go back to a
[version](write/versions.md).

**A double-click on a file opens nothing.** Run `decker doctor` in a terminal: it checks the installation, and says
what to do for each thing that is missing.

## Something went wrong: what to send us

1. **You can make it happen again.** Choose **Help, Record problem**. The status bar says that it records. Make the
   problem happen, then click **Stop and save** and send the file.

   ![Recording a problem](images/write-recording.png)

2. **You cannot, or once was enough.** Choose **Help, Save diagnostics…** and send that file. Or **Copy
   diagnostics**, and paste into your message.

   ![Diagnostics in the Help menu](images/write-diagnostics.png)

3. **The app does not start.** In a terminal, type `decker diagnose -o problem.zip` and send that file.

On the start screens, the same commands are under "Report problem". In decker Talk they are with the keys, under
**F1**.

Say also what you did, what you expected and what you saw.

**What is in the file?** Versions, your system, what decker did and when, and the names of your files. Not your
text, and not your name. A recording can also hold pictures of the window, which show your document: decker
puts them in only if you choose **Save with screenshots…**.

decker never sends anything by itself.

## Debug mode

If we ask for more, choose **Help, Debug mode**. decker then writes all it does in a log, whose place is shown in the
status bar, until you switch it off. **F8** shows a panel with the last keys and calls; it does nothing outside debug
mode.
