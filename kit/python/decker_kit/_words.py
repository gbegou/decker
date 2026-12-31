"""What a macro says, in the language of the window that runs it: :func:`decker.say`.

An extension has the same texts in other languages, in ``[words.fr]`` of its ``extension.toml``. The program finds those
of the window's language and gives them to the macro as JSON in ``DECKER_WORDS`` (``decker-host/src/extensions/words.rs``).
"""

from __future__ import annotations

import json
import os
from functools import cache


@cache
def _words() -> dict[str, str]:
    """The texts of the language, by the English ones; none in English."""
    try:
        return dict(json.loads(os.environ.get("DECKER_WORDS") or "{}"))
    except ValueError:
        return {}


def say(text: str, /, **holes: object) -> str:
    """Gives a text of your macro in the language of the window, with ``holes`` in the places of their names::

        print(decker.say("{count} question(s) drawn", count=3))

    The other languages come from the extension the macro is in: its ``extension.toml`` has them under
    ``[words.fr]``, by the English text. Where there is none, you get the English. :func:`decker.ask` and
    :class:`decker.Abort` look for their texts by themselves, so you only need this for what you print, and for a text
    with holes.
    """
    said = _words().get(text, text)
    if not holes:
        return said
    try:
        return said.format(**holes)
    except (KeyError, IndexError, ValueError):
        # A mistake in the other language must not stop the macro.
        return text.format(**holes)
