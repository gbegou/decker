import { expect, it, vi } from "vitest";
import type { Offer } from "../wire/Offer";
import { Naming } from "./naming.svelte";

const offer = (insert: string): Offer => ({ kind: "Entry", candidate: { insert, label: insert, detail: "" }, summary: "" });

/** Waits for the answers already given to be handled. */
const settled = () => new Promise((resolve) => setTimeout(resolve));

it("offers what fits after an @, and puts the offer chosen in its place", async () => {
  const put = vi.fn();
  const naming = new Naming(async (typed) => ["knuth1984", "knopp2001"].filter((key) => key.startsWith(typed)).map(offer), put, vi.fn());
  naming.typed("a");
  expect(naming.pending).toBeNull();
  naming.typed("@");
  naming.typed("k");
  await settled();
  expect(naming.offers).toHaveLength(2);
  expect(naming.key("ArrowDown")).toBe(true);
  expect(naming.key("Enter")).toBe(true);
  expect(put).toHaveBeenCalledWith(2, offer("knopp2001"));
  expect(naming.pending).toBeNull();
});

it("says when nothing has the name being typed, and stops with the name", async () => {
  const naming = new Naming(async () => [], vi.fn(), vi.fn());
  naming.typed("@");
  await settled();
  expect(naming.nothing).toBe(true);
  naming.typed("x");
  await settled();
  expect(naming.nothing).toBe(true);
  expect(naming.key("Enter")).toBe(false);
  naming.typed(" ");
  expect(naming.nothing).toBe(false);
});

it("takes away the @ a command typed when nothing is chosen, and leaves the one of the person", () => {
  const erase = vi.fn();
  const naming = new Naming(async () => [], vi.fn(), erase);
  naming.typed("@");
  expect(naming.key("Escape")).toBe(true);
  expect(erase).not.toHaveBeenCalled();
  naming.begin();
  naming.typed("ro");
  expect(naming.key("Escape")).toBe(true);
  expect(erase).toHaveBeenCalledExactlyOnceWith(3);
  naming.begin();
  naming.forget();
  expect(erase).toHaveBeenCalledOnce();
});
