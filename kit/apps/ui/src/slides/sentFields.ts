// The fields a panel changed and the session has not answered yet, laid over the presentation the
// window holds.
//
// The session answers once the slide is typeset. Until then the presentation held is that of before:
// a panel that shows it would show the old value again, and going back to that value would change
// nothing (a line made dashed, then solid, stayed dashed). So what was sent is laid over it, as the
// session lays it (`decker-slides/src/edit/patch.rs`), until a presentation asked for later comes.

import type { Element } from "../wire/Element";
import type { ElementId } from "../wire/ElementId";
import type { Fielded } from "../wire/Fielded";
import type { FieldChange } from "../wire/FieldChange";
import type { Presentation } from "../wire/Presentation";

/** An object of fields. */
type Fields = Record<string, unknown>;

/** Lays one change over a value; the value itself where its path leads nowhere any more. */
function lay(object: unknown, path: readonly string[], value: unknown): unknown {
  const [name, ...rest] = path;
  if (name === undefined) return value;
  if (Array.isArray(object)) {
    const at = object.findIndex((one: Fields | null) => one?.["name"] === name);
    if (rest.length > 0) return at < 0 ? object : object.with(at, lay(object[at], rest, value));
    if (value === null) return object.filter((_, rank) => rank !== at);
    return at < 0 ? [...object, value] : object.with(at, value);
  }
  if (typeof object !== "object" || object === null) return object;
  return { ...object, [name]: lay((object as Fields)[name], rest, value) };
}

/** An object with changes laid over it; the object given stays as it is. */
export function withChanges<T>(object: T, changes: readonly FieldChange[]): T {
  return changes.reduce<unknown>((laid, change) => lay(laid, change.path, change.value), object) as T;
}

/** Some elements, one of them changed, wherever it is among their groups. */
function withElement(elements: Element[], id: ElementId, change: (element: Element) => Element): Element[] {
  return elements.map((element) => {
    if (element.id === id) return change(element);
    if (element.kind.type !== "Group") return element;
    const inside = withElement(element.kind.value.elements, id, change);
    return { ...element, kind: { ...element.kind, value: { ...element.kind.value, elements: inside } } };
  });
}

/** Changes of fields that were sent, and of what. */
export interface Sent {
  /** What they are of. */
  of: Fielded;
  /** The element selected then; `null` for a layout or a theme. */
  element: ElementId | null;
  /** The fields and their values. */
  changes: FieldChange[];
  /** How many times the presentation had been asked for when they were sent; `null` while they wait. */
  asks: number | null;
}

/** The presentation with changes laid over it. */
export function withSent(presentation: Presentation, { of, element, changes }: Sent): Presentation {
  if (of.type === "Layout" || of.type === "Theme") {
    const change = <T extends { name: string }>(one: T) => (one.name === of.value ? withChanges(one, changes) : one);
    if (of.type === "Layout") return { ...presentation, layouts: presentation.layouts.map(change) };
    return { ...presentation, themes: presentation.themes.map(change) };
  }
  if (element === null) return presentation;
  const field = of.type === "Content" ? "kind" : "attrs";
  const change = (one: Element): Element => ({ ...one, [field]: withChanges(one[field], changes) });
  const changed = <T extends { elements: Element[] }>(holder: T): T => ({ ...holder, elements: withElement(holder.elements, element, change) });
  return {
    ...presentation,
    slides: presentation.slides.map(changed),
    layouts: presentation.layouts.map(changed),
    themes: presentation.themes.map(changed),
  };
}

/** The presentation received at the `ask`-th time it was asked for, with what it cannot have yet; and what that is. */
export function stillSent(received: Presentation, sent: readonly Sent[], ask: number): { model: Presentation; sent: Sent[] } {
  const left = sent.filter((one) => one.asks === null || one.asks >= ask);
  return { model: left.reduce(withSent, received), sent: left };
}
