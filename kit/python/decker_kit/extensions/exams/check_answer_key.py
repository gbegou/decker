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
    print(decker.say("Question {number} ({text}): {problem}", number=question["number"], text=question["text"][:40], problem=words))


# The copies that print the same file of values are those of one variant.
for file in dict.fromkeys(one["values"] for one in editions):
    copies = [one for one in editions if one["values"] == file]
    for question in questions:
        printed = question["printed"]
        there = [one for one in copies if one["id"] in printed]
        absent = [one["name"] for one in copies if one["id"] not in printed]
        if there and absent:
            tell(question, decker.say("not in {copies}", copies=", ".join(absent)))
        points = {one["name"]: printed[one["id"]]["points"] or 0 for one in there}
        if len(set(points.values())) > 1:
            each = [decker.say("{points:g} in {copy}", points=value, copy=name) for name, value in points.items()]
            tell(question, decker.say("points differ: {points}", points=", ".join(each)))
        for key in there:
            if "solution" in key["shows"] and not printed[key["id"]]["has_solution"]:
                if question["has_solution"]:
                    why = decker.say("its solution has a tag that the copy doesn't show")
                else:
                    why = decker.say("it has no solution")
                tell(question, decker.say("{copy} prints no solution: {why}", copy=key["name"], why=why))

if problems:
    print(decker.say("{count} {count|problem|problems}", count=problems))
else:
    print(decker.say("The {copies} copies agree on {questions} {questions|question|questions}.", copies=len(editions), questions=len(questions)))
