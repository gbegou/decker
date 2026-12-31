"""A report from a table of data: make a document, write the runs into a table, save it and
typeset it as a PDF.

    python tank_report.py          # reads runs.csv, writes the folder tank-report and tank-report.pdf
"""

import csv
from pathlib import Path

import decker_kit as decker

here = Path(__file__).resolve().parent
rows = list(csv.DictReader(open(here / "runs.csv")))

with decker.create("tank-report", title="Tank runs, March") as doc:
    doc.append_markdown(
        "# Results\n\n"
        f"We ran the tank {len(rows)} times. @tbl:runs lists the runs."
    )
    doc.append_table(
        [["Run", "Speed (m/s)", "Re"]]
        + [[r["run"], f"{float(r['speed']):.2f}", r["re"]] for r in rows],
        header_rows=1,
        caption="The runs.",
        label="tbl:runs",
        align=["left", "right", "right"],
    )
    doc.save()
    doc.export_pdf("tank-report.pdf")  # waits for the pages first
    for problem in doc.diagnostics():
        print(problem)  # for example: "warning: ..."
    print(f"{doc.page_count} page(s) written to tank-report.pdf")
