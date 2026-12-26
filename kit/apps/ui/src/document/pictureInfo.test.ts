import { expect, test } from "vitest";
import { changeOf, infoOf } from "./pictureInfo";
import { textOf } from "./plain";

test("a picture nothing is known of has empty fields, and one field is sent alone", () => {
  const tank = { file: "tank.png", caption: textOf("A tank."), credit: { author: "Ana", license: "", link: "" } };
  expect(infoOf([tank], "tank.png")).toBe(tank);
  expect(infoOf(null, "wave.png")).toEqual({ file: "wave.png", caption: [], credit: { author: "", license: "", link: "" } });
  expect(changeOf("tank.png", { license: "CC0" })).toEqual({ file: "tank.png", caption: null, author: null, license: "CC0", link: null });
});
