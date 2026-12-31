import { expect, test } from "vitest";
import { kindOf, nameOf, newPath } from "./kinds";

test("a file says by its name what it holds", () => {
  expect(kindOf("/a/library.bib")).toBe("Bibliography");
  expect(kindOf("/a/Symbols.TOML")).toBe("Notations");
  expect(kindOf("C:\\Ana\\Pictures\\pictures.toml")).toBe("Pictures");
});

test("a new library of pictures is a folder with its file in it", () => {
  expect(newPath("Pictures", "/a/Lab")).toBe("/a/Lab/pictures.toml");
  expect(newPath("Pictures", "/a/Lab.toml")).toBe("/a/Lab/pictures.toml");
  expect(newPath("Pictures", "C:\\a\\Lab")).toBe("C:\\a\\Lab\\pictures.toml");
  expect(newPath("Pictures", "/a/Lab/pictures.toml")).toBe("/a/Lab/pictures.toml");
  expect(newPath("Bibliography", "/a/mine")).toBe("/a/mine.bib");
  expect(newPath("Notations", "/a/mine.TOML")).toBe("/a/mine.TOML");
});

test("a library of pictures has the name of its folder", () => {
  expect(nameOf("Pictures", "/a/Lab/pictures.toml")).toBe("Lab");
  expect(nameOf("Bibliography", "/a/Lab/all.bib")).toBe("all.bib");
});
