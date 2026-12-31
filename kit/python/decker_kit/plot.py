"""matplotlib figures that fit your document.

If you draw a figure at one size and shrink it to fit the page, its labels end up smaller than the text
around it. :func:`figure` avoids that: it makes a matplotlib figure as wide as your text, or a fraction of it,
using the document's font at its real size.

You need matplotlib for this module only: ``pip install decker-kit[plot]``.

>>> fig, ax = plot.figure(doc, width=0.8, aspect=0.6)       # doctest: +SKIP
>>> ax.plot(t, y)                                          # doctest: +SKIP
>>> doc.figure("fig:decay").set_picture(fig)               # doctest: +SKIP
"""

from __future__ import annotations

import io
from typing import TYPE_CHECKING, Any

if TYPE_CHECKING:
    from .document import Document
    from .presentation import Presentation

#: Points to the inch.
_POINTS = 72.0


def figure(document: Document | Presentation, width: float = 1.0, aspect: float = 0.62, column: bool = False) -> tuple[Any, Any]:
    """Makes a matplotlib figure and its axes, sized for a document.

    ``width`` is how wide the figure prints, as a fraction of the text width (``0.8`` is 80 %). ``aspect`` is
    height divided by width. In a document with several columns, ``column=True`` measures against one column
    instead of the whole text. The figure uses the document's font, if matplotlib has it, at the document's text
    size, and its labels stay text in the SVG.

    Pass the figure to :meth:`decker_kit.blocks.Figure.set_picture` or :meth:`decker_kit.Document.append_figure`. They
    give it the same width in the document.

    In a presentation, the text width is that of the layouts' main text box. Pass the figure to
    :meth:`decker_kit.Slide.add_picture` or :meth:`decker_kit.Element.replace_picture`.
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
    """A matplotlib figure as SVG bytes, with the settings that :func:`figure` stored for it."""
    import matplotlib

    buffer = io.BytesIO()
    with matplotlib.rc_context(getattr(fig, "_decker_rc", {"svg.fonttype": "none", "svg.hashsalt": "decker"})):
        fig.savefig(buffer, format="svg", metadata={"Date": None})
    return buffer.getvalue()
