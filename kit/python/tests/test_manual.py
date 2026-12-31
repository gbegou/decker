"""The Python of the manual (``docs/manual/src``): every example is run, each on a fresh copy
of the sample paper and talk it speaks of, so that what a reader copies works."""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

from decker_kit import plot

KIT = Path(__file__).resolve().parents[2]
MANUAL = KIT.parent / "docs" / "manual" / "src"
SAMPLES = KIT / "apps" / "manual" / "samples"


def examples(page: str) -> list[str]:
    """The blocks of Python of a page of the manual, in order."""
    text = (MANUAL / page).read_text(encoding="utf-8")
    return re.findall(r"^```python\n(.*?)^```", text, flags=re.S | re.M)


def run(code: str, where: Path) -> str:
    """Runs a script in a folder that holds the samples; gives what it printed."""
    for sample in ("pendulum", "pendulum-talk"):
        shutil.copytree(SAMPLES / sample, where / sample)
    (where / "midterm").mkdir()
    (where / "midterm" / "document.md").write_text('Why?\n\n::: {.answer points="2"}\n:::\n', encoding="utf-8")
    done = subprocess.run(
        [sys.executable, "-c", code], cwd=where, capture_output=True, text=True, timeout=120,
        env={**os.environ, "PYTHONPATH": str(KIT / "python"), "PYTHONIOENCODING": "utf-8"}, encoding="utf-8",
    )
    assert done.returncode == 0, f"{code}\n{done.stdout}{done.stderr}"
    return done.stdout


@pytest.mark.parametrize("number", range(len(examples("python.md"))))
def test_an_example_of_the_python_page_runs(number: int, tmp_path: Path, program: str):
    code = examples("python.md")[number]
    if "plot" in code:
        pytest.importorskip("matplotlib", reason="matplotlib is not installed")
    run(code, tmp_path)


def test_without_matplotlib_a_figure_says_what_to_install(monkeypatch: pytest.MonkeyPatch):
    # `None` in this table is how Python notes a module that cannot be imported.
    monkeypatch.setitem(sys.modules, "matplotlib", None)
    monkeypatch.setitem(sys.modules, "matplotlib.figure", None)
    with pytest.raises(ImportError, match="pip install matplotlib"):
        plot.figure(None)


def test_the_example_of_a_macro_lists_the_headings(tmp_path: Path, program: str):
    code = examples("macros.md")[0]
    # A macro is given the open document; here the script opens it itself.
    out = run(code.replace("decker.current()", 'decker.open("pendulum")'), tmp_path)
    assert out.split("\n")[:2] == ["Introduction", "The exact period"]


def test_the_example_of_a_macro_that_asks_adds_its_sections(tmp_path: Path, program: str):
    macro = tmp_path / "add.py"
    macro.write_text(examples("macros.md")[1], encoding="utf-8")
    shutil.copytree(SAMPLES / "pendulum", tmp_path / "pendulum")
    subprocess.run(
        [sys.executable, "-m", "decker_kit", "run", str(macro), str(tmp_path / "pendulum"), "--answer", "count=2"],
        env={**os.environ, "PYTHONPATH": str(KIT / "python")}, stdin=subprocess.DEVNULL, check=True, timeout=120,
    )
    assert "# Run 2" in (tmp_path / "pendulum" / "document.md").read_text(encoding="utf-8")
