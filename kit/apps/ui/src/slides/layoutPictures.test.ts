import { expect, test, vi } from "vitest";
import type { Backend } from "../backend/backend";
import type { Presentation } from "../wire/Presentation";
import { LayoutPictures } from "./layoutPictures.svelte";

/** A presentation whose layout has a name, and whose slide says something. */
const model = (layout: string, slide: string) =>
  ({ layouts: [{ name: layout }], themes: [], settings: {}, meta: { title: [] }, slides: [{ name: slide }] }) as unknown as Presentation;

test("the pictures are asked for once, and again only when a layout changed", async () => {
  vi.useFakeTimers();
  const call = vi.fn(async () => ({ type: "LayoutPictures", value: [{ name: "One", page: null }] }));
  const pictures = new LayoutPictures({ call } as unknown as Backend, 1);
  pictures.look(model("One", "a"));
  await vi.runAllTimersAsync();
  pictures.look(model("One", "typed"));
  await vi.runAllTimersAsync();
  expect(call).toHaveBeenCalledTimes(1);
  // Three changes in a row, as a drag makes: one picture, of the last.
  for (const name of ["Two", "Three", "Four"]) pictures.look(model(name, "typed"));
  await vi.runAllTimersAsync();
  expect(call).toHaveBeenCalledTimes(2);
  expect(pictures.address("One")).toBe(null);
  vi.useRealTimers();
});
