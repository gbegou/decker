// The settings in the command search: each found by its name, and after the commands that the word means first.

import { expect, test } from "vitest";
import { matching, type Place } from "../commands/search";
import { LAYOUT } from "./fields";
import { settingPlaces, whereIs } from "./settings";

const places = settingPlaces(() => {});

test("every setting is found by its whole name, and says the group it is in", () => {
  for (const place of places) {
    expect(matching(places, place.name).map((one) => one.name), place.name).toContain(place.name);
    expect(place.note, place.name).not.toBe("");
  }
  const names = places.map((place) => place.name);
  for (const typed of ["title page", "chapter headings", "section number format", "first letter", "plural", "PDF links", "base layout"]) {
    expect(names.some((name) => name.toLowerCase().includes(typed.toLowerCase())), typed).toBe(true);
  }
});

test("each field of the panel has its group, and one that only a kind has its kind", () => {
  for (const group of LAYOUT) for (const field of group.fields) expect(whereIs(field.path).group, field.path).toBe(group.title);
  expect(whereIs("captions.kinds.figure.plural_name")).toEqual({ group: "layout.captions", kind: "figure" });
  expect(whereIs("Title")).toEqual({ group: null, kind: null });
});

test("a command that has the word comes before the settings", () => {
  const command: Place = { key: "export", name: "Export as PDF…", go: () => {} };
  const found = matching([...places, command], "pdf");
  expect(found[0]?.name).toBe("Export as PDF…");
  expect(found.length).toBeGreaterThan(1);
});
