import { expect, it } from "vitest";
import type { PageView } from "../wire/PageView";
import { FittedPages } from "./fittedPages.svelte";

/** A page with a picture in it, or without. */
const page = (svg: string): PageView => ({ index: 0, width: 960, height: 540, label: null, svg });

/** Lets what was asked come. */
const come = () => new Promise((done) => setTimeout(done));

it("asks a small page for a slide with a picture, and shows the whole one meanwhile", async () => {
  const asked: [number, number][] = [];
  const thumbnails = new FittedPages(async (slide, width) => (asked.push([slide, width]), page(`small ${asked.length}`)));
  const whole = page("<svg><image/></svg>");
  expect(thumbnails.of(4, whole, 200)).toBe(whole);
  expect(thumbnails.of(4, whole, 200)).toBe(whole);
  await come();
  expect(thumbnails.of(4, whole, 200).svg).toBe("small 1");
  expect(asked).toEqual([[4, 200]]);
  // The slide changed: the small page before stays until the new one comes.
  const changed = page("<svg><image/><text/></svg>");
  expect(thumbnails.of(4, changed, 200).svg).toBe("small 1");
  await come();
  expect(thumbnails.of(4, changed, 200).svg).toBe("small 2");
  // A wider list.
  thumbnails.of(4, changed, 400);
  await come();
  expect(asked.at(-1)).toEqual([4, 400]);
});

it("asks nothing for a slide without a picture, and keeps the whole page when none comes", async () => {
  let asked = 0;
  const thumbnails = new FittedPages(async () => (asked++, null));
  const words = page("<svg><text/></svg>");
  expect(thumbnails.of(1, words, 200)).toBe(words);
  expect(asked).toBe(0);
  const whole = page("<svg><image/></svg>");
  thumbnails.of(1, whole, 200);
  await come();
  expect(thumbnails.of(1, whole, 200)).toBe(whole);
  expect(asked).toBe(1);
});
