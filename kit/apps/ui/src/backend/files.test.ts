import { describe, expect, it } from "vitest";
import { DOCUMENT_FILE, endingOf, exportFilter, fileNameOf, importedName, PRESENTATION_FILE, withExtension } from "./files";

describe("the ending of a file the person named", () => {
  it("is added when none was typed, and left alone when it is there", () => {
    expect(withExtension("/home/ana/Thèse", "dkw")).toBe("/home/ana/Thèse.dkw");
    expect(withExtension("C:\\Documents\\Ma thèse", "dkw")).toBe("C:\\Documents\\Ma thèse.dkw");
    expect(withExtension("/home/ana/Thèse.dkw", "dkw")).toBe("/home/ana/Thèse.dkw");
    expect(withExtension("/home/ana/Thèse.DKW", "dkw")).toBe("/home/ana/Thèse.DKW");
  });

  it("is added after something that looks like an ending but is not the right one", () => {
    expect(withExtension("version 1.2", "dkw")).toBe("version 1.2.dkw");
    expect(withExtension("talk.dkw", "dks")).toBe("talk.dkw.dks");
  });

  it("is not in the name proposed for what is made from a file", () => {
    expect(importedName("/home/ana/tides 1.2.docx")).toBe("tides 1.2");
    expect(importedName("C:\\Talks\\bores.pptx")).toBe("bores");
    expect(fileNameOf("Report: short/long")).toBe("Report- short-long");
  });

  it("is proposed with the kind's own name", () => {
    expect(DOCUMENT_FILE.proposed).toBe("Untitled.dkw");
    expect(PRESENTATION_FILE.proposed).toBe("Untitled.dks");
  });
});

describe("the boxes that ask for an export", () => {
  it("get the filter of the proposed name's ending", () => {
    expect(exportFilter("Thèse.pdf")).toEqual({ filters: [{ name: "PDF (*.pdf)", extensions: ["pdf"] }], extension: "pdf" });
    expect(exportFilter("deck.pptx").extension).toBe("pptx");
    expect(exportFilter("Rapport.DOCX").extension).toBe("docx");
  });

  it("have none for a folder, even when its name has a dot", () => {
    expect(exportFilter("Thèse v1.2-latex")).toEqual({ filters: [] });
    expect(endingOf("/a.b/c-typst", ["pdf"])).toBeUndefined();
  });
});
