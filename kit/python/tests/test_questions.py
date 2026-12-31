"""Questions picked from a bank, and the variants of an exam."""

import random

import pytest

import decker_kit as decker

BANK = """# Pipes

::: {.exercise only="easy"}
Water flows at $val.U$ in a pipe of $val.D$. Find the flow rate.

::: {.answer lines="4" points="2"}
:::

::: {.solution}
$$ Q = val.Q $$
:::
:::

::: {.exercise only="hard"}
Why?
:::
"""


def test_an_exam_is_made_from_a_bank_and_has_variants(tmp_path):
    with decker.create(tmp_path / "bank") as bank:
        bank.append_markdown(BANK)
        bank.set_value("U", 2, unit="m/s")
        bank.set_value("D", 0.5, unit="m")
        bank.set_value("Q", compute="pi * D^2 / 4 * U", unit="m^3/s", digits=2)
        bank.save()
    found = decker.questions(tmp_path / "bank")
    assert [(one["tags"], one["points"], one["has_solution"]) for one in found] == [(["easy"], 2.0, True), (["hard"], None, False)]
    assert found[0]["values"] == ["D", "Q", "U"] and found[0]["section"] == "Pipes"

    with decker.create(tmp_path / "exam", "Midterm", exam=True) as exam:
        picked = random.Random(4).sample(found, 2)
        assert len(exam.insert_questions(tmp_path / "bank", picked)) == 2
        assert list(exam.values()) == ["variant", "U", "D", "Q"]
        assert exam.values()["Q"]["compute"] == "pi * D^2 / 4 * U"
        file = exam.add_variant()
        exam.set_value("D", 1, file=file)
        assert (file, round(exam.values(file)["Q"]["value"], 3)) == ("values-B.toml", 1.571)
        assert exam.values(file)["D"]["unit"] == "m" and exam.values()["D"]["value"] == 0.5
        assert [one["id"] for one in exam.metadata["editions"]][-1] == "key-b"
        with pytest.raises(ValueError, match="or compute"):
            exam.set_value("D")
        with pytest.raises(decker.Refused, match="no value is named x"):
            exam.set_value("bad", compute="2 * x")
        exam.save()
