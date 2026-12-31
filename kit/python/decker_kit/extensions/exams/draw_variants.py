"""Draw variants

Makes several variants at once, and draws the numbers of each at random, within limits you give. The same seed draws
the same numbers. The answers are computed again for each variant, and printed below for you to check.
"""
import random
import re

import decker_kit as decker
from decker_kit import fields

doc = decker.current()
# The numbers that somebody gave: not the computed ones, nor the words.
given = {name: one for name, one in doc.values().items() if not one.get("compute") and isinstance(one["value"], (int, float))}
if not given:
    raise decker.Abort("The document has no named value to change. Add some in View, Notations.")

asked = decker.ask(
    "Draw variants",
    count=fields.Number("How many", 1, least=1, most=20, whole=True),
    names=fields.Choices("Values to draw", list(given), chosen=list(given)),
    seed=fields.Number("Seed", random.randrange(1000), whole=True, help="The same number draws the same values."),
)
if not asked.names:
    raise decker.Abort("You checked no value.")


def usual(value):
    """The limits proposed for a value: a fifth below and above it, in ten steps."""
    step = float(f"{abs(value) / 25:.1g}") or 1
    return decker.say("{low:g} to {high:g} by {step:g}", low=value - 5 * step, high=value + 5 * step, step=step)


limits = decker.ask(
    "Limits of each value",
    **{
        name: fields.Text(
            f"{name} ({given[name]['unit']})" if given[name]["unit"] else name,
            usual(given[name]["value"]),
            help="from, to, and the step between two values",
        )
        for name in asked.names
    },
)


def values_in(text):
    """The values in "0.2 to 0.4 by 0.05": 0.2, 0.25, 0.3, 0.35 and 0.4. The three numbers count, not the words."""
    try:
        low, high, step = (float(number) for number in re.findall(r"-?[\d.]+(?:e[-+]?\d+)?", text.replace(",", ".")))
        # The digits after the 12th are only the computer's rounding.
        return [float(f"{low + rank * step:.12g}") for rank in range(round((high - low) / step) + 1)]
    except (ValueError, ZeroDivisionError):
        raise decker.Abort(decker.say('Write the limits as "0.2 to 0.4 by 0.05", not "{text}".', text=text)) from None


draw = random.Random(asked.seed)
drawn = {}
for name in asked.names:
    # No two variants have the same value, nor that of the first one, as long as there are enough.
    values = [value for value in values_in(getattr(limits, name)) if value != given[name]["value"]]
    if not values:
        raise decker.Abort(decker.say("There is no other value for {name} within these limits.", name=name))
    drawn[name] = draw.sample(values, asked.count) if len(values) >= asked.count else draw.choices(values, k=asked.count)

for rank in range(asked.count):
    file = doc.add_variant()
    for name in asked.names:
        doc.set_value(name, drawn[name][rank], file=file)
    results = doc.values(file)
    shown = [f"{name} = {results[name]['value']:.4g}" for name in results if not isinstance(results[name]["value"], str)]
    print(f"{file}: {', '.join(shown)}")
print(decker.say("Seed {seed}", seed=asked.seed))
