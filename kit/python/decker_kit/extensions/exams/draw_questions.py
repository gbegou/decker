"""Draw questions from a bank

Draws questions at random until they add up to the points you ask for. The same seed draws the same questions from
the same bank. The seed is written in the answer key, and nowhere else.
"""
import random

import decker_kit as decker
from decker_kit import fields

doc = decker.current()
asked = decker.ask(
    "Draw questions",
    bank=fields.Document("Bank"),
    tag=fields.Text("Tag", help="Only questions with this tag, such as easy. Leave it empty for all of them."),
    points=fields.Number("Points", 20, least=0),
    seed=fields.Number("Seed", random.randrange(1000), whole=True, help="The same number draws the same questions."),
)

# The questions that can be drawn: they have points and the tag, and aren't in the exam already.
already = {question["text"] for question in doc.questions()}
questions = [
    question
    for question in decker.questions(asked.bank)
    if question["points"] and question["text"] not in already and (not asked.tag or asked.tag in question["tags"])
]
random.Random(asked.seed).shuffle(questions)

# For each total that can be reached, the first questions found that reach it.
reached = {0: []}
for question in questions:
    for total, chosen in list(reached.items()):
        more = round(total + question["points"], 3)
        if more <= asked.points:
            reached.setdefault(more, chosen + [question])
total = max(reached)
drawn = reached[total]
if not drawn:
    raise decker.Abort("No question of the bank fits. Try another tag or more points.")

last = doc.insert_questions(asked.bank, drawn)[-1]

# Only the editions that show solutions print this line.
if doc.metadata["language"].startswith("fr"):
    line = f"Questions tirées de {asked.bank.stem}, graine {asked.seed}."
else:
    line = f"Questions drawn from {asked.bank.stem}, seed {asked.seed}."
note = doc.append_paragraph(line)
note.show_in = ["solution"]

print(decker.say("{count} {count|question|questions} drawn with seed {seed}, {points:g} {points|point|points}", count=len(drawn), seed=asked.seed, points=total))
if total < asked.points:
    print(decker.say("No draw gives {asked:g} points: {found:g} is the closest below.", asked=asked.points, found=total))
