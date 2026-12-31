"""Export every copy

Writes a PDF of each edition you check, for each variant, in a folder: "Midterm - Answer key B.pdf".
"""
import decker_kit as decker
from decker_kit import fields

doc = decker.current()
# "all" is the document with everything in it: you only want it when the document has no editions of its own.
editions = [one for one in doc.editions() if one["id"] != "all" or not doc.metadata["editions"]]
# A document without solutions, answer spaces or tags has one copy, without a name.
editions = editions or [{"id": "", "name": ""}]


def name_of(edition):
    """What a copy is called."""
    return edition["name"] or decker.say("Paper")


asked = decker.ask(
    "Export every copy",
    folder=fields.Folder("Folder", doc.path.parent / f"{doc.path.stem} PDF"),
    editions=fields.Choices("Copies", editions, chosen=editions, name=name_of),
)
if not asked.editions:
    raise decker.Abort("You checked no copy.")

asked.folder.mkdir(parents=True, exist_ok=True)
for edition in asked.editions:
    # A file name can't have these signs on Windows.
    name = "".join("-" if sign in '\\/:*?"<>|' else sign for sign in name_of(edition))
    file = asked.folder / f"{doc.path.stem} - {name}.pdf"
    doc.export_pdf(file, edition=edition["id"] or None)
    print(file.name)
print(decker.say("{count} {count|file|files} in {folder}", count=len(asked.editions), folder=asked.folder))
