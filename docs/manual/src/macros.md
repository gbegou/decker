# Macros

A macro is a small Python program that works on the open document. You could use one to number figures your own way, to
check that the values in your text match your results, or to make a slide for every picture in a folder. You'll find
the **Macros** menu in decker Write and decker Stage.

Macros run on Python 3.10 or newer, with no extra packages. You don't have to install it first. If your computer has none,
decker says so above the pages as soon as you have a macro or open the **Macros panel**. Click **Get decker's Python** in
that message, or in the panel, to download one (24 to 33 MB). The status bar shows how far it is. **Not now** hides the
message for good; click **No Python** in the status bar when you change your mind.

If you run a macro before that, decker asks [which Python](#which-python) to use.

## Your first macro

1. Choose **Macros, New macro…**. Give it a name, and start from the commented starter or from an example.
2. Choose **Macros, Open macros folder** and open the file in your editor. For example:

```python
"""List the headings

Prints the headings of the document.
"""
import decker_kit as decker

doc = decker.current()
for heading in doc.headings():
    print(heading.text)
```

   Every macro needs the `import decker_kit as decker` line. The [package](python.md) can't simply be called `decker`,
   because another project on PyPI already has that name.
3. Run it from the **Macros** menu, or click **Run** in the panel. Whatever it prints appears there.

The first line is the name you'll see in the menu, and the lines below it explain what the macro does.

![A macro that ran](images/write-macros.png)

If you don't like the result, one **Undo** reverses everything the macro did. If the macro fails, decker leaves the document as
it was and shows you which line caused the error. If it runs for too long, click **Stop macro**.

You can't edit the document while a macro runs. If you press **Ctrl+S** in the meantime, decker saves as soon as the macro ends.

[Python](python.md) shows what you can do in a macro. The only difference is that you start with `decker.current()` instead
of `decker.open()`.

## Ask for something

A macro can ask you things before it goes on: a number, a file, a few items from a list. The questions show at the top
of the **Macros panel**, and the macro waits until you click **Continue**. **Cancel** ends it, and reverses what it had changed.

```python
"""Add numbered sections

Asks how many, then adds them at the end.
"""
import decker_kit as decker
from decker_kit import fields

doc = decker.current()
asked = decker.ask(
    "Add sections",
    title=fields.Text("Title", "Run"),
    count=fields.Number("How many", 3, least=1, most=20, whole=True),
)
for number in range(1, asked.count + 1):
    doc.append_heading(f"{asked.title} {number}")
```

`fields` also has `Check`, `Choice`, `Choices` (several from a list), `Document` and `Folder`. If you only need one answer, leave out
its name: `decker.ask("Add sections", fields.Number("How many", 3))` gives you the number itself. This works in decker Stage too.

From a terminal, `python -m decker_kit run macro.py report.dkw` asks the same questions there. To run a macro without anybody at
the keyboard, give the answers with it: `--answer count=5`.

## Extensions

An extension adds macros and templates to decker for one kind of work. decker comes with two, both for decker Write:

- **Everyday documents** has the [templates](#start-from-a-template) for reports and letters, and no macros.
- **Exams** has two templates and the macros below. You'll find them under **Exams** at the end of the **Macros** menu, or with
  **Ctrl+Shift+P**. Like your own macros, they need Python, and **Undo** reverses them.

| Macro | What it does |
|---|---|
| Pick questions from a bank | Copies the questions you check from another document |
| Draw questions from a bank | Draws questions at random, up to the points you ask for |
| Add a first page | Adds a page with lines for the student's name and number |
| New variant | Makes a variant and asks for its numbers |
| Draw variants | Makes several variants, with numbers drawn within your limits |
| Points totals | Adds up the points in each copy and each exercise |
| Marking grid | Adds a table with the points and room for the marks |
| Check the answer key | Compares your copies, and finds questions without a solution |
| Export every copy | Writes a PDF of each edition, for each variant, in one folder |

### Start from a template

Choose **File, New from template**, or **New from template…** on the start screen. You get a copy to fill in, and the
template itself doesn't change. You don't need Python for this. decker comes with these:

| Template | What you get |
|---|---|
| Report | A summary, a table of contents and numbered sections |
| Meeting report | Who was there, what was decided, and who does what by when |
| Letter | Your address, the reader's, and a subject |
| Exam | A first question, and [four copies to print](write/exams.md#start-an-exam) |
| First page of an exam | Lines for the student's name and number |

If all you want is a journal's look, you don't need a template: pick a [base layout](write/layout.md) in any document.

### Add an extension

An extension is a folder with a file named `extension.toml` in it. When somebody gives you one, put the folder in `extensions`,
next to your macros folder, and it shows in the panel. A document can also bring its own, in its `extensions` folder.

The first time you run a macro from an extension, decker shows you its code and asks. That's because a macro can do anything on
your computer that you can. Your answer covers the whole extension, so the message lists its other files too: click one to read
it. decker asks again when one of these files has changed.

### Make your own template

Write the document, and type `TITLE` as its title: each new document gets its own title there. Save it, then make an
extension for it:

1. In your [settings folder](files.md#your-settings), open the folder `extensions`, or make it. In there, make a folder such as
   `my-templates`.
2. Copy your document there, for example as `lab-report.dkw`.
3. Beside it, make a text file named `extension.toml`:

```toml
id = "my-templates"
name = "My templates"
version = "1.0.0"
works_on = "documents"

[[templates]]
path = "lab-report.dkw"
name = "Lab report"
description = "The sections we always have."
```

You'll now find **Lab report** in **File, New from template**. For a second template, add another `[[templates]]` with its
three lines. To share your templates with a colleague, send them the folder.

### Share your macros as an extension

To give your macros to colleagues, put them in an extension. Make a folder in `extensions`, as you would for a template: here,
it's `lab-marks`. Copy the macro files there, and name each one in `extension.toml`:

```toml
id = "lab-marks"
name = "Lab marks"
version = "1.0.0"
works_on = "documents"

[[macros]]
file = "mark.py"

[[macros]]
file = "total.py"
```

If you forget to name a macro here, it won't be in the menu. For macros that work on slides, write
`works_on = "presentations"`. An extension can have both macros and templates.

When an extension adds nothing, look for its name in the **Macros panel**: decker says why underneath.

### Turn an extension off

The **Macros panel** lists your extensions, each with an **On** check box. Uncheck one and its macros and templates leave the
menus, in decker Write and decker Stage alike.

### Change a macro from an extension

You can't edit a macro that comes with decker, but you can have a copy. Find it in the **Macros panel** and click **Make my own
copy**. The copy goes to your macros folder and shows in the menu as yours. Change whatever you like: decker never touches it.

Updating decker updates its extensions too, but your copies stay as they are. If the original has
changed since you copied it, the panel tells you. To get the new one, rename or delete your copy and make another.

Some macros come with a document of their own, in a folder with the macro's name. Your copy gets that too. Say you want your
school's first page on your exams:

1. Make a copy of **Add a first page**.
2. In your macros folder, open the folder `first_page`.
3. Save your page there as `first_page.dkw`. Put a page break at its end.

## Which Python

Choose **Macros, Python interpreter…** to see every Python that decker found on your computer.

![The list of Pythons](images/write-python.png)

The **Macros panel** shows the one in use. So does the status bar, once you have a macro of your own or have opened the panel:
click it there to get the same list.

- **decker's Python** is the simplest choice if you don't use Python for anything else. If you see
  **Get decker's Python**, click it: decker downloads it into your [settings folder](files.md#your-settings), so you don't
  need to be an administrator. **Cancel** stops the download. Later, you can update or remove it from this list.
- **conda environments** have their name in brackets, such as `Python 3.12.4 (thesis)`. Choose one if your macros need
  packages like numpy that you've installed there.
- **Virtual environments** are listed when they're in a `.venv` or `venv` folder next to your document.
- **pyenv** versions and your system's own Pythons come last.

Type a few letters to shorten the list, then press **Enter**. A Python that can't run macros is grey, and the line says why:
it may be too old, for instance.

If yours isn't there, choose **Enter path…** at the top of the list and type or browse to the Python program (`python.exe` on
Windows). An environment's folder works too.

Your choice applies to all your documents. To change it for the open document only, check **Document only** before you choose.
decker keeps this in your settings, so your co-authors can each use their own Python. **Detect automatically** forgets your
choice.

## Where macros are kept

- **For you**: in the `macros` folder inside your [settings folder](files.md#your-settings).
- **With this document**: in the document's own `macros` folder, so your co-authors get them too.

A macro can do anything you can do on your computer. If somebody else's document comes with macros, decker asks before it
runs one. Read it before you say yes.
