import { expect, test } from "vitest";
import { addressOf, openable } from "./format";

test("a typed address becomes a web or mail address, and an empty one none", () => {
  expect(addressOf(" example.org ")).toBe("https://example.org");
  expect(addressOf("www.a.org/page")).toBe("https://www.a.org/page");
  expect(addressOf("ana@a.org")).toBe("mailto:ana@a.org");
  expect(addressOf("https://typst.app")).toBe("https://typst.app");
  expect(addressOf("doi:10.1017/jfm")).toBe("doi:10.1017/jfm");
  expect(addressOf("")).toBeNull();
});

test("only web, mail and DOI addresses are opened", () => {
  expect(openable("https://typst.app")).toBe("https://typst.app");
  expect(openable("mailto:ana@a.org")).toBe("mailto:ana@a.org");
  expect(openable("doi:10.1/x")).toBe("https://doi.org/10.1/x");
  expect(openable("file:///etc/passwd")).toBeNull();
  expect(openable("javascript:alert(1)")).toBeNull();
});
