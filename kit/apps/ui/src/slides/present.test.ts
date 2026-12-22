import { expect, test } from "vitest";
import type { Element } from "../wire/Element";
import type { Presentation } from "../wire/Presentation";
import type { Slide } from "../wire/Slide";
import type { Visibility } from "../wire/Visibility";
import {
  appearSteps,
  clicksOf,
  clickComingOf,
  comingOf,
  jumpNumber,
  mediaAddress,
  momentsOf,
  nextMoment,
  placeOf,
  presentKey,
  rankOfNumber,
  startAt,
  stepped,
  placedIn,
  talkKey,
  videosAt,
} from "./present";

/** An element with builds at some clicks. */
const element = (id: number, clicks: number[]): Element => ({
  id,
  attrs: {
    name: "",
    rect: { x: 0, y: 0, width: 1, height: 1 },
    rotation: 0,
    language: null,
    locked: false,
    hidden: false,
    steps: clicks.map((at) => appearSteps(at)[1]),
  },
  kind: { type: "Formula", value: { source: "x" } } as never,
});

const slide = (id: number, elements: Element[], visibility: Visibility = "Everywhere"): Slide => ({
  id,
  attrs: {
    name: "",
    layout: null,
    section: null,
    subsection: null,
    background: null,
    transition: { effect: "Cut", duration: 0 },
    visibility,
  },
  elements,
  notes: [],
});

test("a slide has as many clicks as its last build, those inside groups too", () => {
  expect(clicksOf(slide(1, []))).toBe(0);
  expect(clicksOf(slide(1, [element(1, [1]), element(2, [2])]))).toBe(2);
  const group: Element = {
    ...element(3, []),
    kind: { type: "Group", value: { elements: [element(4, [3])] } },
  };
  expect(clicksOf(slide(1, [group]))).toBe(3);
});

test("presenting goes through every click of every slide of the talk", () => {
  const presentation = {
    slides: [
      slide(1, [element(1, [1])]),
      slide(2, [], "HandoutOnly"),
      slide(3, [], "TalkOnly"),
      slide(4, [], "Draft"),
    ],
  } as unknown as Presentation;
  const moments = momentsOf(presentation);
  expect(moments).toEqual([
    { slide: 1, click: 0 },
    { slide: 1, click: 1 },
    { slide: 3, click: 0 },
  ]);
  expect(startAt(moments, 3)).toBe(2);
  expect(startAt(moments, 2)).toBe(0);
});

test("keys go on, back, to the ends, and stay within the presentation", () => {
  expect(presentKey(" ")).toBe("next");
  expect(presentKey("PageUp")).toBe("previous");
  expect(presentKey("Escape")).toBe("leave");
  expect(presentKey("x")).toBeNull();
  expect(stepped(0, "previous", 3)).toBe(0);
  expect(stepped(2, "next", 3)).toBe(2);
  expect(stepped(1, "last", 3)).toBe(2);
});

test("appearing at a click is hidden at first, then shown at that click", () => {
  const [hide, show] = appearSteps(2);
  expect([hide.at, hide.changes.opacity, show.at, show.changes.opacity]).toEqual([0, 0, 2, 1]);
});

/** Four slides: the first with two clicks, the second a draft. */
const talk = {
  slides: [slide(1, [element(1, [1, 2])]), slide(2, [], "Draft"), slide(3, []), slide(4, [element(2, [1])])],
} as unknown as Presentation;

test("the presenter sees where a moment is and what comes next, slides not in the talk left out", () => {
  const moments = momentsOf(talk);
  expect(moments.map((moment) => moment.slide)).toEqual([1, 1, 1, 3, 4, 4]);
  expect(placeOf(moments, 1)).toEqual({
    number: 1,
    count: 3,
    click: 1,
    clicks: 2,
  });
  expect(placeOf(moments, 3)).toEqual({
    number: 2,
    count: 3,
    click: 0,
    clicks: 0,
  });
  expect(placeOf(moments, 9)).toBeNull();
  expect(nextMoment(moments, 1)).toEqual({ slide: 1, click: 2 });
  expect(nextMoment(moments, 2)).toEqual({ slide: 3, click: 0 });
  expect(nextMoment(moments, 5)).toBeNull();
});

test("a slide is jumped to by its number among the slides presented", () => {
  const moments = momentsOf(talk);
  expect(rankOfNumber(moments, 1)).toBe(0);
  expect(rankOfNumber(moments, 3)).toBe(4);
  expect(rankOfNumber(moments, 4)).toBeNull();
  expect(jumpNumber("12")).toBe(12);
  expect(jumpNumber("0")).toBeNull();
  expect(jumpNumber("")).toBeNull();
});

test("a speaker's keys: digits then Enter jump, B blacks, Escape drops the digits before it ends", () => {
  expect(talkKey("3", "1")).toEqual({ key: "typing", digits: "13" });
  expect(talkKey("Enter", "13")).toEqual({ key: "jump", digits: "13" });
  expect(talkKey("Enter", "")).toEqual({ key: "next", digits: "" });
  expect(talkKey("Backspace", "13")).toEqual({ key: "typing", digits: "1" });
  expect(talkKey("Backspace", "")).toEqual({ key: "previous", digits: "" });
  expect(talkKey("Escape", "4")).toEqual({ key: "typing", digits: "" });
  expect(talkKey("Escape", "")).toEqual({ key: "leave", digits: "" });
  expect(talkKey("b", "")).toEqual({ key: "black", digits: "" });
  expect(talkKey("PageDown", "2")).toEqual({ key: "next", digits: "" });
  expect(talkKey("x", "")).toEqual({ key: null, digits: "" });
});

test("a slide comes in at once, or fades; a push fades, as the window draws no push", () => {
  const coming = (effect: "Cut" | "Fade" | "Push", duration: number) => {
    const one = slide(1, []);
    return comingOf({
      ...one,
      attrs: { ...one.attrs, transition: { effect, duration } },
    });
  };
  expect(coming("Cut", 1)).toEqual({ effect: "cut", seconds: 0 });
  expect(coming("Fade", 0.5)).toEqual({ effect: "fade", seconds: 0.5 });
  expect(coming("Push", 0.7)).toEqual({ effect: "push", seconds: 0.7 });
  expect(coming("Fade", 0)).toEqual({ effect: "cut", seconds: 0 });
  expect(comingOf(null)).toEqual({ effect: "cut", seconds: 0 });
});

test("the videos of a slide show from the click their builds make them appear", () => {
  const video = {
    source: "clip.mp4",
    poster: null,
    play: "WhenShown",
    looping: false,
    duration: null,
    sound: true,
  };
  const clip: Element = {
    ...element(7, [2]),
    kind: { type: "Video", value: video } as never,
  };
  clip.attrs.steps.unshift(appearSteps(2)[0]);
  const shown = slide(1, [element(1, []), clip]);
  expect(videosAt(shown, 1)).toEqual([]);
  expect(videosAt(shown, 2)).toEqual([
    {
      element: 7,
      video,
      rect: { x: 0, y: 0, width: 1, height: 1 },
      rotation: 0,
    },
  ]);
});

test("a video inside a group is found, placed in the group's rectangle", () => {
  const video = {
    source: "clip.mp4",
    poster: null,
    play: "WhenShown",
    looping: false,
    duration: null,
    sound: true,
  };
  const clip: Element = {
    ...element(7, []),
    kind: { type: "Video", value: video } as never,
  };
  clip.attrs.rect = { x: 0.5, y: 0, width: 0.5, height: 1 };
  const group: Element = {
    ...element(8, []),
    kind: { type: "Group", value: { elements: [clip] } } as never,
  };
  group.attrs.rect = { x: 100, y: 100, width: 200, height: 50 };
  expect(videosAt(slide(1, [group]), 0)).toEqual([
    {
      element: 7,
      video,
      rect: { x: 200, y: 100, width: 100, height: 50 },
      rotation: 0,
    },
  ]);
});

test("a child of a group turned a half turn is on the other side of the group's middle", () => {
  const rect = placedIn({ x: 0, y: 0, width: 0.5, height: 1 }, { x: 0, y: 0, width: 100, height: 20 }, 180);
  // `+ 0` turns -0 into 0.
  expect([Math.round(rect.x) + 0, Math.round(rect.y) + 0, rect.width, rect.height]).toEqual([50, 0, 50, 20]);
});

test("a click whose builds fade in comes in fading for as long as they take; one without, at once", () => {
  const one = slide(1, [element(1, [1]), element(2, [2])]);
  one.elements[1]!.attrs.steps[0]!.delay = 0.2;
  expect(clickComingOf(one, 1)).toEqual({ effect: "fade", seconds: 0.3 });
  expect(clickComingOf(one, 2).seconds).toBeCloseTo(0.5);
  expect(clickComingOf(one, 3)).toEqual({ effect: "cut", seconds: 0 });
});

test("a file of the presentation is asked of decker serve by session and path, each part escaped", () => {
  expect(mediaAddress("4781", 3, "clips/tide clip.mp4")).toBe("http://127.0.0.1:4781/media/3/clips/tide%20clip.mp4");
});
