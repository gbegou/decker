"""The child process ``decker host`` and the lines that go to and from it.

One JSON message to a line, as ``decker serve`` speaks to a browser: ``{"id", "call"}`` to
the program, ``{"id", "reply"}`` and ``{"push"}`` back. A thread reads what the program
writes; the script's own thread writes a call and waits for the answer with its number.
Standard error of the program is the script's standard error, so its logs are seen.

Nothing here knows what a document is.
"""

from __future__ import annotations

import atexit
import json
import os
import shutil
import socket
import subprocess
import threading
from pathlib import Path
from typing import IO, Any, Callable

from . import _match
from ._version import __version__
from ._wire.types import SCHEMA_FINGERPRINT
from .errors import ConnectionLost, ProgramNotFound, Refused, VersionMismatch

#: The version of the protocol this package speaks (``PROTOCOL`` in ``decker-host``).
PROTOCOL = 1

#: What a push of a page looks like at the start of its line: the pages are large and a
#: script does not read them, so such a line is not even parsed.
_PAGES = '"event":{"type":"Delta"'


def find_program() -> str:
    """The path of the ``decker`` program.

    In order: the ``DECKER_BIN`` environment variable; ``decker`` on ``PATH``; the program
    built in a checkout of the repository (``kit/target/release`` or ``kit/target/debug``,
    the newer of the two; under ``CARGO_TARGET_DIR`` instead when that is set, as cargo does).
    """
    named = os.environ.get("DECKER_BIN")
    if named:
        if not Path(named).is_file():
            raise ProgramNotFound(f"DECKER_BIN is set to {named}, which is not a file.")
        return named
    on_path = shutil.which("decker")
    if on_path:
        return on_path
    kit = Path(__file__).resolve().parents[2]
    target = Path(os.environ.get("CARGO_TARGET_DIR") or kit / "target")
    built = [target / kind / ("decker.exe" if os.name == "nt" else "decker") for kind in ("release", "debug")]
    built = [path for path in built if path.is_file()]
    if built:
        return str(max(built, key=lambda path: path.stat().st_mtime))
    raise ProgramNotFound(
        "The decker program was not found. Put it on PATH, or set DECKER_BIN to its path "
        "(in a checkout of the repository: `cargo build -p decker` in kit/)."
    )


class Link:
    """A line to a host of decker: messages go out as lines, answers and pushes come back.

    ``call`` sends one message and waits for its answer; ``on_push`` receives what the host
    says on its own, on the reading thread. How the lines travel is the business of the
    subclasses: a child process (:class:`Host`), or a socket to the app that started a macro
    (:class:`MacroLink`).
    """

    #: What is at the other end, for the messages. A script may have found another program than the
    #: one its writer thinks of, so the one that was started says its path.
    _other_end = "The decker program"

    def __init__(
        self, reader: IO[bytes], writer: IO[bytes], on_push: Callable[[dict[str, Any]], None] | None = None
    ) -> None:
        self._reader = reader
        self._writer = writer
        self._on_push = on_push
        self._write_lock = threading.Lock()
        self._waiting: dict[int, list[Any]] = {}
        self._next = 1
        self._lost = False
        self._thread = threading.Thread(target=self._read, name="decker-host-reader", daemon=True)
        self._thread.start()

    def call(self, call: dict[str, Any]) -> dict[str, Any]:
        """Sends a call and gives the reply, as the dict the program wrote.

        Raises :class:`~decker_kit.errors.Refused` when the reply is ``Failed``, with the
        program's sentence, and :class:`~decker_kit.errors.ConnectionLost` when the program
        is gone.
        """
        reply = self.call_unchecked(call)
        if reply["type"] == "Failed":
            raise Refused(reply["value"])
        return reply

    def call_unchecked(self, call: dict[str, Any]) -> dict[str, Any]:
        """Like :meth:`call`, but a ``Failed`` reply is given back as it is."""
        slot: list[Any] = [threading.Event(), None]
        with self._write_lock:
            if self._lost:
                raise ConnectionLost(f"{self._other_end} has ended.")
            number = self._next
            self._next += 1
            self._waiting[number] = slot
            line = json.dumps({"id": number, "call": call}, separators=(",", ":")) + "\n"
            try:
                self._writer.write(line.encode("utf-8"))
                self._writer.flush()
            except (OSError, ValueError) as error:
                self._waiting.pop(number, None)
                raise ConnectionLost(f"{self._other_end} has ended.") from error
        slot[0].wait()
        if slot[1] is None:
            raise ConnectionLost(f"{self._other_end} ended before it answered.")
        return slot[1]  # type: ignore[no-any-return]

    def _read(self) -> None:
        """The reading thread: hands each answer to its waiting call, each push to
        ``on_push``, until the host closes its output."""
        while True:
            try:
                raw = self._reader.readline()
            except (OSError, ValueError):
                break
            if not raw:
                break
            text = raw.decode("utf-8", "replace")
            if text.startswith('{"push"') and _PAGES in text[:90]:
                continue
            try:
                frame = json.loads(text)
            except ValueError:
                continue
            if "push" in frame:
                if self._on_push is not None:
                    self._on_push(frame["push"])
                continue
            slot = self._waiting.pop(frame.get("id", 0), None)
            if slot is not None:
                slot[1] = frame["reply"]
                slot[0].set()
        with self._write_lock:
            self._lost = True
            waiting, self._waiting = self._waiting, {}
        for slot in waiting.values():
            slot[0].set()

    def close(self) -> None:
        """Lets go of the line."""
        for end in (self._writer, self._reader):
            try:
                end.close()
            except OSError:
                pass


class Host(Link):
    """A running ``decker host``: the program, started as a child of the script."""

    def __init__(self, program: str | None = None, on_push: Callable[[dict[str, Any]], None] | None = None) -> None:
        self.program = program or find_program()
        self._other_end = f"The program {self.program}, started as decker,"
        try:
            self._process = subprocess.Popen([self.program, "host"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        except OSError as error:
            raise ProgramNotFound(f"Could not start the decker program {self.program}: {error}") from error
        assert self._process.stdout is not None and self._process.stdin is not None
        super().__init__(self._process.stdout, self._process.stdin, on_push)

    def close(self) -> None:
        """Ends the program: closing its input is how it is told that the script is done.
        Sessions that were not closed keep their unsaved work as a recovery copy."""
        stdin = self._process.stdin
        if stdin is not None and not stdin.closed:
            try:
                stdin.close()
            except OSError:
                pass
        try:
            self._process.wait(timeout=20)
        except subprocess.TimeoutExpired:
            self._process.kill()
            self._process.wait()
        self._thread.join(timeout=5)


class MacroLink(Link):
    """The line from a macro to the window that started it: a socket to the address the
    app put in ``DECKER_ADDRESS``, opened with the one-time ``DECKER_TOKEN``."""

    def __init__(self, address: str, token: str) -> None:
        host, _, port = address.rpartition(":")
        try:
            self._socket = socket.create_connection((host, int(port)), timeout=10)
        except (OSError, ValueError) as error:
            raise ConnectionLost(f"Could not reach decker at {address}: {error}") from error
        self._socket.settimeout(None)
        reader = self._socket.makefile("rb")
        writer = self._socket.makefile("wb")
        writer.write((json.dumps({"macro": token}) + "\n").encode("utf-8"))
        writer.flush()
        ready = reader.readline()
        if b'"ready":true' not in ready.replace(b" ", b""):
            self._socket.close()
            raise ConnectionLost("decker did not accept this macro's connection (is it a macro run from the app?).")
        super().__init__(reader, writer, None)

    def close(self) -> None:
        """Closes the socket; the app sees the macro leave."""
        try:
            self._socket.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass
        self._socket.close()


def greet(host: Link) -> dict[str, Any]:
    """Says hello to a program and checks that it understands the messages of the package.

    Raises :class:`~decker_kit.errors.VersionMismatch` when it does not (see ``_match``).
    """
    mine = f"decker-kit {__version__}"
    reply = host.call_unchecked({"type": "Hello", "value": {"protocol": PROTOCOL, "client": mine}})
    if reply["type"] == "Failed":
        raise VersionMismatch(reply["value"])
    theirs = reply["value"]
    if theirs["schema"] != SCHEMA_FINGERPRINT:
        asked = host.call_unchecked({"type": "Schema"})
        # A program from before that call has a schema nobody can compare.
        names = (
            ["the messages themselves"]
            if asked["type"] == "Failed"
            else _match.differences(_match.own_schema(), json.loads(asked["value"]))
        )
        if names:
            program = host.program if isinstance(host, Host) else host._other_end
            raise VersionMismatch(_match.sentence(names, program, theirs["decker"], __version__))
    return dict(theirs)


class _Shared:
    """The one host of this Python process, started with the first document and ended with
    the last (or at exit), so that several documents share one program."""

    def __init__(self) -> None:
        self._lock = threading.Lock()
        self._host: Host | None = None
        self._users = 0
        self.saves = 0
        """How many times this script saved something: what is open beside may show it."""
        self._listeners: dict[int, Callable[[dict[str, Any]], None]] = {}
        self.files: dict[Path, Any] = {}
        """The documents and presentations open as one file, which is locked for the time of it: the same
        script opening it again is given the same object."""

    def acquire(self) -> Host:
        """The host, started if no document uses one yet."""
        with self._lock:
            if self._host is None:
                host = Host(on_push=self._heard)
                try:
                    greet(host)
                except Exception:
                    host.close()
                    raise
                self._host = host
                atexit.register(self._stop)
            self._users += 1
            return self._host

    def release(self) -> None:
        """A document is done with the host; the last one to be done ends it."""
        with self._lock:
            self._users -= 1
            if self._users <= 0:
                self._stop_locked()

    def listen(self, session: int, listener: Callable[[dict[str, Any]], None]) -> None:
        """Gives a document the events of its session that a script may care about: a
        refusal of something sent without waiting, a change made outside decker."""
        self._listeners[session] = listener

    def forget(self, session: int) -> None:
        """Stops giving a document the events of its session."""
        self._listeners.pop(session, None)
        self.files = {path: one for path, one in self.files.items() if one._session != session}

    def _heard(self, push: dict[str, Any]) -> None:
        """Hands a push to the document it is for, if it is one of those that matter."""
        event = push["event"]
        listener = self._listeners.get(push["session"])
        if listener is not None and event["type"] in ("Refused", "Outside"):
            listener(event)

    def _stop(self) -> None:
        """Ends the program, when Python itself ends."""
        with self._lock:
            self._stop_locked()

    def _stop_locked(self) -> None:
        """The same for a caller that holds the lock already (it cannot be taken twice)."""
        host, self._host, self._users = self._host, None, 0
        self.files = {}
        if host is not None:
            host.close()


shared = _Shared()
