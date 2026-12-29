import { expect, test } from "vitest";
import { contentsNow } from "./clipboard";

/** An item of the clipboard with a text, which the browser gives or refuses. */
const item = (text: string | null) =>
  ({
    types: ["text/plain"],
    getType: () => (text === null ? Promise.reject(new Error("Clipboard data has changed")) : Promise.resolve(new Blob([text]))),
  }) as unknown as ClipboardItem;

test("a clipboard that changes while it is read is read again, and given up when it goes on", async () => {
  const answers = [[item(null)], [item("newer")]];
  expect(await contentsNow(() => Promise.resolve(answers.shift()!))).toMatchObject({ text: "newer" });
  expect(await contentsNow(() => Promise.resolve([item(null)]))).toBeNull();
  expect(await contentsNow(() => Promise.reject(new Error("no permission")))).toBeNull();
});
