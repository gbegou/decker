"""What a macro says, in the language of the window that runs it: :func:`decker.say`.

An extension has the same texts in other languages, in ``[words.fr]`` of its ``extension.toml``. The program finds those
of the window's language and gives them to the macro as JSON in ``DECKER_WORDS`` (``decker-host/src/extensions/words.rs``).
"""

from __future__ import annotations

import json
import os
import re
from functools import cache


@cache
def _words() -> dict[str, str]:
    """The texts of the language, by the English ones; none in English."""
    try:
        return dict(json.loads(os.environ.get("DECKER_WORDS") or "{}"))
    except ValueError:
        return {}


def _agreed(text: str, holes: dict[str, object], *, zero_is_one: bool) -> str:
    """The text with one of the two words of each ``{count|question|questions}``. In French, 0 and 1.5 take the first."""

    def word(found: re.Match[str]) -> str:
        count = float(str(holes[found[1]]))
        return found[2] if count == 1 or zero_is_one and abs(count) < 2 else found[3]

    return re.sub(r"{(\w+)\|([^|{}]*)\|([^|{}]*)}", word, text)


def say(text: str, /, **holes: object) -> str:
    """Gives a text of your macro in the language of the window, with ``holes`` in the places of their names::

        print(decker.say("{count} {count|question|questions} drawn", count=3))

    ``{count|question|questions}`` is the first word for one, and the second for more.

    The other languages come from the extension the macro is in: its ``extension.toml`` has them under
    ``[words.fr]``, by the English text. Where there is none, you get the English. :func:`decker.ask` and
    :class:`decker.Abort` look for their texts by themselves, so you only need this for what you print, and for a text
    with holes.
    """
    said = _words().get(text, text)
    if not holes:
        return said
    in_french = said is not text and os.environ.get("DECKER_LANGUAGE", "").startswith("fr")
    try:
        return _agreed(said, holes, zero_is_one=in_french).format(**holes)
    except (KeyError, IndexError, ValueError):
        # A mistake in the other language must not stop the macro.
        return _agreed(text, holes, zero_is_one=False).format(**holes)
