import { describe, expect, it } from "vitest";
import { toldApart } from "./places";

/** An open document at a path, named as its folder. */
const at = (place: string) => ({ place, name: place.split(/[\\/]/).at(-1) ?? "", kind: "Document" as const });
const names = (...paths: string[]): string[] => toldApart(paths.map(at)).map((one) => one.name);

describe("the names of open documents", () => {
  it("stay as they are when each has its own", () => {
    expect(names("/home/ana/bores", "/home/ana/tides")).toEqual(["bores", "tides"]);
  });
  it("say the folder when two have the same", () => {
    expect(names("/home/ana/thesis/paper", "/home/ana/drafts/paper", "/home/ana/talk")).toEqual(["paper (thesis)", "paper (drafts)", "talk"]);
    expect(names("C:\\work\\one\\text\\paper", "C:\\work\\two\\text\\paper")).toEqual(["paper (one)", "paper (two)"]);
  });
  it("are told apart from the others that are open, too", () => {
    expect(toldApart([at("/a/one/paper")], [at("/a/one/paper"), at("/a/two/paper")]).map((one) => one.name)).toEqual(["paper (one)"]);
  });
  it("say the whole path when one folder is in the other", () => {
    expect(names("/paper", "/paper/x/paper")).toEqual(["paper (/paper)", "paper (x)"]);
  });
});
