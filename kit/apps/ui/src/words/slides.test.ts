import { afterEach, expect, test } from "vitest";
import { en } from "./en";
import { presentation } from "./presentation";
import { known, say, speakOfSlides } from "./words";

afterEach(() => speakOfSlides(false));

test("a window of slides speaks of a presentation, the others of a document", () => {
  expect(say("find.help")).toBe("Find text in the document and replace it.");
  speakOfSlides();
  expect(say("find.help")).toBe("Find text in the slides and the speaker notes and replace it.");
  expect(say("macros.document")).toBe("This presentation");
  // A text that is the same for both has one form.
  expect(say("versions.title")).toBe("Versions");
});

test("a text for slides stands for a shared one, of the same kind", () => {
  for (const [name, { kind, text }] of Object.entries(presentation)) {
    const shared = name.replace(/@slides$/, "");
    expect(known(shared), name).toBe(true);
    if (known(shared)) expect(en[shared].kind, name).toBe(kind);
    expect(text, name).not.toMatch(/document/i);
  }
});
