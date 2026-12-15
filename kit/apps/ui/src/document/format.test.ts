import { expect, test } from "vitest";
import type { CharStyle } from "../wire/CharStyle";
import { addressOf, HIGHLIGHT, highlightChange, openable, scriptChange } from "./format";

const plain: CharStyle = {
  bold: false,
  italic: false,
  underline: false,
  strike: false,
  small_caps: false,
  code: false,
  script: "Normal",
  color: null,
  highlight: null,
  named: null,
  link: null,
  language: null,
};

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

test("raising raised text makes it plain, and highlighting a highlight takes it away", () => {
  expect(scriptChange(plain, "Superscript")).toEqual({ type: "Script", value: "Superscript" });
  expect(scriptChange({ ...plain, script: "Superscript" }, "Superscript")).toEqual({ type: "Script", value: "Normal" });
  expect(scriptChange({ ...plain, script: "Subscript" }, "Superscript")).toEqual({ type: "Script", value: "Superscript" });
  expect(highlightChange(plain)).toEqual({ type: "Highlight", value: HIGHLIGHT });
  expect(highlightChange({ ...plain, highlight: HIGHLIGHT })).toEqual({ type: "Highlight", value: null });
});
