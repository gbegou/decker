// What a panel changed and the session has not answered yet, laid over the presentation the window
// holds.
//
// The session answers once the slide is typeset. Until then the presentation held is that of before:
// a panel that shows it would show the old value again, and going back to that value would change
// nothing (a line made dashed, then solid, stayed dashed). So what was sent is laid over it, as the
// session lays it (`decker-slides/src/edit/patch.rs`), until a presentation asked for later comes. Only
// what the panels compare or send whole is: a command left out shows once the session has answered.

import type { Element } from "../wire/Element";
import type { ElementAttrs } from "../wire/ElementAttrs";
import type { ElementId } from "../wire/ElementId";
import type { FieldChange } from "../wire/FieldChange";
import type { ParagraphChange } from "../wire/ParagraphChange";
import type { Presentation } from "../wire/Presentation";
import type { Slide } from "../wire/Slide";
import type { SlideAttrs } from "../wire/SlideAttrs";
import type { SlideChange } from "../wire/SlideChange";
import type { SlideCommand } from "../wire/SlideCommand";
import type { SlideId } from "../wire/SlideId";
import type { SlideParagraph } from "../wire/SlideParagraph";
import type { SlideSelection } from "../wire/SlideSelection";
import { chosenElements, chosenSlides } from "./selection";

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

/** A command that was sent, and what it is about. */
export interface Sent {
  command: SlideCommand;
  /** What was selected then. */
  selection: SlideSelection | null;
  /** How many times the presentation had been asked for when it was sent; `null` while it waits. */
  asks: number | null;
}

/** The option of a paragraph each change is of. */
const OPTIONS: Record<ParagraphChange["type"], keyof SlideParagraph> = {
  Align: "align",
  Bullet: "bullet",
  Numbers: "numbers",
  Start: "start",
  Mark: "mark",
  Direction: "rtl",
  SpaceBefore: "space_before",
  SpaceAfter: "space_after",
  LineSpacing: "line_spacing",
  Size: "size",
  Font: "font",
};

/** The attribute of a slide each change is of. */
const ATTRIBUTES: Record<SlideChange["type"], keyof SlideAttrs> = {
  Name: "name",
  Section: "section",
  Subsection: "subsection",
  Background: "background",
  Transition: "transition",
  Visibility: "visibility",
};

/** The first and last paragraphs selected; all of them when the element is, none in a cell. */
function paragraphsIn(selection: SlideSelection | null): [number, number] | null {
  if (selection?.type !== "Text") return [0, Infinity];
  const [from, to] = [selection.value.from.part, selection.value.to.part];
  if (from.type !== "Paragraph" || to.type !== "Paragraph") return null;
  return [Math.min(from.value, to.value), Math.max(from.value, to.value)];
}

/** What a command makes of the element selected; `null` for a command that is not laid. */
function onElement(command: SlideCommand, selection: SlideSelection | null): ((element: Element) => Element) | null {
  const attrs = (change: (attrs: ElementAttrs) => ElementAttrs) => (one: Element) => ({ ...one, attrs: change(one.attrs) });
  switch (command.type) {
    case "ChangeFields": {
      const { of, changes } = command.value;
      if (of.type === "Attributes") return attrs((own) => withChanges(own, changes));
      return of.type === "Content" ? (one) => ({ ...one, kind: withChanges(one.kind, changes) }) : null;
    }
    case "ChangeStep": {
      const { index, step } = command.value;
      return attrs((own) => (index < own.steps.length ? { ...own, steps: own.steps.with(index, step) } : own));
    }
    case "SetReveal":
      return attrs((own) => ({ ...own, reveal: command.value }));
    case "SetColumn": {
      const { column, to } = command.value;
      return ({ kind, ...one }) => {
        if (kind.type !== "Table" || column >= kind.value.table.columns.length) return { ...one, kind };
        const table = { ...kind.value.table, columns: kind.value.table.columns.with(column, to) };
        return { ...one, kind: { ...kind, value: { ...kind.value, table } } };
      };
    }
    case "FormatParagraphs": {
      const among = paragraphsIn(selection);
      const { type, value } = command.value;
      const change = (own: SlideParagraph, rank: number) => (among && rank >= among[0] && rank <= among[1] ? { ...own, [OPTIONS[type]]: value } : own);
      return ({ kind, ...one }) => {
        if (kind.type !== "Text" && kind.type !== "Shape") return { ...one, kind };
        const body = { ...kind.value.body, paragraphs: kind.value.body.paragraphs.map(change) };
        return { ...one, kind: { ...kind, value: { ...kind.value, body } } as Element["kind"] };
      };
    }
    default:
      return null;
  }
}

/** What a command makes of the layouts, the slides or the whole; `null` for one that is not laid there. */
function onWhole(presentation: Presentation, command: SlideCommand, selection: SlideSelection | null): Presentation | null {
  switch (command.type) {
    case "SetMetadata":
      return { ...presentation, meta: command.value };
    case "SetSettings":
      return { ...presentation, settings: command.value };
    case "ResizeSlides":
      return { ...presentation, settings: { ...presentation.settings, size: command.value } };
    case "ChangeSlides": {
      const slides = changedSlides(selection);
      const { type, value } = command.value;
      const change = (one: Slide): Slide => (slides.includes(one.id) ? { ...one, attrs: { ...one.attrs, [ATTRIBUTES[type]]: value } } : one);
      return { ...presentation, slides: presentation.slides.map(change) };
    }
    case "ChangeFields": {
      const { of, changes } = command.value;
      if (of.type !== "Layout" && of.type !== "Theme") return null;
      const change = <T extends { name: string }>(one: T) => (one.name === of.value ? withChanges(one, changes) : one);
      if (of.type === "Layout") return { ...presentation, layouts: presentation.layouts.map(change) };
      return { ...presentation, themes: presentation.themes.map(change) };
    }
    default:
      return null;
  }
}

/** The slides a change of slides is of: those chosen in the sorter, or the one shown. */
function changedSlides(selection: SlideSelection | null): SlideId[] {
  if (selection?.type !== "Elements") return chosenSlides(selection);
  const { container } = selection.value;
  return container.type === "Slide" ? [container.value] : [];
}

/** The presentation with a command laid over it; `null` when it is not one of those that are. */
export function withSent(presentation: Presentation, { command, selection }: Sent): Presentation | null {
  const whole = onWhole(presentation, command, selection);
  if (whole) return whole;
  const change = onElement(command, selection);
  const [element] = chosenElements(selection);
  if (!change || element === undefined) return null;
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
  return { model: left.reduce((model, one) => withSent(model, one) ?? model, received), sent: left };
}
