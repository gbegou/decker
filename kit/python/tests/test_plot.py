"""The matplotlib helper: figures as wide as the text, in the document's size."""

from __future__ import annotations

from pathlib import Path

import pytest

import decker_kit as decker

pytest.importorskip("matplotlib", reason="matplotlib is not installed")

from decker_kit import plot  # noqa: E402


def test_the_figure_is_as_wide_as_the_text_share_asked_for(doc: decker.Document):
    measures = doc.measures()
    fig, ax = plot.figure(doc, width=0.8, aspect=0.5)
    width, height = fig.get_size_inches()
    assert width * 72 == pytest.approx(0.8 * measures.text_width)
    assert height / width == pytest.approx(0.5)
    assert fig._decker_rc["font.size"] == measures.size
    assert ax is fig.axes[0]


def test_the_picture_keeps_its_text_as_text_and_is_the_same_every_time(doc: decker.Document):
    def drawn() -> bytes:
        fig, ax = plot.figure(doc)
        ax.plot([0, 1], [0, 1])
        ax.set_xlabel("time (s)")
        return plot.svg_of(fig)

    first = drawn()
    assert b"<text" in first and b"time (s)" in first
    # Drawn again, the same bytes: running a script twice changes no file.
    assert drawn() == first


def test_the_width_of_the_figure_follows_the_picture(doc: decker.Document):
    fig, ax = plot.figure(doc, width=0.6)
    ax.plot([0, 1], [0, 1])
    figure = doc.append_figure(fig, caption="A line.", label="fig:line")
    assert figure.width == pytest.approx(0.6)
    # A second picture of the same name replaces the first, in the same file.
    fig2, ax2 = plot.figure(doc, width=0.4)
    ax2.plot([1, 0], [0, 1])
    figure.set_picture(fig2)
    assert figure.pictures == ["figures/fig-line.svg"] and figure.width == pytest.approx(0.4)


def test_a_picture_of_the_wrong_kind_is_refused(doc: decker.Document):
    with pytest.raises(TypeError):
        doc.append_figure(42, label="fig:x")
    with pytest.raises(ValueError):
        doc.append_figure(b"<svg/>", label="fig:x", name="noextension")
