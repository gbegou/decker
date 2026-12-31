"""Redraw the figures from the scripts beside them

For every figure of the document whose picture is figures/NAME.svg and that has a script
figures/NAME.py beside it, run the script's draw(ax) on an axes sized for this document
(as wide as the figure is set to, in the document's font at its size) and put the result
in the figure. A script may also set ASPECT (height over width, default 0.6).

A script figures/decay.py looks like this:

    import numpy as np
    def draw(ax):
        t = np.linspace(0, 10, 200)
        ax.plot(t, np.exp(-t / 3))
        ax.set_xlabel("$t$ (s)")

Needs matplotlib. Run it in Write: the pictures are replaced in one step of Undo.
"""

import runpy
from pathlib import Path

import decker_kit as decker
from decker_kit import plot

doc = decker.current()
if not isinstance(doc, decker.Document):
    raise decker.Abort("This macro redraws the figures of a document: open one in decker Write.")

redrawn = 0
for figure in doc.figures():
    if not figure.pictures:
        continue
    picture = Path(figure.pictures[0])
    script = doc.path / picture.with_suffix(".py")
    if picture.suffix != ".svg" or not script.is_file():
        continue
    drawn = runpy.run_path(str(script))
    if "draw" not in drawn:
        raise decker.Abort(f"{script.name} has no function draw(ax).")
    fig, ax = plot.figure(doc, width=figure.width or 0.8, aspect=drawn.get("ASPECT", 0.6))
    drawn["draw"](ax)
    figure.set_picture(fig, name=picture.name)
    print(f"{script.name}: redrawn as {picture}")
    redrawn += 1

print(f"{redrawn} figure(s) redrawn.")
if redrawn == 0:
    print("Nothing to do: a figure needs a script beside its picture, figures/NAME.py for figures/NAME.svg.")
