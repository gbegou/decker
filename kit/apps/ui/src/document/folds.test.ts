import { expect, test } from "vitest";
import { LAYOUT } from "./fields";
import { differs, openGroups, setGroup } from "./folds";

/** A storage as the browser's, with something in it already or not. */
function storage(kept: Record<string, string> = {}) {
  return { getItem: (name: string) => kept[name] ?? null, setItem: (name: string, value: string) => void (kept[name] = value) };
}

test("the page and the text are open at first, then those the person left open", () => {
  const place = storage();
  expect(openGroups(place)).toEqual(["layout.page", "layout.text"]);
  setGroup(place, "layout.headings", true);
  setGroup(place, "layout.page", false);
  expect(openGroups(place)).toEqual(["layout.text", "layout.headings"]);
  setGroup(place, "layout.text", false);
  setGroup(place, "layout.headings", false);
  expect(openGroups(place)).toEqual([]);
  expect(openGroups(storage({ "decker.layoutGroups": "not a list" }))).toEqual(["layout.page", "layout.text"]);
});

test("a group differs from the template by a field that shows, not by one that does nothing", () => {
  const group = (title: string) => LAYOUT.find((group) => group.title === title)!;
  const usual = { page: { two_sided: true }, running: { left_header: { left: "{chapter}", center: "", right: "" } } };
  const changed = { page: { two_sided: true }, running: { left_header: { left: "Draft", center: "", right: "" } } };
  expect(differs(group("layout.leftPages"), usual, usual)).toBe(false);
  expect(differs(group("layout.leftPages"), changed, usual)).toBe(true);
  expect(differs(group("layout.leftPages"), { ...changed, page: { two_sided: false } }, usual)).toBe(false);
});
