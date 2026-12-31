"""Add a first page

Puts a page with lines for the student's name and number at the start of the copies you choose. If there is one
already, the new one replaces it.
"""
from pathlib import Path

import decker_kit as decker
from decker_kit import fields

# The page is a document in the folder first_page, beside this macro. To use your school's, make your own copy of the
# macro and put a file named first_page.dkw in that folder.
pages = Path(__file__).with_suffix("")

doc = decker.current()
own = doc.metadata["editions"]
if not own:
    raise decker.Abort("This document has no editions. Add some in View, Document and layout, or start from a template of the File menu.")
chosen = decker.ask(
    "First page",
    fields.Choices(
        "Copies that have it",
        own,
        chosen=[one for one in own if one["exam"]["answers"] == "booklet"],
        name=lambda edition: edition["name"] or edition["id"],
    ),
)
if not chosen:
    raise decker.Abort("You checked no copy.")

page = pages / "first_page.dkw"
if not page.exists():
    page = pages / (doc.metadata["language"][:2] or "en")
if not page.exists():
    page = pages / "en"

# The page has the tag "cover", which only the chosen copies show.
for block in doc.blocks:
    if "cover" in block.show_in:
        block.remove()
doc.insert_document(page, show_in=["cover"])
for edition in own:
    others = [tag for tag in edition["shows"] if tag != "cover"]
    edition["shows"] = others + ["cover"] if edition in chosen else others
doc.set_metadata(editions=own)
print(decker.say("First page added to: {copies}", copies=", ".join(one["name"] or one["id"] for one in chosen)))
