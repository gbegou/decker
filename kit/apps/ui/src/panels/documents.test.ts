import { expect, test } from "vitest";
import { chapterAddress, isAlone } from "./documents";

test("the page of a chapter keeps the server of the page that opens it, and names the chapter", () => {
  const address = chapterAddress("?serve=4781&open=%2Fthesis.dkw", "/write/", "/Thèse 1&2.dkw/chapters/tank.md");
  const [page, search] = address.split("?");
  const query = new URLSearchParams(search);
  expect([page, query.get("serve"), query.get("open")]).toEqual(["/write/", "4781", "/Thèse 1&2.dkw/chapters/tank.md"]);
  expect(isAlone(`?${search}`)).toBe(true);
  expect(isAlone("?serve=4781&open=%2Fthesis.dkw")).toBe(false);
});
