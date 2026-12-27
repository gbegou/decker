"""Checks that pandoc reads the lists of `lists.txt` as decker does.

    python3 lists.py            (needs `pandoc`)

decker's side is the test `lists.rs` of `decker-doc` on the same file. A document of decker is flat, and
pandoc's is a tree: here the tree is written as the flat list that decker makes of it.
"""

import json
import subprocess
import sys
from pathlib import Path


def words(inlines):
    """The words of a text."""
    said = []
    for one in inlines:
        kind, content = one["t"], one.get("c")
        if kind == "Str":
            said.append(content)
        elif kind in ("Space", "SoftBreak"):
            said.append(" ")
        elif kind == "Math":
            said.append(content[1].strip())
        else:
            raise ValueError(f"a text with a {kind}")
    return "".join(said).strip()


def pieces(inlines):
    """A paragraph as decker has it: a displayed formula is a block, not a part of the text."""
    text = []
    for one in inlines:
        if one["t"] == "Math" and one["c"][0]["t"] == "DisplayMath":
            yield words(text)
            yield words([one])
            text = []
        else:
            text.append(one)
    yield words(text)


def items(content, level, first):
    """The lines of a list."""
    for rank, blocks in enumerate(content):
        sign = "-" if first is None else f"{first + rank}."
        said = [piece for block in blocks[:1] if block["t"] in ("Plain", "Para") for piece in pieces(block["c"]) if piece]
        yield f"{level} {sign} {said[0] if said else ''}".rstrip()
        yield from (f"{level} + {piece}" for piece in said[1:])
        yield from lines(blocks[1:] if said else blocks, level)


def lines(blocks, level=None):
    """A line for each block; `level` is that of the item they are under."""
    before = "" if level is None else f"{level} + "
    for block in blocks:
        kind, content = block["t"], block.get("c")
        if kind == "BulletList":
            yield from items(content, 0 if level is None else level + 1, None)
        elif kind == "OrderedList":
            yield from items(content[1], 0 if level is None else level + 1, content[0][0])
        elif kind in ("Plain", "Para"):
            yield from (before + piece for piece in pieces(content) if piece)
        elif kind == "Header":
            yield before + words(content[2])
        elif kind == "CodeBlock":
            yield before + "code " + content[1].replace("\n", "/")
        elif kind == "BlockQuote":
            yield before + "quotation"
        elif kind == "Table":
            yield before + "table"
        else:
            raise ValueError(f"a block that is a {kind}")


def main():
    """Runs the cases. Gives how many differ."""
    wrong = 0
    cases = Path(__file__).with_name("lists.txt").read_text(encoding="utf-8").split("\n=== ")[1:]
    for case in cases:
        name, _, rest = case.partition("\n")
        source, _, expected = rest.partition("\n---\n")
        read = subprocess.run(["pandoc", "-f", "markdown", "-t", "json"], input=source, text=True, capture_output=True, check=True)
        found = list(lines(json.loads(read.stdout)["blocks"]))
        if found != expected.strip().split("\n"):
            wrong += 1
            print(f"{name}: pandoc reads\n" + "\n".join(found))
    print(f"{len(cases)} lists, {wrong} read otherwise by pandoc")
    return wrong


if __name__ == "__main__":
    sys.exit(1 if main() else 0)
