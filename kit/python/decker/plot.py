"""Figures from matplotlib that fit the document.

A picture drawn at some size and then shrunk to fit a page prints its labels smaller than
the text around it. :func:`figure` makes a matplotlib figure that is as wide as the
document's text (or a share of it) and draws in the document's font at the document's size,
so that nothing is scaled when printed and the labels match the words.

matplotlib is needed only here, and is imported only when a function of this module is
called: ``pip install decker-kit[plot]``.

>>> fig, ax = plot.figure(doc, width=0.8, aspect=0.6)       # doctest: +SKIP
>>> ax.plot(t, y)                                          # doctest: +SKIP
>>> doc.figure("fig:decay").set_picture(fig)               # doctest: +SKIP
"""

from __future__ import annotations

import io
from typing import TYPE_CHECKING, Any

if TYPE_CHECKING:
    from .document import Document

#: Points to the inch.
_POINTS = 72.0


def figure(document: Document, width: float = 1.0, aspect: float = 0.62, column: bool = False) -> tuple[Any, Any]:
    """A matplotlib figure and its axes, sized for a document.

    ``width`` is the share of the text width the figure will print at (``0.8`` is 80 %);
    ``aspect`` is height over width; ``column=True`` takes the width of one column of a
    document in columns instead of the whole text. The figure draws in the document's font
    (when matplotlib has it) at the document's text size, and keeps text as text in the SVG.

    Give the figure to :meth:`decker.blocks.Figure.set_picture` or
    :meth:`decker.Document.append_figure`: they set the figure's width to the same share.
    """
    try:
        from matplotlib.figure import Figure
    except ImportError as error:
        raise ImportError("decker.plot needs matplotlib. Install it: pip install matplotlib") from error

    measures = document.measures()
    wide = measures.column_width if column else measures.text_width
    inches = width * wide / _POINTS
    fig = Figure(figsize=(inches, inches * aspect), layout="constrained")
    ax = fig.subplots()
    fig._decker_rc = _rc(measures.fonts, measures.size)  # type: ignore[attr-defined]
    fig._decker_width = width * (measures.column_width / measures.text_width if column else 1.0)  # type: ignore[attr-defined]
    return fig, ax


def _rc(fonts: list[str], size: float) -> dict[str, Any]:
    """The matplotlib settings that make a figure match the document."""
    rc: dict[str, Any] = {
        "font.size": size,
        "axes.labelsize": size,
        "axes.titlesize": size,
        "xtick.labelsize": size * 0.9,
        "ytick.labelsize": size * 0.9,
        "legend.fontsize": size * 0.9,
        # Text stays text: Typst draws it with the document's fonts.
        "svg.fonttype": "none",
        # The same figure gives the same file, so that a rerun changes nothing.
        "svg.hashsalt": "decker",
    }
    known = _installed(fonts)
    if known:
        rc["font.family"] = known
    return rc


def _installed(fonts: list[str]) -> list[str]:
    """The fonts of the document that matplotlib can find (it warns for those it cannot)."""
    from matplotlib import font_manager

    names = {font.name for font in font_manager.fontManager.ttflist}
    return [name for name in fonts if name in names]


def svg_of(fig: Any) -> bytes:
    """A matplotlib figure as SVG bytes, with the settings :func:`figure` kept for it."""
    import matplotlib

    buffer = io.BytesIO()
    with matplotlib.rc_context(getattr(fig, "_decker_rc", {"svg.fonttype": "none", "svg.hashsalt": "decker"})):
        fig.savefig(buffer, format="svg", metadata={"Date": None})
    return buffer.getvalue()
