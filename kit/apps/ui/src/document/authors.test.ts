import { expect, test } from "vitest";
import type { Metadata } from "../wire/Metadata";
import { institutionsOf, setInstitutions } from "./authors";

/** A title block with two authors of one laboratory. */
function sample(): Metadata {
  const author = (name: string) => ({ name, affiliations: [0], email: "", orcid: "", corresponding: false });
  return { affiliations: ["Dept of Physics, Brest"], authors: [author("Ana"), author("Ben")] } as unknown as Metadata;
}

test("institutions are typed with semicolons and shared between authors", () => {
  const meta = sample();
  setInstitutions(meta, 1, "Ifremer; Dept of Physics, Brest;");
  expect(meta.affiliations).toEqual(["Dept of Physics, Brest", "Ifremer"]);
  expect(meta.authors.map((author) => author.affiliations)).toEqual([[0], [1, 0]]);
  expect(institutionsOf(meta, 1)).toBe("Ifremer; Dept of Physics, Brest");
});

test("an institution nobody has any more is taken out, and the ranks follow", () => {
  const meta = sample();
  setInstitutions(meta, 1, "Ifremer");
  setInstitutions(meta, 0, "");
  expect(meta.affiliations).toEqual(["Ifremer"]);
  expect(meta.authors.map((author) => author.affiliations)).toEqual([[], [0]]);
});
