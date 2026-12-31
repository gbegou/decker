"""Flag numbers that differ from results.json

Reads results.json, a file beside the document that holds the results as they are now:

    {"decay time": 3.14, "peak": 12.5, "runs": {"slow": 0.82}}

and compares it with the numbers written in the text. A number with a decimal point, or of
three digits or more, that is within 10 % of a value of the file but is not that value (at
the number of digits it is written with) is a number that probably was not updated: it gets
a comment that says what the file holds. Numbers far from every value are other quantities
and are left alone. Nothing is changed but the comments.
"""

import json
import re

import decker_kit as decker

doc = decker.current()
if not isinstance(doc, decker.Document):
    raise decker.Abort("This macro checks the numbers of a document: open one in decker Write.")

results_file = doc.path / "results.json"
if not results_file.is_file():
    raise decker.Abort("There is no results.json beside the document.")


def flatten(data, prefix=""):
    """The numbers of a nested dict, by the names that lead to them."""
    for key, value in data.items():
        name = f"{prefix}{key}"
        if isinstance(value, dict):
            yield from flatten(value, name + " / ")
        elif isinstance(value, (int, float)) and not isinstance(value, bool):
            yield name, float(value)


results = dict(flatten(json.loads(results_file.read_text(encoding="utf-8"))))
NUMBER = re.compile(r"(?<![\w.])-?\d+(?:\.\d+)?(?![\w])")

flagged = 0
for paragraph in doc.paragraphs():
    notes = []
    for written in NUMBER.findall(paragraph.text):
        digits = len(written.split(".")[1]) if "." in written else 0
        if digits == 0 and len(written.lstrip("-")) < 3:
            continue
        number = float(written)
        if any(round(value, digits) == number for value in results.values()):
            continue
        near = [(name, value) for name, value in results.items() if value and abs(number - value) <= 0.1 * abs(value)]
        for name, value in near:
            notes.append(f"The text says {written}; results.json has {name} = {value:g}.")
    if notes:
        doc.add_comment(paragraph, " ".join(notes))
        flagged += len(notes)
        print(f"{paragraph.text[:60]!r}: {' '.join(notes)}")

print(f"{flagged} number(s) to check." if flagged else "Every number that matches a result agrees with results.json.")
