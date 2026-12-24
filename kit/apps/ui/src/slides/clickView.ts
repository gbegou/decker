// The slide viewed at a click of its builds, as the canvas takes it (`SlideSource`): the
// elements where they are at that click, those not there left out, and a drag turned into
// "goes there at this click" (`PlaceAt`, `RotateAt`) instead of "stands there".
//
// Everything else is the presentation's. Typing a text leaves the view: the session draws
// the caret where the text stands of itself, with everything on the slide.

import type { Container } from "../wire/Container";
import type { Element } from "../wire/Element";
import type { ElementFrame } from "../wire/ElementFrame";
import type { ElementId } from "../wire/ElementId";
import type { Size } from "../wire/Size";
import type { Slide } from "../wire/Slide";
import type { SlideCommand } from "../wire/SlideCommand";
import type { SlideId } from "../wire/SlideId";
import type { SlideInput } from "../wire/SlideInput";
import type { SlideSelection } from "../wire/SlideSelection";
import { hitAt } from "./geometry";
import type { HeldLayers } from "./layers";
import { chosenElements } from "./selection";
import type { SlideSource } from "./source";
import { appearanceAt } from "./timeline";
import { enteredBy, startOfTyping, typable } from "./typing";

/** The frames of the elements of a slide at a click, back to front: those seen then. */
export function framesAt(slide: Slide, frames: readonly ElementFrame[], click: number): ElementFrame[] {
  return frames.flatMap((frame) => {
    const element = frame.group === null ? slide.elements.find((one) => one.id === frame.element) : undefined;
    // What is inside a group goes with it: the canvas takes the group whole.
    if (!element) return [];
    const appearance = appearanceAt(element, click);
    return appearance.opacity <= 0 ? [] : [{ ...frame, rect: appearance.rect, rotation: appearance.rotation }];
  });
}

/** What a command of the canvas becomes when the slide is viewed at a click. */
export function atClick(command: SlideCommand, click: number, chosen: readonly ElementFrame[]): SlideCommand {
  if (command.type === "Place") return { type: "PlaceAt", value: { click, rects: command.value } };
  if (command.type === "Rotate") return { type: "RotateAt", value: { click, degrees: command.value } };
  if (command.type !== "Nudge") return command;
  const by = command.value;
  const rects = chosen.map((frame): [ElementId, ElementFrame["rect"]] => [
    frame.element,
    { ...frame.rect, x: frame.rect.x + by.x, y: frame.rect.y + by.y },
  ]);
  return { type: "PlaceAt", value: { click, rects } };
}

/** The presentation, its slide viewed at a click. */
export class ClickView implements SlideSource {
  readonly design: Container | null = null;
  readonly page = undefined;
  readonly text = null;

  constructor(
    private whole: SlideSource,
    /** The layers drawn, with the slide they are of and the revision it was at. */
    private layers: { slide: Slide; held: HeldLayers; revision: number },
    private click: number,
    /** Called when what is asked is only done with everything on the slide. */
    private leave: () => void,
  ) {}

  get drawn() {
    return { ...this.layers, click: this.click };
  }
  get slide(): SlideId {
    return this.layers.slide.id;
  }
  get frames(): ElementFrame[] {
    return framesAt(this.layers.slide, this.whole.frames, this.click);
  }
  get selection(): SlideSelection | null {
    return this.whole.selection;
  }
  get size(): Size {
    return this.whole.size;
  }
  /** The revision *drawn*: what a drag leaves on the canvas stays until its result is drawn. */
  get revision(): number {
    return this.layers.revision;
  }

  element(id: ElementId): Element | null {
    return this.whole.element(id);
  }

  select(selection: SlideSelection): void {
    if (selection.type === "Text") this.leave();
    this.whole.select(selection);
  }

  run(command: SlideCommand): void {
    const chosen = chosenElements(this.selection);
    this.whole.run(atClick(command, this.click, this.frames.filter((frame) => chosen.includes(frame.element))));
  }

  /** A double click types in the element under it, at the end of its text. */
  input(input: SlideInput): void {
    if (input.type !== "Click") return;
    const hit = hitAt(this.frames, input.value);
    const element = hit && this.element(hit.element);
    const entered = element && (typable(element) ? element : enteredBy(element));
    const at = entered && startOfTyping(entered);
    if (at) this.select({ type: "Text", value: { from: at, to: at } });
  }

  addPictureData(name: string, data: string): Promise<string> {
    return this.whole.addPictureData?.(name, data) ?? Promise.reject(new Error("no pictures here"));
  }
}
