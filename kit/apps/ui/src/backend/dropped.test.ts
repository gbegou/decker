import { expect, test } from "vitest";
import { refuseStrayDrops } from "./dropped";

/** Something dragged over a page that `takes` it or not; gives the event once the page has seen it. */
function dragged(kind: string, types: string[], takes = false): Event {
  const page = new EventTarget();
  if (takes) page.addEventListener(kind, (event) => event.preventDefault());
  refuseStrayDrops(page as Window);
  const event = Object.assign(new Event(kind, { cancelable: true }), { dataTransfer: { types, dropEffect: "copy" } });
  page.dispatchEvent(event);
  return event;
}

test("a file that nothing takes is not opened in the place of the app", () => {
  for (const type of ["Files", "text/uri-list"]) {
    expect(dragged("dragover", [type])).toMatchObject({ defaultPrevented: true, dataTransfer: { dropEffect: "none" } });
    expect(dragged("drop", [type]).defaultPrevented).toBe(true);
  }
});

test("a file that a page takes is left to it, and so are words dragged into a field", () => {
  expect(dragged("dragover", ["Files"], true)).toMatchObject({ dataTransfer: { dropEffect: "copy" } });
  expect(dragged("drop", ["text/plain"]).defaultPrevented).toBe(false);
});
