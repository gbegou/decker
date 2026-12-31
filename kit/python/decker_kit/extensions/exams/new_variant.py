"""New variant

Makes a variant and asks for its numbers. The values that decker computes follow by themselves.
"""
import decker_kit as decker
from decker_kit import fields

doc = decker.current()
# The numbers that somebody gave: not the computed ones, nor the words.
given = {name: one for name, one in doc.values().items() if not one.get("compute") and isinstance(one["value"], (int, float))}
if not given:
    raise decker.Abort("The document has no named value to change. Add some in View, Notations.")
numbers = decker.ask(
    "Numbers in the new variant",
    **{
        name: fields.Number(f"{name} ({one['unit']})" if one["unit"] else name, one["value"], help=one["description"])
        for name, one in given.items()
    },
)
file = doc.add_variant()
for name, one in given.items():
    number = getattr(numbers, name)
    if number != one["value"]:
        doc.set_value(name, number, file=file)
print(decker.say("Made {file}", file=file))
