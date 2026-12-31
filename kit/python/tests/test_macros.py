"""Macros outside the app: ``python -m decker_kit run``, ``decker.current()`` and the example
macros of ``examples/macros`` run on copies of small documents.

What the app adds (the listener, the one undo step, the rollback) is tested where it lives, in
``crates/decker-host/tests/macros.rs``.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

import pytest

import decker_kit as decker

PYTHON = Path(__file__).resolve().parents[1]
MACROS = PYTHON / "examples" / "macros"


def run_macro(macro: Path, folder: Path, *arguments: str) -> subprocess.CompletedProcess[str]:
    """Runs ``python -m decker_kit run macro folder`` as a person would from a terminal."""
    environment = {**os.environ, "PYTHONPATH": str(PYTHON)}
    return subprocess.run(
        [sys.executable, "-m", "decker_kit", "run", str(macro), str(folder), *arguments],
        capture_output=True, text=True, timeout=120, env=environment,
    )


def test_current_outside_a_macro_says_how_to_run_one(monkeypatch: pytest.MonkeyPatch):
    for name in ("DECKER_ADDRESS", "DECKER_TOKEN", "DECKER_SESSION", "DECKER_KIND"):
        monkeypatch.delenv(name, raising=False)
    with pytest.raises(RuntimeError, match="python -m decker_kit run"):
        decker.current()


def test_a_macro_run_from_a_terminal_changes_and_saves_the_document(folder: Path, tmp_path: Path):
    macro = tmp_path / "add.py"
    macro.write_text("import decker_kit as decker\ndoc = decker.current()\ndoc.append_paragraph('Added by a macro.')\n")
    done = run_macro(macro, folder)
    assert done.returncode == 0, done.stderr
    assert "Added by a macro." in (folder / "document.md").read_text(encoding="utf-8")


def test_dry_run_saves_nothing_and_an_abort_is_quiet(folder: Path, tmp_path: Path):
    macro = tmp_path / "add.py"
    macro.write_text("import decker_kit as decker\ndoc = decker.current()\ndoc.append_paragraph('Not saved.')\n")
    assert run_macro(macro, folder, "--dry-run").returncode == 0
    assert "Not saved." not in (folder / "document.md").read_text(encoding="utf-8")

    stopping = tmp_path / "stop.py"
    stopping.write_text("import decker_kit as decker\ndecker.current()\nraise decker.Abort('Select a table first.')\n")
    done = run_macro(stopping, folder)
    assert done.returncode == 3 and done.stderr.strip() == "Select a table first."


def test_an_error_shows_the_macros_own_lines_only(folder: Path, tmp_path: Path):
    macro = tmp_path / "bad.py"
    macro.write_text("import decker_kit as decker\ndoc = decker.current()\n\ndef go():\n    return 1 / 0\n\ngo()\n")
    done = run_macro(macro, folder)
    assert done.returncode == 1
    assert "ZeroDivisionError" in done.stderr and f'File "{macro}", line 7' in done.stderr
    assert "runpy" not in done.stderr and "_macro.py" not in done.stderr


def test_a_macro_that_imports_decker_is_told_the_name(folder: Path, tmp_path: Path):
    macro = tmp_path / "old.py"
    macro.write_text("import decker\n")
    done = run_macro(macro, folder)
    assert done.returncode == 1
    assert done.stderr.strip().endswith("Write: import decker_kit as decker")


def test_the_numbers_that_differ_from_results_are_flagged(tmp_path: Path, program: str):
    folder = tmp_path / "paper"
    folder.mkdir()
    (folder / "document.md").write_text(
        "# Results\n\nThe decay time is 3.2 s and the peak is 12.5 units, in 2 runs.\n\nThe flow was 700 ml.\n",
        encoding="utf-8",
    )
    (folder / "results.json").write_text(json.dumps({"decay time": 3.14, "peak": 12.5, "flow": {"total": 70}}))
    done = run_macro(MACROS / "check_numbers.py", folder)
    assert done.returncode == 0, done.stderr
    assert "text says 3.2" in done.stdout and "1 number(s) to check" in done.stdout
    with decker.open(folder) as doc:
        assert "The text says 3.2; results.json has decay time = 3.14." in doc.source


def test_an_example_that_needs_a_file_aborts_with_a_sentence(folder: Path):
    done = run_macro(MACROS / "check_numbers.py", folder)
    assert done.returncode == 3 and "results.json" in done.stderr


def test_the_figures_are_redrawn_from_the_scripts_beside_them(tmp_path: Path, program: str):
    pytest.importorskip("matplotlib", reason="matplotlib is not installed")
    folder = tmp_path / "paper"
    (folder / "figures").mkdir(parents=True)
    (folder / "document.md").write_text("# Results\n\nSee @fig:decay.\n", encoding="utf-8")
    (folder / "figures" / "decay.svg").write_text("<svg xmlns='http://www.w3.org/2000/svg'/>")
    (folder / "figures" / "decay.py").write_text(
        "import numpy as np\ndef draw(ax):\n    t = np.linspace(0, 5, 50)\n    ax.plot(t, np.exp(-t))\n    ax.set_xlabel('time')\n"
    )
    with decker.open(folder) as doc:
        doc.append_figure(folder / "figures" / "decay.svg", caption="Decay.", label="fig:decay")
        doc.save()
    done = run_macro(MACROS / "regenerate_figures.py", folder)
    assert done.returncode == 0, done.stderr
    assert "1 figure(s) redrawn" in done.stdout
    assert b"time" in (folder / "figures" / "decay.svg").read_bytes()


def test_a_slide_is_made_for_every_picture(tmp_path: Path, program: str):
    talk = decker.create_presentation(tmp_path / "talk", title="Tank", theme="Ocean")
    talk.close()
    figures = tmp_path / "talk" / "figures"
    figures.mkdir()
    for name in ("flow_rate.svg", "decay-curve.svg"):
        (figures / name).write_text("<svg xmlns='http://www.w3.org/2000/svg' width='40' height='20'/>")
    done = run_macro(MACROS / "slide_per_picture.py", tmp_path / "talk")
    assert done.returncode == 0, done.stderr
    assert "2 slide(s) added" in done.stdout
    with decker.open(tmp_path / "talk") as again:
        assert isinstance(again, decker.Presentation)
        assert [slide.title for slide in again.slides] == ["Tank", "Decay curve", "Flow rate"]
    # Run again: the pictures are on slides already.
    assert "on a slide already" in run_macro(MACROS / "slide_per_picture.py", tmp_path / "talk").stdout
