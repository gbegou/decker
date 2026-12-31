"""A lint: find the figures nobody refers to, and leave a comment on each.

    python lint_figures.py tank-report
"""

import sys

import decker_kit as decker

folder = sys.argv[1] if len(sys.argv) > 1 else "tank-report"

with decker.open(folder) as doc:
    used = {ref.label for ref in doc.references()}
    for fig in doc.figures():
        if fig.label and fig.label not in used:
            print(f"{fig.label}: never referred to")
            doc.add_comment(fig, "This figure is never referred to.")
    doc.save()
