import { expect, test } from "vitest";
import type { Backend } from "../backend/backend";
import { author, forget, knownAuthor, nameOf, recent, remember, setAuthor, type Storage } from "./settings";

/** A storage that lives for one test. */
function storage(): Storage {
  const kept = new Map<string, string>();
  return { getItem: (name) => kept.get(name) ?? null, setItem: (name, value) => void kept.set(name, value) };
}

test("the name of the person is kept without the spaces around it", () => {
  const kept = storage();
  expect(author(kept)).toBe("");
  setAuthor(kept, "  Ana Diaz ");
  expect(author(kept)).toBe("Ana Diaz");
});

test("the name given in another app is known, and one only this app has is given to the others", async () => {
  let signer: string | null = null;
  const backend = {
    call: async (call: { value: { type: string; value?: { name: string } } }) => {
      if (call.value.type === "SetSigner") signer = call.value.value!.name;
      return { type: "Manager", value: { type: "Options", value: { signer } } };
    },
  } as unknown as Backend;
  const [write, stage] = [storage(), storage()];
  setAuthor(write, "Ana Diaz");
  expect(await knownAuthor(backend, write)).toBe("Ana Diaz");
  expect(await knownAuthor(backend, stage)).toBe("Ana Diaz");
  expect(author(stage)).toBe("Ana Diaz");
  // Taken away in one, it does not come back from the other.
  signer = "";
  expect(await knownAuthor(backend, write)).toBe("");
  const broken = { call: () => Promise.reject(new Error("no")) } as unknown as Backend;
  setAuthor(write, "Bo");
  expect(await knownAuthor(broken, write)).toBe("Bo");
});

test("a name typed before the settings have answered is kept", async () => {
  for (const signer of [null, "Ana Diaz"]) {
    const kept = storage();
    const backend = {
      call: async () => {
        setAuthor(kept, "Ben");
        return { type: "Manager", value: { type: "Options", value: { signer } } };
      },
    } as unknown as Backend;
    expect(await knownAuthor(backend, kept)).toBe("Ben");
    expect(author(kept)).toBe("Ben");
  }
});

test("the document opened last comes first, once, and only a few are kept", () => {
  const kept = storage();
  for (let number = 1; number <= 10; number++) remember(kept, `/papers/${number}`);
  remember(kept, "/papers/5");
  const paths = recent(kept);
  expect(paths.slice(0, 3)).toEqual(["/papers/5", "/papers/10", "/papers/9"]);
  expect(paths).toHaveLength(8);
  forget(kept, "/papers/10", "/papers/10 is already open in another decker window. Close it there, then try again.");
  expect(recent(kept)[1]).toBe("/papers/10");
  forget(kept, "/papers/10");
  expect(recent(kept)[1]).toBe("/papers/9");
});

test("something else than a list in the storage is nothing remembered", () => {
  const kept = storage();
  kept.setItem("decker.recent", "{oops");
  expect(recent(kept)).toEqual([]);
  kept.setItem("decker.recent", '{"a": 1}');
  expect(recent(kept)).toEqual([]);
});

test("a document is named after its folder, on every system", () => {
  expect(nameOf("/home/ana/papers/tank")).toBe("tank");
  expect(nameOf("/home/ana/papers/tank/document.md")).toBe("tank");
  expect(nameOf("C:\\Users\\Ana\\tank\\")).toBe("tank");
  expect(nameOf("/home/ana/talks/tides/presentation.toml")).toBe("tides");
  expect(nameOf("/home/ana/thesis/chapters/tank.md")).toBe("tank.md");
});

test("a document kept as one file is named without its ending", () => {
  expect(nameOf("/home/ana/papers/Thèse de maîtrise.dkw")).toBe("Thèse de maîtrise");
  expect(nameOf("C:\\Users\\Ana\\Conférence.DKS")).toBe("Conférence");
});
