import { expect, test } from "vitest";
import type { Figure } from "../wire/Figure";
import { changeOf, followCaption, infoOf, libraryOffer, offered, offerWords, showCaption, withChange } from "./pictureInfo";
import { textOf } from "./plain";

test("a picture nothing is known of has empty fields, and one field is sent alone", () => {
  const tank = { file: "tank.png", caption: textOf("A tank."), credit: { author: "Ana", license: "", link: "" } };
  expect(infoOf([tank], "tank.png")).toBe(tank);
  expect(infoOf(null, "wave.png")).toEqual({ file: "wave.png", caption: [], credit: { author: "", license: "", link: "" } });
  expect(changeOf("tank.png", { license: "CC0" })).toEqual({ file: "tank.png", caption: null, author: null, license: "CC0", link: null, printed: null });
});

/** A figure of files, each with a caption, and one under them all. */
function figureOf(caption: string, ...panels: [string, string][]): Figure {
  const pictures = panels.map(([source, words]) => ({ source, caption: textOf(words) }) as Figure["pictures"][number]);
  return { pictures, caption: textOf(caption), width: null };
}
const tank = { file: "tank.png", caption: textOf("A tank."), credit: { author: "Ana", license: "", link: "" } };

test("the words of a figure follow the caption of the picture while they are the same", () => {
  const change = changeOf("tank.png", { caption: textOf("The big tank.") });
  const [same, own, panels] = [
    figureOf("A tank.", ["tank.png", ""]),
    figureOf("The tank of 1932.", ["tank.png", ""]),
    figureOf("A tank.", ["wave.png", "A tank."], ["tank.png", "A tank."]),
  ];
  for (const figure of [same, own, panels]) followCaption(figure, [tank], change);
  expect(same.caption).toEqual(textOf("The big tank."));
  expect(own.caption).toEqual(textOf("The tank of 1932."));
  expect(panels).toEqual(figureOf("A tank.", ["wave.png", "A tank."], ["tank.png", "The big tank."]));
  followCaption(same, [tank], changeOf("tank.png", { license: "CC0" }));
  expect(same.caption).toEqual(textOf("The big tank."));
  // Typed under the picture, and known there alone: one that is taken from the library takes its place.
  const taken = { caption: textOf("The long tank."), printed: textOf("The tank of 1932.") };
  followCaption(own, [], changeOf("tank.png", taken));
  expect(own.caption).toEqual(textOf("The long tank."));
});

test("a caption shown is that of the picture, and words of the figure's own stay", () => {
  const figure = figureOf("", ["tank.png", ""]);
  showCaption(figure, [tank], 0, true);
  expect(figure.caption).toEqual(tank.caption);
  showCaption(figure, [{ ...tank, caption: textOf("Another.") }], 0, true);
  expect(figure.caption).toEqual(tank.caption);
  showCaption(figure, [tank], 0, false);
  expect(figure.caption).toEqual([]);
});

test("what is known of a picture keeps the fields a change does not name", () => {
  expect(withChange([tank], changeOf("tank.png", { license: "CC0" }))).toEqual([
    { ...tank, credit: { author: "Ana", license: "CC0", link: "" } },
  ]);
  expect(withChange([], changeOf("wave.png", { link: "x" }))).toHaveLength(1);
});

test("what the file of a picture says is offered for the fields that are empty only", () => {
  const known = infoOf(null, "tank.png");
  const said = { file: "tank.png", caption: textOf("A tank."), credit: { author: "Ana", license: "CC0", link: "" } };
  const offer = offered(known, said);
  expect(offer).toEqual({ caption: said.caption, author: "Ana", license: "CC0" });
  expect(offerWords(offer!)).toBe("A tank. · Ana · CC0");
  expect(offered({ ...said, credit: { ...said.credit, author: "Ben" } }, said)).toBeNull();
  expect(offered({ ...said, caption: [] }, said)).toEqual({ caption: said.caption });
  expect(offered(known, null)).toBeNull();
});

test("only what the library says otherwise is offered, and nothing when both agree", () => {
  const says = (caption: string, author: string) => ({ file: "tank.png", differs: { file: "tank.png", caption: caption === "" ? [] : textOf(caption), credit: { author, license: "", link: "" } } });
  expect(libraryOffer(null)).toBeNull();
  expect(libraryOffer(says("", ""))).toBeNull();
  const offer = libraryOffer(says("The long tank", ""));
  expect(offer && Object.keys(offer)).toEqual(["caption"]);
  expect(offerWords(libraryOffer(says("The long tank", "Ana")) ?? {})).toBe("The long tank · Ana");
});
