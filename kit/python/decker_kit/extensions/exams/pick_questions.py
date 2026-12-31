"""Pick questions from a bank

A bank is a document with questions you want to use again. The ones you check are copied after the block your cursor
is in, with their solutions, answer spaces, pictures and named values.
"""
import decker_kit as decker
from decker_kit import fields

doc = decker.current()
bank = decker.ask("Pick questions", bank=fields.Document("Bank")).bank
questions = decker.questions(bank)
if not questions:
    raise decker.Abort("The bank has no numbered question and no exercise.")


def about(question):
    """The line under a question: where it is, its tags, its points."""
    points = decker.say("{points:g} pt", points=question["points"]) if question["points"] else ""
    solution = "" if question["has_solution"] else decker.say("no solution")
    return " · ".join(part for part in (question["section"], ", ".join(question["tags"]), points, solution) if part)


picked = decker.ask(
    "Pick questions",
    questions=fields.Choices("Questions", questions, name=lambda question: question["text"], about=about),
).questions
if not picked:
    raise decker.Abort("You checked no question.")
doc.insert_questions(bank, picked, after=doc.selection.block)
total = sum(one["points"] or 0 for one in picked)
print(decker.say("{count} {count|question|questions} inserted, {points:g} {points|point|points}", count=len(picked), points=total))
