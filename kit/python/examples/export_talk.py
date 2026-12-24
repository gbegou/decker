"""Write a presentation as a PDF handout and as PowerPoint, and look at its first slide.

    python export_talk.py talk
"""

import sys

import decker

folder = sys.argv[1] if len(sys.argv) > 1 else "talk"

with decker.open(folder) as talk:
    print(f"{talk.slide_count} slide(s)")
    talk.export_pdf("talk-handout.pdf", of="handout")
    for problem in talk.export_pptx("talk.pptx"):
        print(problem)
    talk.slide_png(0, dpi=96, path="slide-1.png")
