"""Draw figures with matplotlib and put them in a document: each figure that is there is
replaced, each that is not is added. The pictures are as wide as the text (or a share of it)
and draw in the document's font at its size, so the labels print as big as the words.

    python update_figures.py tank-report      # needs matplotlib: pip install decker-kit[plot]
"""

import sys

import numpy as np

import decker_kit as decker
from decker_kit import plot

folder = sys.argv[1] if len(sys.argv) > 1 else "tank-report"
t = np.linspace(0, 10, 200)
curves = {
    "fig:decay": ("The signal decays.", np.exp(-t / 3)),
    "fig:growth": ("The tank fills.", 1 - np.exp(-t / 3)),
}

with decker.open(folder) as doc, doc.step("Update figures"):
    for label, (caption, y) in curves.items():
        fig, ax = plot.figure(doc, width=0.8, aspect=0.6)  # 80 % of the text width
        ax.plot(t, y)
        ax.set_xlabel("$t$ (s)")
        try:
            doc.figure(label).set_picture(fig)
        except KeyError:
            doc.append_figure(fig, caption=caption, label=label)
    doc.save()
    print(f"{len(doc.figures())} figure(s) in {folder}")
