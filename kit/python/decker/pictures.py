"""What is known of a picture wherever it is used: its caption and its credit.

They belong to the file, not to a figure or a slide: the same words come back wherever the
picture is, printed there or not. See :meth:`decker.Document.picture`.
"""

from __future__ import annotations

from typing import Any, Protocol

from ._text import plain, runs


class Owner(Protocol):
    """A document or a presentation: what keeps the captions and the credits."""

    @property
    def metadata(self) -> dict[str, Any]:
        """The title block."""

    def _set_picture_info(self, change: dict[str, Any]) -> None:
        """Queues a change of what is known of a picture."""


class Picture:
    """A picture of a document or a presentation, by its file: a handle that reads and sets
    what is known of it now. What was never said is empty."""

    def __init__(self, owner: Owner, file: str) -> None:
        self._owner = owner
        self.file = file
        """The file, as the document names it (``figures/tank.jpg``)."""

    def _info(self) -> dict[str, Any]:
        """The program's record of the picture; empty when nothing is known."""
        for info in self._owner.metadata["pictures"]:
            if info["file"] == self.file:
                return info  # type: ignore[no-any-return]
        return {"file": self.file, "caption": [], "credit": {"author": "", "license": "", "link": ""}}

    def _set(self, **field: Any) -> None:
        """Changes one field."""
        nothing = dict.fromkeys(("caption", "author", "license", "link"))
        self._owner._set_picture_info({"file": self.file, **nothing, **field})

    @property
    def caption(self) -> str:
        """The caption, as plain words. Settable: a figure that printed it prints the new one,
        a figure with words of its own keeps them."""
        return plain(self._info()["caption"])

    @caption.setter
    def caption(self, words: str) -> None:
        self._set(caption=runs(words))

    @property
    def credit(self) -> str:
        """Whose it is, as printed (``"Ana Le Gall, Ifremer"``). Settable."""
        return str(self._info()["credit"]["author"])

    @credit.setter
    def credit(self, words: str) -> None:
        self._set(author=words)

    @property
    def license(self) -> str:
        """The license (``"CC BY 4.0"``). Settable."""
        return str(self._info()["credit"]["license"])

    @license.setter
    def license(self, words: str) -> None:
        self._set(license=words)

    @property
    def link(self) -> str:
        """The address of the picture or of its license, which the printed credit leads to.
        Settable."""
        return str(self._info()["credit"]["link"])

    @link.setter
    def link(self, address: str) -> None:
        self._set(link=address)

    def __repr__(self) -> str:
        return f"<Picture {self.file!r}>"
