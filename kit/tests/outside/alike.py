#!/usr/bin/env python3
"""Compares what a reader sees in decker's PDF with the same document exported to LaTeX and to Word.

    alike.py DECKER.pdf LATEX.pdf PAPER.docx

An export differs from the PDF only where the other format forces it. This looks at what once differed for no such
reason: the commas of the affiliations, the words of the cross-references, the paragraph after a formula, and in Word
the citations and the list of references. The style of the references in LaTeX is that of the journal's class.
"""

import re
import subprocess
import sys
import zipfile
from xml.etree import ElementTree

W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"

# What all three print.
EVERYWHERE = [
    "Laboratory of Waves, Harbour Street, Brest, France",
    "Institute of Tides, Roscoff, France",
    "We use Equation (1) in Section 1 and Section 1.1, with the detail in Appendix A.",
    # The small word stays before the family name.
    "van Dijk [6] wrote of locks.",
]

# What the entries of a thesis and of a later edition hold, whatever the style writes around it.
IN_THE_LIST = [r"T\. Lind, Beds of sand, .*University of Nowhere", r"R\. Sorrel, Heat, 2nd ed", r"P\. van Dijk, Locks and weirs, 3rd ed"]


def pages(pdf: str, *options: str) -> str:
    """The text of a PDF."""
    done = subprocess.run(["pdftotext", *options, pdf, "-"], check=True, capture_output=True, text=True)
    return done.stdout


def plain(text: str) -> str:
    """A text on one line: without the hyphens at the ends of lines, nor the ligatures."""
    for letters, sign in {"fi": "\ufb01", "fl": "\ufb02", "ff": "\ufb00", " ": "\u00a0"}.items():
        text = text.replace(sign, letters)
    return " ".join(re.sub(r"(?<=[a-z])[-\u00ad]\n(?=[a-z])", "", text).split())


def signs(text: str) -> str:
    """A text without its spaces and hyphens, which each program puts its own way at the end of a line."""
    return re.sub(r"[\s\u00ad\u2010\u2011-]", "", text)


def lefts(pdf: str) -> dict[str, float]:
    """Where the first line of each block that starts with a given word begins, in points."""
    found = {}
    for left, word in re.findall(r'<word xMin="([\d.]+)"[^>]*>([^<]*)</word>', pages(pdf, "-bbox")):
        if word in ("Opening", "Second", "Following"):
            found[word] = float(left)
    return found


def paragraphs(docx: str) -> list[str]:
    """The paragraphs of a Word file, as text."""
    with zipfile.ZipFile(docx) as package:
        tree = ElementTree.fromstring(package.read("word/document.xml"))
    texts = {W + "t": lambda node: node.text or "", W + "tab": lambda _: " "}
    return ["".join(texts[node.tag](node) for node in one.iter() if node.tag in texts) for one in tree.iter(W + "p")]


def main() -> int:
    """Says what differs."""
    own, latex, docx = sys.argv[1:4]
    word = paragraphs(docx)
    read = {"the PDF": plain(pages(own)), "LaTeX": plain(pages(latex)), "Word": plain("\n".join(word))}
    wrong = [f"{where} does not print: {words}" for words in EVERYWHERE for where, text in read.items() if words not in text]

    for entry in IN_THE_LIST:
        wrong += [f"{where} does not list: {entry}" for where, text in read.items() if not re.search(entry, text, re.IGNORECASE)]

    # Where the paragraphs start, after a heading, another and a formula: the class of the journal says.
    ours, theirs = lefts(own), lefts(latex)
    if len(ours) != 3 or any(abs(ours[word] - theirs.get(word, 0)) > 0.5 for word in ours):
        wrong.append(f"the first lines are pushed in otherwise in LaTeX, {theirs}, than in the PDF, {ours}")
    if ours.get("Second", 0) - ours.get("Following", 0) < 5:
        wrong.append(f"the text after a formula is pushed in: {ours}")

    # The words around the citations, then the list.
    sentence = re.search(r"As shown before.*?wrote of locks\.", read["the PDF"])
    if not sentence or signs(sentence.group()) not in signs(read["Word"]):
        wrong.append(f"Word cites otherwise than the PDF: {sentence and sentence.group()}")
    entries = [one for one in word if re.match(r"\[\d+\]", one)]
    if len(entries) != 6:
        wrong.append(f"Word lists {len(entries)} references, not 6")
    wrong += [f"the PDF does not list, as Word does: {one}" for one in entries if signs(one) not in signs(read["the PDF"])]

    print("\n".join(wrong))
    return 1 if wrong else 0


sys.exit(main())
