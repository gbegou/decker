"""Points totals

Shows how many points each copy and each exercise is worth, and keeps the total in a named value. Write
$val.total$ where you want it on the paper. Run the macro again when you change a question.
"""
import decker_kit as decker

doc = decker.current()
questions = doc.questions()
if not any(question["points"] for question in questions):
    raise decker.Abort("No question has points. Give them in the panel of each answer space.")

print(decker.say("Copies"))
editions = doc.editions()
for edition in editions:
    print(f"  {edition['name'] or decker.say('Without tagged blocks')}: {edition['points'] or 0:g}")

# An exercise is a heading with its questions, or a question alone when there is no heading.
print(decker.say("Exercises"))
first = editions[0]
exercises = {}
for question in questions:
    printed = question["printed"].get(first["id"])
    if printed:
        name = question["section"] or question["number"]
        exercises[name] = exercises.get(name, 0) + (printed["points"] or 0)
for name, points in exercises.items():
    print(f"  {name}: {points:g}")

doc.set_value("total", first["points"] or 0, description="Points, from the macro Points totals")
