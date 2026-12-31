#!/usr/bin/env python3
"""Writes the Python types of the wire from its JSON schema.

The messages between a script and the decker program are Rust types. Rust writes their
JSON schema (``cargo run -p decker-host --example wire`` writes
``decker_kit/_wire/schema.json``); this script turns that file into ``decker_kit/_wire/types.py``:
a ``TypedDict`` for every record and every variant of a tagged enumeration, a ``Literal``
for every plain enumeration, a ``Union`` for the enumeration as a whole.

Run it after the schema changed::

    python3 python/tools/wire.py            # writes decker/_wire/types.py
    python3 python/tools/wire.py --check    # exits 1 when types.py is out of date

Only the standard library is used. ``types.py`` is never edited by hand: a test
(``tests/test_wire.py``) fails when it is not what this script writes now.
"""

from __future__ import annotations

import json
import keyword
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
WIRE = HERE.parent / "decker_kit" / "_wire"
SCHEMA = WIRE / "schema.json"
TYPES = WIRE / "types.py"

HEADER = '''\
"""The messages of the wire as Python types. Generated; do not edit.

Written by ``python/tools/wire.py`` from ``schema.json``, which the Rust types of
``decker-host`` write. Every record is a ``TypedDict``; an enumeration whose variants
carry values is a ``Union`` of one ``TypedDict`` per variant (named ``Enum_Variant``),
each with a ``type`` field and, when it carries something, a ``value`` field.
"""

from __future__ import annotations

import typing as t

'''


def fingerprint(text: str) -> str:
    """FNV-1a over the bytes of a text, 64 bits, as 16 hexadecimal digits.

    The Rust side computes the same number (``decker_host::fingerprint``); line ends are
    read as ``\\n`` on both.
    """
    hash_ = 0xCBF29CE484222325
    for byte in text.replace("\r\n", "\n").encode("utf-8"):
        hash_ ^= byte
        hash_ = (hash_ * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{hash_:016x}"


class Writer:
    """Collects the classes and aliases of the module while the schema is walked."""

    def __init__(self) -> None:
        # Each item is the source of one top-level definition.
        self.items: list[str] = []

    def type_of(self, schema: dict[str, Any] | bool, name: str) -> str:
        """The Python type expression for a schema.

        ``name`` is where to put a class that has to be made for an object written in
        place (the value of a variant, say). A schema that is only ``true`` is any JSON.
        """
        if isinstance(schema, bool):
            return "t.Any"
        if "$ref" in schema:
            return '"' + schema["$ref"].rsplit("/", 1)[-1] + '"'
        if "const" in schema:
            return f"t.Literal[{json.dumps(schema['const'])}]"
        if "enum" in schema:
            return "t.Literal[" + ", ".join(json.dumps(one) for one in schema["enum"]) + "]"
        if "oneOf" in schema or "anyOf" in schema:
            return self.union(schema.get("oneOf") or schema["anyOf"], name)
        kind = schema.get("type")
        if isinstance(kind, list):
            options = [self.type_of({**schema, "type": one}, name) for one in kind]
            return union_of(options)
        if kind == "object" or "properties" in schema:
            if "properties" in schema:
                return '"' + self.record(name, schema) + '"'
            extra = schema.get("additionalProperties")
            value = self.type_of(extra, name + "_Value") if isinstance(extra, dict) else "t.Any"
            return f"t.Dict[str, {value}]"
        if kind == "array":
            if "prefixItems" in schema:
                inner = ", ".join(self.type_of(one, name) for one in schema["prefixItems"])
                return f"t.Tuple[{inner}]"
            return f"t.List[{self.type_of(schema.get('items', {}), name)}]"
        return {
            "string": "str",
            "integer": "int",
            "number": "float",
            "boolean": "bool",
            "null": "None",
        }.get(kind or "", "t.Any")

    def union(self, alternatives: list[dict[str, Any]], name: str) -> str:
        """A ``Union`` of alternatives; a tagged enumeration gets a class per variant."""
        tagged = [tag_of(one) for one in alternatives]
        if all(tag is not None for tag in tagged):
            names = []
            for one, tag in zip(alternatives, tagged):
                assert tag is not None
                names.append('"' + self.variant(name, tag, one) + '"')
            return union_of(names)
        if all("const" in one and one.get("type") == "string" for one in alternatives):
            return "t.Literal[" + ", ".join(json.dumps(one["const"]) for one in alternatives) + "]"
        return union_of([self.type_of(one, name + str(index)) for index, one in enumerate(alternatives)])

    def variant(self, enum: str, tag: str, schema: dict[str, Any]) -> str:
        """The class of one variant of a tagged enumeration; gives its name."""
        name = f"{enum}_{tag}"
        fields: dict[str, tuple[str, bool]] = {"type": (f"t.Literal[{json.dumps(tag)}]", True)}
        value = schema["properties"].get("value")
        if value is not None:
            fields["value"] = (self.type_of(value, name + "_Value"), "value" in schema.get("required", []))
        self.emit_record(name, fields)
        return name

    def record(self, name: str, schema: dict[str, Any]) -> str:
        """The class of an object with properties; gives its name."""
        required = set(schema.get("required", []))
        fields = {
            key: (self.type_of(value, f"{name}_{key}"), key in required)
            for key, value in schema["properties"].items()
        }
        self.emit_record(name, fields)
        return name

    def emit_record(self, name: str, fields: dict[str, tuple[str, bool]]) -> None:
        """Writes a ``TypedDict``. Fields that may be missing go in a base class with
        ``total=False`` (``NotRequired`` is not in Python 3.10)."""
        required = {key: kind for key, (kind, needed) in fields.items() if needed}
        optional = {key: kind for key, (kind, needed) in fields.items() if not needed}
        bases = ["t.TypedDict"]
        if optional:
            base = f"_{name}_Optional"
            self.items.append(typed_dict(base, optional, ["t.TypedDict"], total=False))
            bases = [base]
        self.items.append(typed_dict(name, required, bases))


def tag_of(schema: dict[str, Any]) -> str | None:
    """The name of a variant of a tagged enumeration (``{"type": "Name", "value": ...}``)."""
    properties = schema.get("properties", {})
    tag = properties.get("type", {}).get("const")
    if schema.get("type") == "object" and isinstance(tag, str) and set(properties) <= {"type", "value"}:
        return tag
    return None


def union_of(options: list[str]) -> str:
    """A ``Union`` of type expressions, written ``Optional`` when ``None`` is one of them."""
    unique = list(dict.fromkeys(options))
    if "None" in unique:
        unique.remove("None")
        if not unique:
            return "None"
        inner = unique[0] if len(unique) == 1 else "t.Union[" + ", ".join(unique) + "]"
        return f"t.Optional[{inner}]"
    return unique[0] if len(unique) == 1 else "t.Union[" + ", ".join(unique) + "]"


def typed_dict(name: str, fields: dict[str, str], bases: list[str], total: bool = True) -> str:
    """The source of a ``TypedDict``. A key that is not a name (or is a keyword: ``from``)
    needs the functional form."""
    if any(not key.isidentifier() or keyword.iskeyword(key) for key in fields):
        pairs = ", ".join(f"{json.dumps(key)}: {kind}" for key, kind in fields.items())
        extra = "" if total else ", total=False"
        if bases != ["t.TypedDict"]:
            # The functional form takes no base class: spell the fields out with the base's.
            raise ValueError(f"{name}: a keyword field in a class with a base")
        return f"{name} = t.TypedDict({json.dumps(name)}, {{{pairs}}}{extra})\n"
    body = "".join(f"    {key}: {kind}\n" for key, kind in fields.items()) or "    pass\n"
    suffix = "" if total else ", total=False"
    return f"class {name}({', '.join(bases)}{suffix}):\n{body}"


def generate(schema_text: str) -> str:
    """The text of ``types.py`` for a schema."""
    schema = json.loads(schema_text)
    writer = Writer()
    for name, definition in schema["$defs"].items():
        expression = writer.type_of(definition, name)
        # An object or a tagged enumeration was written as classes; the name is then the
        # class, or an alias of the union of the variants. Anything else is an alias.
        if expression == f'"{name}"':
            continue
        writer.items.append(f"{name} = {expression}\n")
    parts = [HEADER, f'SCHEMA_FINGERPRINT = "{fingerprint(schema_text)}"\n"""Fingerprint of ``schema.json``.\n\nThe program says its own in its answer to ``Hello``; if they differ, the package and the\nprogram were not built from the same messages.\n"""\n\n']
    parts.append("\n\n".join(item.rstrip("\n") + "\n" for item in writer.items))
    return "".join(parts)


def main(argv: list[str]) -> int:
    """Writes ``types.py``, or with ``--check`` says whether it is up to date."""
    text = generate(SCHEMA.read_text(encoding="utf-8"))
    if "--check" in argv:
        if TYPES.read_text(encoding="utf-8").replace("\r\n", "\n") != text:
            print("decker/_wire/types.py is out of date: run python3 python/tools/wire.py", file=sys.stderr)
            return 1
        return 0
    TYPES.write_text(text, encoding="utf-8")
    print(TYPES)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
