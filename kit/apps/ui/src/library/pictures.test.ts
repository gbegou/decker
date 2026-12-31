import { expect, test } from "vitest";
import type { PictureRow } from "../wire/PictureRow";
import { listedPictures } from "./pictures";

const picture = (file: string, given: Partial<PictureRow>): PictureRow => ({ file, caption: "", credit: "", license: "", link: "", alt: "", keywords: [], missing: false, ...given });
const ALL = [picture("tank.png", { caption: "The wave tank", credit: "Ana Le Gall", keywords: ["Tank"] }), picture("sea.png", { caption: "Écume", keywords: ["sea", "tank"] })];
const files = (query: string, wanted: string[] = []): string[] => listedPictures(ALL, query, wanted).map((one) => one.file);

test("every word is looked for, in all that is known, without capitals or accents", () => {
  expect(files("")).toEqual(["tank.png", "sea.png"]);
  expect(files("wave gall")).toEqual(["tank.png"]);
  expect(files("ecume")).toEqual(["sea.png"]);
  expect(files("wave ecume")).toEqual([]);
});

test("the keywords chosen narrow the list", () => {
  expect(files("", ["tank"])).toEqual(["tank.png", "sea.png"]);
  expect(files("", ["tank", "sea"])).toEqual(["sea.png"]);
});
