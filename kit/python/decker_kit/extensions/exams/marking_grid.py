"""Marking grid

Adds a table with a line for each question: its points, and room for the mark. It lists the questions that have no
solution yet. Run it again when the questions change: the new grid replaces the old one.
"""
import decker_kit as decker
from decker_kit import fields

doc = decker.current()
questions = doc.questions()
if not any(one["points"] for one in questions):
    raise decker.Abort("No question has points. Give them in the panel of each answer space.")

editions = [one for one in doc.editions() if one["id"] != "all"] or doc.editions()
edition = decker.ask(
    "Marking grid",
    fields.Choice(
        "For",
        editions,
        value=next((one for one in editions if "solution" in one["shows"]), None),
        help="The copy whose questions and points it has.",
        name=lambda one: one["name"] or decker.say("Without tagged blocks"),
    ),
)

# The questions of that copy, with the points it prints.
questions = [one for one in questions if edition["id"] in one["printed"]]
points = {one["rank"]: one["printed"][edition["id"]]["points"] or 0 for one in questions}

french = doc.metadata["language"].startswith("fr")
question, worth, mark, total = ("Question", "Points", "Note", "Total") if french else ("Question", "Points", "Mark", "Total")
rows, section = [[question, worth, mark]], ""
for one in questions:
    if one["section"] != section:
        section = one["section"]
        rows.append([section, "", ""])
    rows.append([one["number"], f"{points[one['rank']]:g}", ""])
rows.append([total, f"{sum(points.values()):g}", ""])

# The old grid, with its note. They have the tag "grid".
for block in doc.blocks:
    if "grid" in block.show_in:
        block.remove()
grid = [doc.append_table(rows, header_rows=1, align=["left", "center", "center"])]
missing = [one["number"] for one in questions if not one["has_solution"]]
if missing:
    line = "Sans solution : " if french else "No solution yet: "
    grid.append(doc.append_paragraph(line + ", ".join(missing)))
    print(decker.say("No solution yet: {questions}", questions=", ".join(missing)))

# Only the copies that show one of these tags print the grid: that copy, and those that show the same tags.
for block in grid:
    block.show_in = ["grid"]
own = doc.metadata["editions"]
for one in own:
    others = [tag for tag in one["shows"] if tag != "grid"]
    same = [tag for tag in edition["shows"] if tag != "grid"]
    one["shows"] = others + ["grid"] if others == same and one["exam"]["answers"] == edition["answers"] else others
if own:
    doc.set_metadata(editions=own)
print(decker.say("{count} {count|question|questions}, {points:g} {points|point|points}", count=len(questions), points=sum(points.values())))
