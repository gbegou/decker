# Macros

A macro is a small Python program that works on the open document. You could use one to number figures your own way, to
check that the values in your text match your results, or to make a slide for every picture in a folder. You'll find
the **Macros** menu in decker Write and decker Stage.

Macros run on Python 3.10 or newer, with no extra packages. You don't have to install it first: the first time you run a
macro, decker asks [which Python](#which-python) to use, and it may offer one of its own.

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

[Python](python.md) shows what you can do in a macro. The only difference is that you start with `decker.current()` instead
of `decker.open()`.

## Which Python

Choose **Macros, Python interpreter…** to see every Python that decker found on your computer. The status bar and the
**Macros panel** show the one in use, and a click on it in the status bar opens the same list.

- **decker's Python** is the simplest choice if you don't use Python for anything else. If you see
  **Get decker's Python**, click it: decker downloads it into your [settings folder](files.md#your-settings), so you don't
  need to be an administrator. Later, you can update or remove it from this list.
- **conda environments** have their name in brackets, such as `Python 3.12.4 (thesis)`. Choose one if your macros need
  packages like numpy that you've installed there.
- **Virtual environments** are listed when they're in a `.venv` or `venv` folder next to your document.
- **pyenv** versions and your system's own Pythons come last.

Type a few letters to shorten the list, then press **Enter**. A Python that can't run macros is grey, and the line says why:
it may be too old, for instance.

If yours isn't there, choose **Enter path…** and type or browse to the Python program (`python.exe` on Windows). An
environment's folder works too.

Your choice applies to all your documents. To change it for the open document only, tick **Document only** before you choose. decker
keeps this in your settings, so your co-authors can each use their own Python. **Detect automatically** forgets your choice.

## Where macros are kept

- **For you**: in the `macros` folder inside your [settings folder](files.md#your-settings).
- **With this document**: in the document's own `macros` folder, so your co-authors get them too.

A macro can do anything you can do on your computer. If somebody else's document comes with macros, decker asks before it
runs one. Read it before you say yes.
