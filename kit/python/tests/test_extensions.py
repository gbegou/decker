"""The macros that come with decker, each run on invented material as ``python -m decker_kit run`` does, with the answers a
person would give in the window."""

from __future__ import annotations

import ast
import json
import os
import re
import subprocess
import sys
from pathlib import Path

import pytest

import decker_kit as decker
from decker_kit import _words

PYTHON = Path(__file__).resolve().parents[1]
EXAMS = Path(decker.__file__).parent / "extensions" / "exams"
MACROS = sorted(EXAMS.glob("*.py"))

BANK = """# Pipes

1.  Water flows at $val.U$ in a pipe of $val.D$. Find the flow rate.

    ::: {.answer lines="4" points="2"}
    :::

    ::: {.solution}
    $$ Q = val.Q $$
    :::

::: {.exercise only="easy"}
Name two kinds of pumps.

::: {.answer lines="2" points="1"}
:::

::: {.solution}
Centrifugal and piston.
:::
:::

::: {.exercise only="hard"}
What limits the suction height?

::: {.answer lines="6" points="3"}
:::
:::
"""


def run(macro: str, folder: Path, **answers: object) -> str:
    """Runs a macro of the extension and gives what it printed. It must end well."""
    done = attempt(macro, folder, **answers)
    assert done.returncode == 0, done.stderr
    return done.stdout


def attempt(macro: str, folder: Path, **answers: object) -> subprocess.CompletedProcess[str]:
    """Runs a macro of the extension."""
    given = [word for name, answer in answers.items() for word in ("--answer", f"{name}={answer}")]
    return subprocess.run(
        [sys.executable, "-m", "decker_kit", "run", str(EXAMS / f"{macro}.py"), str(folder), *given],
        capture_output=True, text=True, timeout=120, env={**os.environ, "PYTHONPATH": str(PYTHON)}, stdin=subprocess.DEVNULL,
    )


@pytest.fixture
def bank(tmp_path: Path, program: str) -> Path:
    """A bank of three questions: 2, 1 and 3 points, the last without a solution."""
    with decker.create(tmp_path / "bank") as made:
        made.append_markdown(BANK)
        made.set_value("U", 2, unit="m/s")
        made.set_value("D", 0.5, unit="m")
        made.set_value("Q", compute="pi * D^2 / 4 * U", unit="m^3/s", digits=2)
        made.save()
    return tmp_path / "bank"


@pytest.fixture
def exam(tmp_path: Path, bank: Path) -> Path:
    """An exam with the three questions."""
    with decker.create(tmp_path / "midterm", "Midterm", exam=True) as made:
        made.insert_questions(bank, [0, 1, 2])
        made.save()
    return tmp_path / "midterm"


def test_an_extension_names_its_macros_and_each_uses_only_the_public_package():
    listed = (EXAMS / "extension.toml").read_text(encoding="utf-8")
    for macro in MACROS:
        assert f'"{macro.name}"' in listed, f"{macro.name} is not in extension.toml"
        for node in ast.walk(ast.parse(macro.read_text(encoding="utf-8"))):
            if isinstance(node, ast.Attribute):
                assert not node.attr.startswith("_"), f"{macro.name}: {node.attr} is not public"
            if isinstance(node, ast.ImportFrom):
                assert node.module == "pathlib" or (node.module, node.names[0].name) == ("decker_kit", "fields"), macro.name


def said_by(macro: Path) -> set[str]:
    """Every text a macro asks, prints or stops with, in English."""
    texts: set[str] = set()
    for node in ast.walk(ast.parse(macro.read_text(encoding="utf-8"))):
        if not isinstance(node, ast.Call):
            continue
        name = node.func.attr if isinstance(node.func, ast.Attribute) else getattr(node.func, "id", "")
        owner = getattr(getattr(node.func, "value", None), "id", "")
        given = [word.value for word in node.keywords if word.arg == "help"]
        if name in ("say", "ask", "Abort") or owner == "fields":
            given += node.args[:1]
        elif name == "print":
            assert not any(isinstance(one, ast.Constant) for one in node.args), f"{macro.name}, line {node.lineno}: use decker.say"
        texts.update(one.value for one in given if isinstance(one, ast.Constant))
    return texts


def test_what_the_macros_say_is_in_french_too():
    words = pytest.importorskip("tomllib").loads((EXAMS / "extension.toml").read_text(encoding="utf-8"))["words"]["fr"]
    said = set().union(*(said_by(macro) for macro in MACROS))
    assert said - words.keys() == set(), "these have no French in extension.toml"
    assert words.keys() - said == set(), "no macro says these any more"
    for english, french in words.items():
        # A French word can agree where the English one does not: the names count, not how often.
        assert set(re.findall(r"{(\w+)", english)) == set(re.findall(r"{(\w+)", french)), english


def test_what_a_macro_says_agrees_with_its_numbers(monkeypatch: pytest.MonkeyPatch):
    english = "{count} {count|question|questions}"
    _words._words.cache_clear()
    assert [decker.say(english, count=count) for count in (0, 1, 3)] == ["0 questions", "1 question", "3 questions"]
    monkeypatch.setenv("DECKER_WORDS", json.dumps({english: "{count} {count|tirée|tirées}"}))
    monkeypatch.setenv("DECKER_LANGUAGE", "fr-CA")
    _words._words.cache_clear()
    assert [decker.say(english, count=count) for count in (0, 1, 3)] == ["0 tirée", "1 tirée", "3 tirées"]
    _words._words.cache_clear()


def test_a_macro_runs_in_french(tmp_path: Path, exam: Path, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setenv("DECKER_WORDS", '{"{low:g} to {high:g} by {step:g}": "{low:g} à {high:g} par pas de {step:g}", "Seed {seed}": "Graine {graine}"}')
    # The limits proposed are in French, and read back; a wrong hole gives the English.
    assert "Seed 5" in run("draw_variants", exam, names="D", seed=5)


def test_an_exam_starts_from_the_template(tmp_path: Path, program: str):
    with decker.create(tmp_path / "tides.dkw", 'Tides "2"', template="exams/exam", language="en-GB") as made:
        assert made.title.startswith('Tides "2", variant ') and made.values()["speed"]["compute"]
        assert [one["id"] for one in made.metadata["editions"]] == ["questions", "booklet", "spaces", "key"]
        assert made.metadata["language"] == "en-GB" and made.layout["page"]["width"] == "210mm"
    with decker.create(tmp_path / "partiel", "Partiel", template="exams/exam", language="fr-CA") as made:
        assert made.metadata["language"] == "fr-CA" and "Corrigé" in [one["name"] for one in made.editions()]
        assert made.layout["page"]["width"] != "210mm"
    with pytest.raises(decker.Refused, match="already"):
        decker.create(tmp_path / "partiel", template="exams/exam")
    with pytest.raises(decker.Refused, match="no template exams/none"):
        decker.create(tmp_path / "other", template="exams/none")


@pytest.mark.parametrize("name", ["report", "meeting", "letter"])
@pytest.mark.parametrize("language", ["en-GB", "fr-FR"])
def test_the_templates_for_everyday_documents_print(tmp_path: Path, program: str, name: str, language: str):
    with decker.create(tmp_path / "made", "Dam", template=f"general/{name}", language=language) as made:
        assert made.title == "Dam" and made.metadata["language"].startswith(language[:2])
        assert made.diagnostics() == []
        made.export_pdf(tmp_path / "made.pdf")
        assert (tmp_path / "made.pdf").stat().st_size > 1000


def test_pick_questions(folder: Path, bank: Path):
    # Two questions asked one after the other: `picked` would be the second.
    assert "2 questions inserted, 5 points" in run("pick_questions", folder, bank=bank, questions="1,3")
    with decker.open(folder) as made:
        assert [one["points"] for one in made.questions()] == [2, 3] and list(made.values()) == ["U", "D", "Q"]


def test_draw_questions(tmp_path: Path, bank: Path):
    with decker.create(tmp_path / "quiz", "Quiz", exam=True) as quiz:
        quiz.save()
    printed = run("draw_questions", tmp_path / "quiz", bank=bank, points=4, seed=7)
    assert "2 questions drawn with seed 7, 4 points" in printed
    with decker.open(tmp_path / "quiz") as quiz:
        assert sum(one["points"] for one in quiz.questions()) == 4
        assert quiz.blocks[-1].text == "Questions drawn from bank, seed 7." and quiz.blocks[-1].show_in == ["solution"]
        quiz.export(tmp_path / "paper", "typst", edition="spaces")
        assert not any("seed 7" in one.read_text() for one in (tmp_path / "paper").rglob("*.typ"))
    # What is there already is not drawn again.
    assert "closest below" in run("draw_questions", tmp_path / "quiz", bank=bank, points=9, seed=7)
    assert "No question of the bank fits" in attempt("draw_questions", tmp_path / "quiz", bank=bank, tag="none", points=4).stderr


def test_first_page(exam: Path, tmp_path: Path):
    for _ in range(2):  # the second page takes the place of the first
        run("first_page", exam)
        with decker.open(exam) as made:
            assert made.text.count("Student number") == 1 or len(made.tables()) == 1
            assert made.blocks[0].show_in == ["cover"]
            shows = {one["id"]: one["shows"] for one in made.metadata["editions"]}
            assert shows == {"questions": [], "booklet": ["cover"], "spaces": [], "key": ["solution"]}


def test_a_school_puts_its_own_first_page(exam: Path, tmp_path: Path):
    mine = tmp_path / "macros"
    (mine / "first_page").mkdir(parents=True)
    (mine / "first_page.py").write_text((EXAMS / "first_page.py").read_text(encoding="utf-8"), encoding="utf-8")
    with decker.create(mine / "first_page" / "first_page.dkw") as page:
        page.append_markdown("School of Tides\n\n\\newpage")
        page.save()
    environment = {**os.environ, "PYTHONPATH": str(PYTHON)}
    subprocess.run([sys.executable, "-m", "decker_kit", "run", str(mine / "first_page.py"), str(exam)], check=True, env=environment, stdin=subprocess.DEVNULL)
    with decker.open(exam) as made:
        assert made.blocks[0].text == "School of Tides"


def test_new_variant(exam: Path):
    assert "Made values-B.toml" in run("new_variant", exam, D=1)
    with decker.open(exam) as made:
        assert round(made.values("values-B.toml")["Q"]["value"], 3) == 1.571 and made.values()["D"]["value"] == 0.5


def test_draw_variants(exam: Path):
    printed = run("draw_variants", exam, count=3, seed=5, names="D", D="0.4 to 0.7 by 0.1")
    with decker.open(exam) as made:
        assert made.value_files() == ["values.toml", "values-B.toml", "values-C.toml", "values-D.toml"]
        drawn = [made.values(file)["D"]["value"] for file in made.value_files()]
        assert sorted(drawn) == [0.4, 0.5, 0.6, 0.7] and drawn[0] == 0.5, printed
        assert len(made.metadata["editions"]) == 16
    assert "Write the limits as" in attempt("draw_variants", exam, names="D", D="big").stderr


def test_points_totals(exam: Path):
    printed = run("points_totals", exam)
    assert "Answer key: 6" in printed and "Exercise 1: 1" in printed
    with decker.open(exam) as made:
        # It adds no value that nothing would use; one that is there, from an older decker, still follows.
        assert "total" not in made.values()
        made.set_value("total", 1)
        made.save()
    run("points_totals", exam)
    with decker.open(exam) as made:
        assert made.values()["total"]["value"] == 6


def test_marking_grid(exam: Path):
    for _ in range(2):  # the second grid takes the place of the first
        assert "No solution yet: Exercise 2" in run("marking_grid", exam)
        with decker.open(exam) as made:
            [grid] = made.tables()
            assert grid.rows == [["Question", "Points", "Mark"], ["1", "2", ""], ["Exercise 1", "1", ""], ["Exercise 2", "3", ""], ["Total", "6", ""]]
            assert [one["id"] for one in made.metadata["editions"] if "grid" in one["shows"]] == ["key"]


def test_check_answer_key(exam: Path):
    assert "Question Exercise 2 (What limits the suction height?): Answer key prints no solution" in run("check_answer_key", exam)
    with decker.open(exam) as made:
        made.questions()[1]["block"].show_in = ["solution"]
        made.save()
    assert "not in Questions, Answer booklet" in run("check_answer_key", exam)


def test_export_copies(exam: Path):
    run("new_variant", exam, D=1)
    assert "8 files" in run("export_copies", exam)
    files = sorted(one.name for one in (exam.parent / "midterm PDF").iterdir())
    assert "midterm - Answer key.pdf" in files and "midterm - Answer key B.pdf" in files


def test_french_has_its_own_signs():
    """Every text a person reads in French has curly apostrophes, and no colon that may start a line."""
    french = pytest.importorskip("tomllib").loads((EXAMS / "extension.toml").read_text(encoding="utf-8"))
    kept = [entry["translated"]["fr"] for part in ("macros", "templates") for entry in french[part]]
    texts = [text for entry in [french["translated"]["fr"], *kept] for text in entry.values()]
    texts += french["words"]["fr"].values()
    assert [text for text in texts if "'" in text or re.search(" [:;?!]", text)] == []


def test_a_field_reads_what_is_typed():
    from decker_kit import fields

    points = fields.Number("Points", 2, least=1, most=5, whole=True)
    assert points._value(points._read("3")) == 3
    for wrong in ("0", "6", "1.5", "many"):
        with pytest.raises(ValueError):
            points._read(wrong)
    colors = fields.Choices("Colors", ["red", "blue", "green"], chosen=["blue"])
    assert colors._start() == "2" and colors._value(colors._read("3, red")) == ["red", "green"]
    assert colors._value(colors._read("all")) == ["red", "blue", "green"]
    with pytest.raises(ValueError):
        colors._read("pink")
