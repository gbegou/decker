# Macros

A macro is a small Python program that works on the open document. You could use one to number figures your own way, to
check that the values in your text match your results, or to make a slide for every picture in a folder. You'll find
the **Macros** menu in decker Write and decker Stage.

You need Python 3.10 or newer, but no extra packages. decker looks for Python itself and shows which one it uses in the
**Macros panel**. You can choose a different one there; for conda, pick its `python.exe`.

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

## Where macros are kept

- **For you**: in the `macros` folder inside your [settings folder](files.md#your-settings).
- **With this document**: in the document's own `macros` folder, so your co-authors get them too.

A macro can do anything you can do on your computer. If somebody else's document comes with macros, decker asks before it
runs one. Read it before you say yes.
