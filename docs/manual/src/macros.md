# Macros

A macro is a small Python program that works on the open document: number the figures in another way, check that
the values in the text are those of your results, make one slide for each picture of a folder. The **Macros**
menu is in decker Write and decker Stage.

You need Python 3.10 or newer. decker finds it by itself and says in the **Macros panel** which one it uses; you
can choose another there (for conda: its `python.exe`). Nothing has to be installed in it.

## The first one

**Macros, New macro…** asks for a name and a starting point: a commented starter, or an example. Then open the file
in your editor: **Macros, Open macros folder**.

```python
"""List the headings

Prints the headings of the document.
"""
import decker

doc = decker.current()
for heading in doc.headings():
    print(heading.text)
```

The first line is its name in the menu, the lines after it explain it. Choose it in the **Macros** menu, or click **Run**.
What it prints shows in the panel.

![A macro that ran](images/write-macros.png)

One **Undo** takes back everything a macro did. If it fails, the document is as it was before, and the panel shows the
line of the error. **Stop macro** stops one that takes too long.

What a macro can do is in [Python](python.md): `decker.current()` gives the same object as `decker.open()`.

## Where they are kept

- **For you**: in the macros folder of your settings.
- **With this document**: in its folder `macros`, so your co-authors have it too.

A macro can do anything you can do on your computer. When a document that is not yours comes with macros, decker
asks before it runs one. Read it first.
