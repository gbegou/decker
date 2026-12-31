"""Check the answer key

Compares the copies of each variant: the same questions, with the same points, and a solution for each in the answer
key. It changes nothing.
"""
import decker_kit as decker

doc = decker.current()
questions = doc.questions()
editions = [one for one in doc.editions() if one["id"] != "all"]
if len(editions) < 2:
    raise decker.Abort("There is only one copy: there is nothing to compare.")
problems = 0


def tell(question, words):
    """Prints a problem of a question."""
    global problems
    problems += 1
    print(f"Question {question['number']} ({question['text'][:40]}): {words}")


# The copies that print the same file of values are those of one variant.
for file in dict.fromkeys(one["values"] for one in editions):
    copies = [one for one in editions if one["values"] == file]
    for question in questions:
        printed = question["printed"]
        there = [one for one in copies if one["id"] in printed]
        absent = [one["name"] for one in copies if one["id"] not in printed]
        if there and absent:
            tell(question, f"not in {', '.join(absent)}")
        points = {one["name"]: printed[one["id"]]["points"] or 0 for one in there}
        if len(set(points.values())) > 1:
            tell(question, "points differ: " + ", ".join(f"{value:g} in {name}" for name, value in points.items()))
        for key in there:
            if "solution" in key["shows"] and not printed[key["id"]]["has_solution"]:
                why = "its solution has a tag that the copy doesn't show" if question["has_solution"] else "it has no solution"
                tell(question, f"{key['name']} prints no solution: {why}")

print(f"{problems} problem(s)" if problems else f"The {len(editions)} copies agree on {len(questions)} question(s).")
