"""Picture captions and credits.

They belong to the picture file, not to a figure or a slide, so you get the same ones wherever you use the
picture, whether they're printed there or not. See :meth:`decker_kit.Document.picture`.
"""

from __future__ import annotations

from typing import Any, Protocol

from ._text import plain, runs


class Owner(Protocol):
    """A document or a presentation, which stores the captions and credits."""

    @property
    def metadata(self) -> dict[str, Any]:
        """The title block."""

    def _set_picture_info(self, change: dict[str, Any]) -> None:
        """Queues a change of what is known of a picture."""


class Picture:
    """A picture file in a document or a presentation, with its caption and credit. It's a handle: what you read is
    current, and what you set changes the document. Fields nobody filled in are empty."""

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
        """The caption, as plain text. You can set it. Figures that used the old caption get the new one, and figures
        with a caption written just for them keep it."""
        return plain(self._info()["caption"])

    @caption.setter
    def caption(self, words: str) -> None:
        self._set(caption=runs(words))

    @property
    def credit(self) -> str:
        """Who made the picture, as printed (``"Ana Le Gall, Ifremer"``). You can set it."""
        return str(self._info()["credit"]["author"])

    @credit.setter
    def credit(self, words: str) -> None:
        self._set(author=words)

    @property
    def license(self) -> str:
        """The license (``"CC BY 4.0"``). You can set it."""
        return str(self._info()["credit"]["license"])

    @license.setter
    def license(self, words: str) -> None:
        self._set(license=words)

    @property
    def link(self) -> str:
        """The web address for the picture or its license. The printed credit links to it. You can set it."""
        return str(self._info()["credit"]["link"])

    @link.setter
    def link(self, address: str) -> None:
        self._set(link=address)

    def __repr__(self) -> str:
        return f"<Picture {self.file!r}>"
