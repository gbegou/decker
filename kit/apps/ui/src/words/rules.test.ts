import { expect, test } from "vitest";
import { command, error, heading, hint, label, option, status, type Text } from "./kinds";
import { rules, violations, type Rule } from "./rules";

/** The rules a text breaks. */
const broken = (text: Text): Rule[] => violations({ text }).map(({ rule }) => rule);

test("the texts wording.md gives as good are good", () => {
  const good = [
    label("Text color"),
    label("Corner radius (%)"),
    heading("Layouts and themes"),
    command("Delete row"),
    command("Save as PDF…"),
    command("Present with decker Talk"),
    hint("Describe the picture for people who cannot see it."),
    status("Exported to {path}"),
    status("{count} {count|slide|slides} added"),
    error("Could not save paper.dkw: the file is open in another program. Close it there, then save again."),
    option("(Author 2020)"),
  ];
  for (const text of good) expect(broken(text), text.text).toEqual([]);
});

test("each rule finds what it is for", () => {
  const bad: [Rule, Text][] = [
    ["article", label("Color of the text")],
    ["article", command("Remove the row")],
    ["pronoun", label("Width of its column")],
    ["pronoun", option("A color of its own")],
    ["stop", command("Add a hexagon to the slide.")],
    ["stop", status("Sent.")],
    ["colon", label("Use Python:")],
    ["length", label("Space between table cells")],
    ["button", command("Yes, this time")],
    ["spelling", hint("Choose a colour.")],
    ["entry", command("New work…")],
    ["reference", label("Reference")],
    ["capitals", command("Save As")],
    ["dots", command("Open...")],
    ["sentence", hint("Front to back")],
  ];
  for (const [rule, text] of bad) expect(broken(text), text.text).toContain(rule);
});

test("holes, brackets and units do not count in the length", () => {
  expect(broken(label("Space between table cells (pt)"))).toContain("length");
  expect(broken(label("Column width (% of table)"))).toEqual([]);
  expect(broken(command("Insert {count} {count|slide|slides}"))).toEqual([]);
});
