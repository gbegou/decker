"""The types generated from the Rust messages are those of the schema, and the hand-written
pieces that mirror the schema (the plain style of a run) have not drifted from it."""

from __future__ import annotations

import importlib.util
import json
import typing
from pathlib import Path

from decker_kit import _text
from decker_kit._wire import types

PYTHON = Path(__file__).resolve().parents[1]
SCHEMA = PYTHON / "decker_kit" / "_wire" / "schema.json"


def _tool():
    """The generator, which is a script and not part of the package."""
    spec = importlib.util.spec_from_file_location("wire_tool", PYTHON / "tools" / "wire.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_the_generated_types_are_up_to_date():
    fresh = _tool().generate(SCHEMA.read_text(encoding="utf-8"))
    committed = (PYTHON / "decker_kit" / "_wire" / "types.py").read_text(encoding="utf-8").replace("\r\n", "\n")
    assert committed == fresh, "types.py is out of date: run `python3 python/tools/wire.py` and commit the result"


def test_the_fingerprint_is_the_one_the_program_computes():
    tool = _tool()
    # The same values as the Rust test of `decker_host::fingerprint`.
    assert tool.fingerprint("") == "cbf29ce484222325"
    assert tool.fingerprint("a") == "af63dc4c8601ec8c"
    assert tool.fingerprint("a\r\n") == tool.fingerprint("a\n")
    assert types.SCHEMA_FINGERPRINT == tool.fingerprint(SCHEMA.read_text(encoding="utf-8"))


def test_the_types_can_be_read_by_a_type_checker_at_run_time():
    # Every name a record mentions is defined in the module: resolving them all would
    # raise a NameError otherwise.
    for name in ("Block", "Call_Batch", "Reply_Blocks", "Push", "Command_InsertBlock", "Table", "Figure"):
        assert typing.get_type_hints(getattr(types, name), vars(types)), name


def test_a_run_of_plain_words_has_every_field_the_schema_requires():
    defs = json.loads(SCHEMA.read_text(encoding="utf-8"))["$defs"]
    assert set(_text.PLAIN_STYLE) == set(defs["CharStyle"]["required"])
    inline = _text.runs("words")[0]
    assert set(inline) == set(defs["Inline"]["required"])
    assert set(inline["kind"]["value"]) == set(defs["Run"]["required"])
