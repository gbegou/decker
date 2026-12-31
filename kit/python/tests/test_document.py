"""A document through the real program: reading, editing, steps, typesetting, saving."""

from __future__ import annotations

from pathlib import Path

import pytest

import decker_kit as decker


def test_a_document_is_read_block_by_block(doc: decker.Document):
    kinds = [block.kind for block in doc.blocks]
    assert kinds == ["Heading", "Paragraph", "Paragraph"]
    heading = doc.headings()[0]
    assert isinstance(heading, decker.Heading) and heading.level == 1 and heading.text == "Tank runs"
    assert doc.paragraphs()[1].text == "The second run was faster."
    assert doc.title == "" and "We ran the tank twice" in doc.text


def test_text_is_set_and_the_block_keeps_its_place(doc: decker.Document):
    second = doc.paragraphs()[1]
    second.text = "The second run\nwas much faster."
    assert second.text == "The second run\nwas much faster."
    assert [block.id for block in doc.blocks][-1] == second.id
    doc.save()
    assert "was much faster" in (doc.path / "document.md").read_text(encoding="utf-8")


def test_markdown_is_read_into_blocks(doc: decker.Document):
    doc.append_equation("E = m c^2", label="eq:mass")
    added = doc.append_markdown("## Method\n\nSee @eq:mass and [@smith2020]. The sum $a + b$.\n")
    assert [block.kind for block in added] == ["Heading", "Paragraph"]
    # The label is in the document already, not in the Markdown: it still is a reference.
    assert [reference.label for reference in doc.references()] == ["eq:mass"]
    assert [citation.keys for citation in doc.citations()] == [["smith2020"]]
    first = doc.insert_markdown("Before everything.\n", after=None)[0]
    assert first.index == 0


def test_a_table_is_made_changed_and_formatted(doc: decker.Document):
    table = doc.append_table(
        [["Run", "Speed"], ["1", "0.5"], ["2", "0.75"]], header_rows=1, caption="The runs.", label="tbl:runs"
    )
    assert isinstance(table, decker.Table) and table.label == "tbl:runs"
    assert table.rows == [["Run", "Speed"], ["1", "0.5"], ["2", "0.75"]]
    assert doc.table("tbl:runs").caption == "The runs."
    table.column(1).align = "right"
    table.cell(2, 1).text = "0.8"
    table.insert_row(3)
    assert table.header_rows == 1 and table.column(1).align == "right"
    assert table.rows[2][1] == "0.8" and table.row_count == 4


def test_everything_that_is_set_is_tracked_when_changes_are(doc: decker.Document):
    table = doc.append_table([["Run", "Speed"], ["1", "0.5"]], header_rows=1, caption="The runs.")
    equation = doc.append_equation("x = 1")
    doc.track_changes = True
    assert doc.track_changes
    doc.paragraphs()[1].text = "The second run was slower."
    table.cell(1, 1).text = "0.8 m/s"
    table.caption = "Both runs."
    equation.source = "x = 2"
    # What is read is the text as it will be, without what is struck.
    assert doc.paragraphs()[1].text == "The second run was slower."
    assert (table.cell(1, 1).text, table.caption, equation.source) == ("0.8 m/s", "Both runs.", "x = 2")
    source = doc.source
    for struck in ("[faster]{.deletion", "[5]{.deletion", "[The]{.deletion", "$$ x = 1 $$"):
        assert struck in source, source
    assert source.count("{.insertion") == 4, source


def test_a_dataframe_like_object_becomes_a_table(doc: decker.Document):
    class DataFrame:
        """Looks like a pandas DataFrame to the package, which does not import pandas."""

        __module__ = "pandas.core.frame"
        columns = ["a", "b"]

        class values:
            @staticmethod
            def tolist():
                return [[1, 2.5], [3, 4.5]]

    DataFrame.__name__ = "DataFrame"
    table = doc.append_table(DataFrame())
    assert table.rows == [["a", "b"], ["1", "2.5"], ["3", "4.5"]] and table.header_rows == 1


def test_equations_figures_and_labels(doc: decker.Document, tmp_path: Path):
    equation = doc.append_equation("a^2 + b^2 = c^2", label="eq:pythagoras")
    assert isinstance(equation, decker.Equation) and equation.source == "a^2 + b^2 = c^2"
    equation.source = "E = m c^2"
    assert doc.block("eq:pythagoras").text == "E = m c^2"
    picture = tmp_path / "tank.svg"
    picture.write_text('<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20"/></svg>')
    figure = doc.append_figure(picture, caption="The tank.", label="fig:tank", width=0.5)
    assert figure.caption == "The tank." and figure.width == 0.5 and figure.pictures == ["figures/tank.svg"]
    assert doc.figure("fig:tank").label == "fig:tank"
    with pytest.raises(KeyError):
        doc.figure("eq:pythagoras")
    figure.picture().credit, figure.picture().license = "Ana Le Gall", "CC BY 4.0"
    figure.picture().caption = "The tank of Brest."
    figure.shows_credit = True
    assert figure.shows_credit and doc.picture("figures/tank.svg").credit == "Ana Le Gall"
    assert 'credit = "Ana Le Gall"\nlicense = "CC BY 4.0"' in doc.source and 'credit="under"' in doc.source
    assert figure.caption == "The tank.", "words of the figure's own stay"
    assert doc.page_png(0, dpi=36)[:8] == b"\x89PNG\r\n\x1a\n"


def test_a_step_is_one_undo_and_a_failing_step_is_taken_back(doc: decker.Document):
    before = doc.source
    with doc.step("Edit three things"):
        doc.paragraphs()[0].text = "One."
        doc.paragraphs()[1].text = "Two."
        doc.append_paragraph("Three.")
    assert doc.text.endswith("Three.")
    doc.undo()
    assert doc.source == before

    with pytest.raises(RuntimeError, match="boom"):
        with doc.step("Doomed"):
            doc.paragraphs()[0].text = "Lost."
            doc.append_markdown("# Also lost\n")
            raise RuntimeError("boom")
    assert doc.source == before
    doc.redo()  # nothing was kept to redo
    assert doc.source == before


def test_a_command_the_program_refuses_raises_and_undoes_the_step(doc: decker.Document):
    before = doc.source
    first = doc.paragraphs()[0]
    with pytest.raises(decker.Refused):
        with doc.step("Doomed"):
            first.text = "Changed."
            doc.paragraphs()[1].remove()
            doc.paragraphs()[1].remove() if False else None
            gone = doc.paragraphs()[0]
            gone.remove()
            gone.remove()  # the second removal does not apply
    assert doc.source == before


def test_changes_queued_without_a_step_are_all_done_or_none(doc: decker.Document):
    before = doc.source
    gone = doc.paragraphs()[0]
    doc.paragraphs()[1].text = "Changed."
    gone.remove()
    gone.remove()  # does not apply: the block is gone
    with pytest.raises(decker.Refused):
        doc.flush()
    assert doc.source == before


def test_blocks_that_are_gone_say_so(doc: decker.Document):
    last = doc.blocks[-1]
    last.remove()
    with pytest.raises(decker.BlockGone):
        _ = last.text
    assert "removed" in repr(last)


def test_found_words_are_replaced_styled_and_commented(doc: decker.Document):
    found = doc.find("run", whole_words=True)
    assert [match.block.kind for match in found] == ["Paragraph", "Paragraph"]
    assert found[0].text == "run"
    found[0].style(bold=True)
    with pytest.raises(decker.StaleMatch):
        found[1].replace("trial")
    assert "**run**" in doc.source
    doc.replace_all("run", "trial", whole_words=True)
    assert doc.find("run", whole_words=True) == []
    doc.add_comment(doc.paragraphs()[0], "Check this.")
    assert "Check this." in doc.source


def test_the_title_and_the_metadata(doc: decker.Document):
    doc.title = "Tank runs, March"
    doc.set_metadata(date="2026-03-01", keywords=["tank", "waves"])
    assert doc.title == "Tank runs, March" and doc.metadata["keywords"] == ["tank", "waves"]
    with pytest.raises(TypeError):
        doc.set_metadata(nonsense=1)


def test_the_layout_is_changed_by_the_names_of_its_options(doc: decker.Document):
    doc.set_layout(headings={"numbering": "Problem 1"}, page={"margins": {"left": "30mm"}})
    assert doc.layout["page"]["margins"]["left"] == "30mm" and 'numbering = "Problem 1"' in doc.source
    assert doc.measures().text_width < 459
    with pytest.raises(TypeError, match="has no option 'margin'.*margins"):
        doc.set_layout(page={"margin": "30mm"})
    with pytest.raises(TypeError, match="group of options"):
        doc.set_layout(headings="Problem 1")
    doc.set_layout("JFM")
    assert doc.layout["base"] == "JFM" and doc.layout["headings"]["numbering"] != "Problem 1"
    with pytest.raises(ValueError, match="There are: A4 article"):
        doc.set_layout("Nature of things")
    with pytest.raises(decker.Refused, match="30 parrots"):
        doc.set_layout(page={"width": "30 parrots"})
        doc.flush()


def test_authors_are_given_by_name_with_the_names_of_their_institutions(doc: decker.Document):
    doc.set_metadata(authors=[
        {"name": "Ana Lopes", "institutions": ["Brest", "Ifremer"], "email": "ana@example.org"},
        {"name": "Ben Ode", "institutions": "Ifremer"},
        "Cy",
    ])
    assert doc.metadata["affiliations"] == ["Brest", "Ifremer"]
    assert [author["affiliations"] for author in doc.metadata["authors"]] == [[0, 1], [1], []]
    # Who stays keeps the rest, and an institution nobody has goes.
    doc.set_metadata(authors=["Ben Ode"])
    assert doc.metadata["affiliations"] == ["Ifremer"] and doc.metadata["authors"][0]["affiliations"] == [0]
    with pytest.raises(TypeError, match="no field 'mail'"):
        doc.set_metadata(authors=[{"name": "Ana", "mail": "a@b.c"}])


def test_numbers_that_wait_are_updated_when_asked(doc: decker.Document):
    doc.set_metadata(numbers_on_demand=True)
    assert not doc.settle()["old_numbers"]
    doc.append_heading("Last")
    assert doc.settle()["old_numbers"]
    doc.update_numbers()
    assert not doc.settle()["old_numbers"]


def test_the_page_is_measured_and_typeset_and_exported(doc: decker.Document, tmp_path: Path):
    measures = doc.measures()
    assert 400 < measures.text_width < measures.page_width and measures.size > 6
    assert doc.page_count == 1 and doc.diagnostics() is not None
    pdf = tmp_path / "out.pdf"
    doc.export_pdf(pdf)
    assert pdf.read_bytes().startswith(b"%PDF")
    problems = doc.export(tmp_path / "out.docx", "word")
    assert problems == [] or all(isinstance(one, decker.Diagnostic) for one in problems)
    assert (tmp_path / "out.docx").exists()
    with pytest.raises(ValueError):
        doc.export(tmp_path / "x", "rtf")


def test_what_the_program_finds_wrong_comes_back_as_diagnostics(doc: decker.Document):
    doc.append_markdown("An entry nobody listed: [@nobody2020].\n")
    found = doc.diagnostics()
    assert [one.code for one in found] == ["citation.unknown"]
    assert "nobody2020" in found[0].message and str(found[0]).startswith(found[0].severity + ": ")
    assert found[0].block == doc.blocks[-1].id


def test_the_selection_is_nothing_in_a_script(doc: decker.Document):
    assert doc.selection.kind == "nothing" and doc.selection.block is None


def test_unsaved_work_is_dropped_on_the_next_opening_unless_recovered(folder: Path):
    with decker.open(folder) as first:
        first.paragraphs()[0].text = "Not saved."
        first.settle()
    with decker.open(folder) as second:
        assert second.paragraphs()[0].text == "We ran the tank twice. The first run was slow."
    with decker.open(folder) as third:
        third.paragraphs()[0].text = "Not saved either."
        third.settle()
    with decker.open(folder, recover=True) as fourth:
        assert fourth.paragraphs()[0].text == "Not saved either."


def test_create_makes_a_document_and_refuses_a_second_one(tmp_path: Path):
    with decker.create(tmp_path / "new", title="Waves") as doc:
        assert doc.title == "Waves"
        doc.append_markdown("# Intro\n\nHello.\n")
        doc.save()
    assert "Hello." in (tmp_path / "new" / "document.md").read_text(encoding="utf-8")
    with pytest.raises(decker.Refused):
        decker.create(tmp_path / "new", title="Again")


def test_a_folder_that_holds_nothing_is_refused(tmp_path: Path, program: str):
    with pytest.raises(decker.Refused):
        decker.open(tmp_path / "nowhere")


def test_two_documents_share_one_program(folder: Path, tmp_path: Path):
    other = tmp_path / "other"
    other.mkdir()
    (other / "document.md").write_text("Other.\n", encoding="utf-8")
    with decker.open(folder) as one, decker.open(other) as two:
        assert one.paragraphs()[0].text.startswith("We ran") and two.paragraphs()[0].text == "Other."
        assert one._host is two._host


def test_slides_through_the_package(tmp_path: Path):
    with decker.create_presentation(tmp_path / "talk", title="Tides", theme="Ocean") as talk:
        assert talk.slide_count == 1 and talk.diagnostics() is not None
        assert talk.slide_png(0, dpi=36)[:4] == b"\x89PNG"
        talk.export_pdf(tmp_path / "talk.pdf", per_click=True)
        talk.export_pdf(tmp_path / "all.pdf", edition="all", with_notes=True)
        talk.export_pdf(tmp_path / "paper.pdf", per_page=4, lines=True)
        with pytest.raises(ValueError, match="per_page"):
            talk.export_pdf(tmp_path / "paper.pdf", per_click=True, per_page=4)
        assert talk.export(tmp_path / "pictures", "svg") == []
        assert (tmp_path / "pictures" / "slide-01.svg").exists()
        talk.save()
        assert (tmp_path / "talk.pdf").read_bytes().startswith(b"%PDF")
        with pytest.raises(IndexError):
            talk.slide_png(4)
    assert (tmp_path / "talk" / "presentation.toml").exists()


def test_current_explains_that_macros_are_not_there_yet():
    with pytest.raises(RuntimeError, match="macros"):
        decker.current()


def test_the_works_and_notations_can_be_listed(doc: "decker.Document", folder):
    assert doc.entries() == []
    (folder / "references.bib").write_text(
        "@article{smith2020,\n  author = {Smith, Ana},\n  title = {Tanks},\n  journal = {J},\n  year = {2020}\n}\n",
        encoding="utf-8",
    )
    doc.set_metadata(bibliography=["references.bib"])
    doc.append_markdown("See [@smith2020].")
    entries = doc.entries()
    assert [(entry.key, entry.year, entry.title, entry.cited) for entry in entries] == [("smith2020", "2020", "Tanks", True)]
    assert doc.notations() == []


def test_a_latex_preamble_becomes_notations(doc: "decker.Document"):
    preamble = r"\newcommand{\speed}{\mathbf{u}} \newacronym{dns}{DNS}{direct simulation} \newcommand{\pick}[2][x]{#1_#2}"
    left = doc.import_notations(preamble)
    assert list(left) == ["pick"] and "optional" in left["pick"]
    assert [one["name"] for one in doc.notations()] == ["speed", "dns"]
    assert list(doc.import_notations(r"\newcommand{\speed}{c}")) == ["speed"]
    assert doc.import_notations(r"\newcommand{\speed}{c}", replace=True) == {}
    assert doc.notations()[0]["symbol"][0]["typst"] == "c"


def test_a_copy_is_a_file_or_a_folder(folder: Path, tmp_path: Path):
    before = (folder / "document.md").read_text(encoding="utf-8")
    with decker.open(folder) as doc:
        doc.append_paragraph("Not saved.")
        doc.save_copy(tmp_path / "copy.dkw")
        doc.undo()
    assert (folder / "document.md").read_text(encoding="utf-8") == before
    with decker.open(tmp_path / "copy.dkw") as copy:
        assert copy.paragraphs()[-1].text == "Not saved."
        copy.save_copy(tmp_path / "copy")
    assert "Not saved." in (tmp_path / "copy" / "document.md").read_text(encoding="utf-8")


def test_an_answer_space_has_a_form_a_size_and_points(doc: decker.Document):
    [question, space] = doc.append_markdown('Why?\n\n::: {.answer squares="5cm" points="2"}\n:::\n')
    assert isinstance(space, decker.AnswerSpace)
    assert (space.form, space.size, space.points) == ("Squares", 5.0, 2.0)
    space.size, space.points = 4, None
    assert '::: {.answer squares="4cm"}' in doc.source and question.text == "Why?"
