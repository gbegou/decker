"""The scripts of ``examples/``, run as a person would run them, in a folder of their own."""

from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

import pytest

import decker_kit as decker

PYTHON = Path(__file__).resolve().parents[1]
EXAMPLES = PYTHON / "examples"


def run(script: str, where: Path, *arguments: str) -> str:
    """Runs an example with this interpreter, in a folder; gives what it printed."""
    environment = {**os.environ, "PYTHONPATH": str(PYTHON)}
    done = subprocess.run(
        [sys.executable, str(EXAMPLES / script), *arguments],
        cwd=where, env=environment, capture_output=True, text=True, timeout=120,
    )
    assert done.returncode == 0, done.stdout + done.stderr
    return done.stdout


def test_a_report_is_made_from_a_table_of_data(tmp_path: Path, program: str):
    out = run("tank_report.py", tmp_path)
    assert "page(s) written" in out
    assert (tmp_path / "tank-report.pdf").read_bytes().startswith(b"%PDF")
    source = (tmp_path / "tank-report" / "document.md").read_text(encoding="utf-8")
    assert "We ran the tank 3 times. @tbl:runs lists the runs." in source and "0.75" in source


def test_figures_are_added_and_then_replaced(tmp_path: Path, program: str):
    pytest.importorskip("matplotlib", reason="matplotlib is not installed")
    run("tank_report.py", tmp_path)
    assert "2 figure(s)" in run("update_figures.py", tmp_path, "tank-report")
    pictures = sorted(path.name for path in (tmp_path / "tank-report" / "figures").iterdir())
    assert pictures == ["fig-decay.svg", "fig-growth.svg"]
    first = (tmp_path / "tank-report" / "figures" / "fig-decay.svg").read_bytes()
    # A second run replaces the figures in place: the same two files, the same bytes.
    assert "2 figure(s)" in run("update_figures.py", tmp_path, "tank-report")
    assert sorted(path.name for path in (tmp_path / "tank-report" / "figures").iterdir()) == pictures
    assert (tmp_path / "tank-report" / "figures" / "fig-decay.svg").read_bytes() == first


def test_the_lint_comments_on_the_figures_nobody_refers_to(tmp_path: Path, program: str):
    pytest.importorskip("matplotlib", reason="matplotlib is not installed")
    run("tank_report.py", tmp_path)
    run("update_figures.py", tmp_path, "tank-report")
    with decker.open(tmp_path / "tank-report") as doc:
        doc.append_markdown("The decay is in @fig:decay.\n")
        doc.save()
    out = run("lint_figures.py", tmp_path, "tank-report")
    assert out.strip() == "fig:growth: never referred to"
    assert "This figure is never referred to." in (tmp_path / "tank-report" / "document.md").read_text(encoding="utf-8")


def test_a_presentation_is_exported(tmp_path: Path, program: str):
    with decker.create_presentation(tmp_path / "talk", title="Tides", theme="Ocean") as talk:
        talk.save()
    assert "1 slide(s)" in run("export_talk.py", tmp_path, "talk")
    assert (tmp_path / "talk-handout.pdf").read_bytes().startswith(b"%PDF")
    assert (tmp_path / "slide-1.png").read_bytes()[:4] == b"\x89PNG"
    assert (tmp_path / "talk.pptx").exists()
