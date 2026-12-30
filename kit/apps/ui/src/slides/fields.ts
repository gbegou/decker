// The panels of slides, described as fields (see document/fields.ts): what the
// inspector shows of an element, of the paragraphs of a text, and of a slide. A panel
// gives back a changed copy of the object; the functions at the bottom turn that copy
// into the commands the session takes.

import type { Field, Group } from "../document/fields";
import type { ParagraphChange } from "../wire/ParagraphChange";
import type { SlideAttrs } from "../wire/SlideAttrs";
import type { SlideChange } from "../wire/SlideChange";
import type { SlideParagraph } from "../wire/SlideParagraph";
import type { SlideShape } from "../wire/SlideShape";
import type { SlideSelection } from "../wire/SlideSelection";
import { ownTags, PLACES, placeOf, tagsAt, type Place } from "./editions";

/** The place, size and rotation of any element: fields of `ElementAttrs`. */
export const PLACE: Group[] = [
  {
    title: "inspect.place",
    fields: [
      { kind: "decimal", path: "rect.x", words: "inspect.x" },
      { kind: "decimal", path: "rect.y", words: "inspect.y" },
      { kind: "decimal", path: "rect.width", words: "inspect.width", min: 0 },
      { kind: "decimal", path: "rect.height", words: "inspect.height", min: 0 },
      { kind: "decimal", path: "rotation", words: "inspect.rotation", min: -360, max: 360 },
      { kind: "text", path: "name", words: "inspect.name" },
    ],
  },
];

/** Where the text sits in its box, for text boxes and shapes: fields of their `TextBody`. */
const BODY = [
  {
    kind: "choice" as const,
    path: "body.align",
    words: "inspect.vertical" as const,
    choices: [
      { value: null, words: "inspect.autoAlign" as const },
      { value: "Top", words: "inspect.top" as const },
      { value: "Middle", words: "inspect.middle" as const },
      { value: "Bottom", words: "inspect.bottom" as const },
    ],
  },
  { kind: "check" as const, path: "body.no_wrap", words: "inspect.noWrap" as const },
];

/** A text box: fields of `TextBox`. */
export const TEXT_BOX: Group[] = [
  {
    title: "inspect.textBox",
    fields: [
      ...BODY,
      { kind: "check", path: "body.shrink", words: "inspect.shrink" },
      { kind: "color", path: "fill", words: "inspect.fill", blends: true, clears: true },
      { kind: "stroke", path: "stroke", words: "inspect.stroke" },
    ],
  },
];

/** A shape: fields of `SlideShape`. */
export const SHAPE: Group[] = [
  {
    title: "inspect.shape",
    fields: [
      {
        kind: "choice",
        path: "kind",
        words: "inspect.shapeKind",
        choices: [
          { value: "Rectangle", words: "slideShape.rectangle" },
          { value: "Ellipse", words: "slideShape.ellipse" },
          { value: "Line", words: "slideShape.line" },
          { value: "Arrow", words: "slideShape.arrow" },
          { value: "Path", words: "slideShape.path" },
        ],
      },
      { kind: "color", path: "fill", words: "inspect.fill", blends: true, clears: true },
      { kind: "stroke", path: "stroke", words: "inspect.stroke" },
      ...BODY,
    ],
  },
];

/** Where the text of an ellipse is, in shares of its rectangle: the largest rectangle inside it, as in PowerPoint. */
const ELLIPSE_AREA = { x: (1 - Math.SQRT1_2) / 2, y: (1 - Math.SQRT1_2) / 2, width: Math.SQRT1_2, height: Math.SQRT1_2 };

/** A shape as the panel changed it: one of another kind has its text where that kind has it. */
export function shapeChanged(before: SlideShape, after: SlideShape): SlideShape {
  if (before.kind === after.kind) return after;
  return { ...after, area: after.kind === "Ellipse" ? ELLIPSE_AREA : null };
}

/** The panel of a shape: that of any, and where an arrow or a path that is open has its arrowheads. */
export function shapeFields(shape: SlideShape): Group[] {
  const arrow = shape.kind === "Arrow";
  if (!arrow && (shape.kind !== "Path" || shape.closed)) return SHAPE;
  const choices = arrow
    ? [
        { value: "none", words: "heads.one" as const },
        { value: "both", words: "heads.both" as const },
      ]
    : [
        { value: "none", words: "heads.none" as const },
        { value: "end", words: "heads.end" as const },
        { value: "start", words: "heads.start" as const },
        { value: "both", words: "heads.both" as const },
      ];
  return [...SHAPE, { title: "inspect.line", fields: [{ kind: "choice", path: "heads", words: "inspect.heads", choices }] }];
}

/** A picture: fields of `PictureBox`. */
export const PICTURE: Group[] = [
  {
    title: "inspect.picture",
    fields: [
      { kind: "text", path: "picture.source", words: "inspect.source" },
      { kind: "text", path: "picture.alt", words: "inspect.alt", hint: "figure.altHint" },
      { kind: "check", path: "flip_horizontal", words: "inspect.flipHorizontal" },
      { kind: "check", path: "flip_vertical", words: "inspect.flipVertical" },
    ],
  },
];

/** A table: fields of `TableBox` (its rows and columns have buttons of their own). */
export const TABLE: Group[] = [
  {
    title: "inspect.table",
    fields: [
      { kind: "number", path: "table.header_rows", words: "inspect.headerRows", min: 0, max: 30 },
      { kind: "check", path: "rtl", words: "inspect.columnsFromRight" },
      { kind: "decimal", path: "size", words: "inspect.textSize", min: 1, max: 400, nullable: true },
      { kind: "stroke", path: "stroke", words: "inspect.rules" },
    ],
  },
];

/** A formula: fields of `Formula`. */
export const FORMULA: Group[] = [
  {
    title: "inspect.formula",
    fields: [
      { kind: "decimal", path: "size", words: "inspect.textSize", min: 1, max: 400, nullable: true },
      { kind: "color", path: "color", words: "inspect.formulaColor" },
    ],
  },
];

/** Typst markup: fields of `TypstBox`, the markup in a box of code. */
export const TYPST: Group[] = [
  { title: "inspect.typst", fields: [{ kind: "code", path: "source", words: "inspect.typstSource", rows: 12 }] },
];

/** A video or an animated picture: fields of `Video`. */
export const VIDEO: Group[] = [
  {
    title: "inspect.video",
    fields: [
      { kind: "text", path: "source", words: "inspect.source" },
      { kind: "text", path: "poster", words: "inspect.poster", hint: "inspect.noPoster", nullable: true },
      {
        kind: "choice",
        path: "play",
        words: "inspect.play",
        choices: [
          { value: "WhenShown", words: "inspect.playWhenShown" },
          { value: "OnClick", words: "inspect.playOnClick" },
        ],
      },
      { kind: "check", path: "looping", words: "inspect.looping" },
      { kind: "check", path: "sound", words: "inspect.sound" },
    ],
  },
];

/** An outline of the sections: fields of `Outline`. */
export const OUTLINE: Group[] = [
  {
    title: "inspect.outline",
    fields: [
      { kind: "decimal", path: "size", words: "inspect.textSize", min: 1, max: 400, nullable: true },
      { kind: "color", path: "color", words: "inspect.outlineColor" },
      { kind: "color", path: "highlight", words: "inspect.outlineHighlight" },
      { kind: "check", path: "subsections", words: "inspect.outlineSubsections" },
    ],
  },
];

/** The list of references: fields of `References`. */
export const REFERENCES: Group[] = [
  {
    title: "inspect.references",
    fields: [{ kind: "decimal", path: "size", words: "inspect.textSize", min: 1, max: 400, nullable: true }],
  },
];

/** The list of the credits of the pictures: fields of `Credits`. */
export const CREDITS: Group[] = [
  {
    title: "inspect.credits",
    fields: [{ kind: "decimal", path: "size", words: "inspect.textSize", min: 1, max: 400, nullable: true }],
  },
];

/** The list of the notations the slides use: fields of `Symbols`. */
export const SYMBOLS: Group[] = [
  {
    title: "inspect.symbols",
    fields: [{ kind: "decimal", path: "size", words: "inspect.textSize", min: 1, max: 400, nullable: true }],
  },
];

/** The space around the paragraphs and between their lines, of a paragraph or of a placeholder (`style.`). */
function spacing(of: string): Field[] {
  return [
    { kind: "decimal", path: `${of}space_before`, words: "inspect.spaceBefore", min: 0, max: 1000, nullable: true },
    { kind: "decimal", path: `${of}space_after`, words: "inspect.spaceAfter", min: 0, max: 1000, nullable: true },
    { kind: "decimal", path: `${of}line_spacing`, words: "inspect.lineSpacing", min: 0.1, max: 10, nullable: true },
  ];
}

/** The paragraphs of a text: fields of `SlideParagraph` (all paragraphs are set at once). */
export const PARAGRAPHS: Group[] = [
  {
    title: "inspect.paragraphs",
    fields: [
      {
        kind: "choice",
        path: "align",
        words: "inspect.align",
        choices: [
          { value: null, words: "inspect.autoAlign" },
          { value: "Left", words: "inspect.left" },
          { value: "Center", words: "table.center" },
          { value: "Right", words: "inspect.right" },
        ],
      },
      {
        kind: "choice",
        path: "bullet",
        words: "inspect.bullet",
        choices: [
          { value: null, words: "inspect.noBullet" },
          { value: 0, words: "inspect.bullet1" },
          { value: 1, words: "inspect.bullet2" },
          { value: 2, words: "inspect.bullet3" },
        ],
      },
      {
        kind: "choice",
        path: "numbers",
        words: "inspect.numbers",
        choices: [
          { value: null, words: "inspect.noNumbers" },
          { value: "1.", words: "inspect.numbers1" },
          { value: "1)", words: "inspect.numbers1b" },
          { value: "a.", words: "inspect.numbersA" },
          { value: "a)", words: "inspect.numbersAb" },
          { value: "i.", words: "inspect.numbersI" },
          { value: "A.", words: "inspect.numbersUpper" },
          { value: "I.", words: "inspect.numbersRoman" },
        ],
      },
      { kind: "decimal", path: "start", words: "inspect.startAt", min: 1, max: 9999, nullable: true },
      { kind: "text", path: "mark", words: "inspect.mark", hint: "inspect.markHint", nullable: true },
      {
        kind: "choice",
        path: "rtl",
        words: "inspect.direction",
        choices: [
          { value: null, words: "inspect.autoAlign" },
          { value: false, words: "inspect.fromLeft" },
          { value: true, words: "inspect.fromRight" },
        ],
      },
      { kind: "decimal", path: "size", words: "inspect.textSize", min: 1, max: 400, nullable: true },
      ...spacing(""),
      { kind: "font", path: "font", words: "inspect.font", hint: "inspect.themeFont", nullable: true },
    ],
  },
];

/** The fonts and colors a theme gives, and a layout may change. */
const STYLE: Field[] = [
  { kind: "font", path: "style.font", words: "inspect.font", hint: "inspect.designFont", nullable: true },
  { kind: "decimal", path: "style.size", words: "inspect.textSize", min: 1, max: 400, nullable: true },
  { kind: "color", path: "style.color", words: "inspect.textColor", own: true },
  { kind: "color", path: "style.accent", words: "inspect.accent", own: true },
  { kind: "color", path: "style.quiet", words: "inspect.quiet", own: true },
];

/** A theme: its fonts, its background and the colors that slides are painted with. */
export const THEME: Group[] = [
  {
    title: "inspect.design",
    fields: [
      ...STYLE,
      { kind: "color", path: "background", words: "inspect.background", own: true, blends: true },
      { kind: "palette", path: "style.palette", words: "inspect.palette" },
    ],
  },
];

/** A layout: what it changes of its theme. Its background can be one of the theme's colors. */
export const LAYOUT_STYLE: Group[] = [
  { title: "inspect.design", fields: [...STYLE, { kind: "color", path: "background", words: "inspect.background", blends: true }] },
];

/** Where a placeholder of a layout stands: fields of `Placeholder`. */
export const PLACEHOLDER_RECT: Group = {
  title: "inspect.place",
  fields: [
    { kind: "decimal", path: "rect.x", words: "inspect.x" },
    { kind: "decimal", path: "rect.y", words: "inspect.y" },
    { kind: "decimal", path: "rect.width", words: "inspect.width", min: 0 },
    { kind: "decimal", path: "rect.height", words: "inspect.height", min: 0 },
  ],
};

/** The style of the text put in a placeholder of a layout; what is left empty is the theme's. */
export const PLACEHOLDER_FIELDS: Group = {
  title: "inspect.design",
  fields: [
    { kind: "decimal", path: "style.size", words: "inspect.textSize", min: 1, max: 400, nullable: true },
    ...spacing("style."),
    { kind: "font", path: "style.font", words: "inspect.font", hint: "inspect.designFont", nullable: true },
    { kind: "color", path: "style.color", words: "inspect.textColor" },
    { kind: "check", path: "style.bold", words: "placeholder.bold" },
    { kind: "check", path: "style.bullets", words: "placeholder.bullets" },
    { kind: "text", path: "style.mark", words: "placeholder.mark", nullable: true },
    { kind: "decimal", path: "style.levels.0.size", words: "placeholder.size2", min: 1, max: 400, nullable: true },
    { kind: "text", path: "style.levels.0.mark", words: "placeholder.mark2", nullable: true },
    { kind: "text", path: "prefix", words: "placeholder.prefix", hint: "placeholder.prefixHint" },
  ],
};

/** What a layout that belongs to a theme may leave out of it. */
export const HIDES_THEME: Group = {
  title: "design.ofTheme",
  fields: [{ kind: "check", path: "hide_theme_elements", words: "design.hideTheme" }],
};

/** The attributes of a slide, with where it is shown said in one word (`place`), as its panel has it. */
export type PlacedAttrs = SlideAttrs & { place: Place };

/** The attributes of a slide as its panel shows them. */
export const placed = (attrs: SlideAttrs): PlacedAttrs => ({ ...attrs, place: placeOf(attrs.only) });

/** A slide: fields of `PlacedAttrs` (its layout has a list of its own, and its tags a field of their own). */
export function slideFields(only: readonly string[]): Group {
  const own = { value: "own", words: "inspect.showInOwn" } as const;
  return {
    title: "inspect.slide",
    fields: [
      { kind: "text", path: "name", words: "inspect.slideName" },
      { kind: "text", path: "section", words: "inspect.section", nullable: true },
      { kind: "text", path: "subsection", words: "inspect.subsection", nullable: true },
      { kind: "color", path: "background", words: "inspect.background", blends: true },
      { kind: "choice", path: "place", words: "inspect.showIn", choices: ownTags(only).length > 0 ? [...PLACES, own] : PLACES },
    ],
  };
}

/** How a slide comes in: fields of `SlideAttrs`. */
export const TRANSITION: Group[] = [
  {
    title: "inspect.transition",
    fields: [
      {
        kind: "choice",
        path: "transition.effect",
        words: "inspect.effect",
        choices: [
          { value: "Cut", words: "inspect.cut" },
          { value: "Fade", words: "inspect.fade" },
          { value: "Push", words: "inspect.push" },
        ],
      },
      { kind: "decimal", path: "transition.duration", words: "inspect.duration", min: 0, max: 10 },
    ],
  },
];

/** Whether two values say the same (they travel as JSON, so compared as JSON). */
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** The changes of slides that turn the attributes of a slide into others. */
export function slideChanges(before: PlacedAttrs, after: PlacedAttrs): SlideChange[] {
  const changes: SlideChange[] = [];
  if (before.name !== after.name) changes.push({ type: "Name", value: after.name });
  if (before.section !== after.section) changes.push({ type: "Section", value: after.section });
  if (before.subsection !== after.subsection) changes.push({ type: "Subsection", value: after.subsection });
  if (!same(before.background, after.background)) changes.push({ type: "Background", value: after.background });
  if (!same(before.transition, after.transition)) changes.push({ type: "Transition", value: after.transition });
  if (before.place !== after.place) changes.push({ type: "Only", value: tagsAt(after.only, after.place) });
  return changes;
}

/** The rank of the paragraph whose options are shown: the first of those selected; 0 when the whole text is. */
export function paragraphOf(selection: SlideSelection | null | undefined): number {
  if (selection?.type !== "Text") return 0;
  const ranks = [selection.value.from.part, selection.value.to.part].flatMap((part) => (part.type === "Paragraph" ? [part.value] : []));
  return ranks.length ? Math.min(...ranks) : 0;
}

/** The changes of paragraphs that turn the options of a paragraph into others. */
export function paragraphChanges(before: SlideParagraph, after: SlideParagraph): ParagraphChange[] {
  const changes: ParagraphChange[] = [];
  if (before.align !== after.align) changes.push({ type: "Align", value: after.align });
  if (before.bullet !== after.bullet) changes.push({ type: "Bullet", value: after.bullet });
  if (before.numbers !== after.numbers) changes.push({ type: "Numbers", value: after.numbers });
  if (before.start !== after.start) changes.push({ type: "Start", value: after.start === null ? null : Math.round(after.start) });
  if (before.mark !== after.mark) changes.push({ type: "Mark", value: after.mark });
  if (before.rtl !== after.rtl) changes.push({ type: "Direction", value: after.rtl });
  if (before.space_before !== after.space_before) changes.push({ type: "SpaceBefore", value: after.space_before });
  if (before.space_after !== after.space_after) changes.push({ type: "SpaceAfter", value: after.space_after });
  if (before.line_spacing !== after.line_spacing) changes.push({ type: "LineSpacing", value: after.line_spacing });
  if (before.size !== after.size) changes.push({ type: "Size", value: after.size });
  if (before.font !== after.font) changes.push({ type: "Font", value: after.font });
  return changes;
}

/** A build: fields of `Step` (what it changes has fields of its own, see `stepChanges`). */
export const STEP: Group[] = [
  {
    title: "builds.step",
    fields: [
      { kind: "number", path: "at", words: "builds.at", min: 0, max: 99 },
      {
        kind: "choice",
        path: "trigger",
        words: "builds.trigger",
        choices: [
          { value: "With", words: "builds.with" },
          { value: "After", words: "builds.after" },
        ],
      },
      { kind: "decimal", path: "duration", words: "builds.duration", min: 0, max: 60 },
      { kind: "decimal", path: "delay", words: "builds.delay", min: 0, max: 60 },
      {
        kind: "choice",
        path: "easing",
        words: "builds.easing",
        choices: [
          { value: "EaseInOut", words: "builds.easeInOut" },
          { value: "Linear", words: "builds.linear" },
          { value: "EaseIn", words: "builds.easeIn" },
          { value: "EaseOut", words: "builds.easeOut" },
        ],
      },
      { kind: "number", path: "order", words: "builds.order", min: 0, max: 99 },
    ],
  },
];

/** What a build changes, as fields; the place only when the build moves the element. */
export function stepChanges(moves: boolean): Group[] {
  const place = moves
    ? [
        { kind: "decimal" as const, path: "changes.rect.x", words: "inspect.x" as const },
        { kind: "decimal" as const, path: "changes.rect.y", words: "inspect.y" as const },
        { kind: "decimal" as const, path: "changes.rect.width", words: "inspect.width" as const, min: 0 },
        { kind: "decimal" as const, path: "changes.rect.height", words: "inspect.height" as const, min: 0 },
      ]
    : [];
  return [
    {
      title: "builds.what",
      fields: [
        { kind: "decimal", path: "changes.opacity", words: "builds.opacity", min: 0, max: 1, nullable: true },
        { kind: "decimal", path: "changes.rotation", words: "inspect.rotation", min: -360, max: 360, nullable: true },
        ...place,
        { kind: "color", path: "changes.fill", words: "builds.fill" },
        { kind: "color", path: "changes.color", words: "builds.color" },
      ],
    },
  ];
}
