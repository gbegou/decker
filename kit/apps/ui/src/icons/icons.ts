// The icons of the apps, drawn for them: nothing is taken from an icon set.
//
// Each is drawn by lines on a square of 16 × 16, as the `d` of an SVG path, and shown by
// `Icon.svelte` in the color of the text around it. To add one: keep 2 units free at the
// edges, round ends, few lines; look at it at 16 pixels beside the others.

/** One icon: what is drawn by lines, and what is filled. */
interface Drawing {
  /** The lines. */
  lines?: string;
  /** The filled shapes, for the few signs that need them. */
  filled?: string;
  /** The width of the lines when it is not the usual one (a letter is heavier). */
  width?: number;
}

/** A dot of radius `r` at (x, y), as a piece of a path. */
const dot = (x: number, y: number, r: number): string =>
  `M${x - r} ${y}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0z`;

const EYE = "M1.8 8S4.2 3.8 8 3.8 14.2 8 14.2 8 11.8 12.2 8 12.2 1.8 8 1.8 8z" + dot(8, 8, 1.8);
const LENS = "M2.5 6.9a4.4 4.4 0 1 0 8.8 0a4.4 4.4 0 1 0 -8.8 0z M10.2 10.2 13.6 13.6";
const FRAME = "M2.2 3.2h11.6v9.6H2.2z";
const SHEET = "M3.8 2.2h5.4l3 3v8.6H3.8z M9.2 2.2v3h3";

const drawings = {
  // Doing, undoing.
  undo: { lines: "M5.8 3.2 2.8 6.2l3 3 M3 6.2h6.7a3.4 3.4 0 0 1 0 6.8H6.5" },
  redo: { lines: "M10.2 3.2l3 3-3 3 M13 6.2H6.3a3.4 3.4 0 0 0 0 6.8h3.2" },
  close: { lines: "M4 4l8 8 M12 4l-8 8" },
  check: { lines: "M3 8.6 6.4 12 13 4.6", width: 1.7 },
  plus: { lines: "M8 3v10 M3 8h10" },
  minus: { lines: "M3 8h10" },
  more: { filled: dot(3.6, 8, 1.2) + dot(8, 8, 1.2) + dot(12.4, 8, 1.2) },
  edit: { lines: "M2.8 13.2l.7-3L10.6 3l2.4 2.4-7.2 7.1z M9 4.6 11.4 7" },
  rename: { lines: "M11 3v10 M9.4 3h3.2 M9.4 13h3.2 M8 5H2.5v6H8" },
  copy: { lines: "M6 6h7.4v7.4H6z M10 6V2.6H2.6V10H6" },
  trash: { lines: "M2.8 4.6h10.4 M6.2 4.6V2.6h3.6v2 M4.1 4.6l.6 8.8h6.6l.6-8.8 M6.8 7.2v3.6 M9.2 7.2v3.6" },
  search: { lines: LENS },
  zoomIn: { lines: `${LENS} M5 6.9h3.8 M6.9 5v3.8` },
  zoomOut: { lines: `${LENS} M5 6.9h3.8` },

  // Directions.
  up: { lines: "M8 13V3.2 M4 7.2l4-4 4 4" },
  down: { lines: "M8 3v9.8 M4 8.8l4 4 4-4" },
  previous: { lines: "M10 3.5 5.5 8l4.5 4.5" },
  next: { lines: "M6 3.5 10.5 8 6 12.5" },
  unfolded: { lines: "M4 6.2 8 10.2l4-4" },
  folded: { lines: "M6.2 4l4 4-4 4" },
  detach: { lines: "M9.2 2.8h4v4 M13 3 7.6 8.4 M11.8 9.4v3.8h-9v-9h3.8" },
  dock: { lines: `${FRAME} M9.8 3.4v9.2` },

  // The style of characters.
  bold: { lines: "M4.8 3h3.6a2.5 2.5 0 0 1 0 5H4.8z M4.8 8h4.4a2.5 2.5 0 0 1 0 5H4.8z", width: 1.9 },
  italic: { lines: "M7 3h5 M4 13h5 M9.6 3 6.4 13" },
  underline: { lines: "M4.6 2.5v4.8a3.4 3.4 0 0 0 6.8 0V2.5 M4 13.6h8" },
  strike: { lines: "M11.3 4.9C10.9 3.6 9.7 2.9 8 2.9 6.1 2.9 4.8 3.9 4.8 5.3c0 .5.1.9.4 1.3 M2.5 8.2h11 M4.5 11c.4 1.3 1.7 2.1 3.5 2.1 2 0 3.4-1 3.4-2.5 0-.2 0-.4-.1-.6" },
  code: { lines: "M5.4 4.4 1.8 8l3.6 3.6 M10.6 4.4 14.2 8l-3.6 3.6" },
  superscript: { lines: "M2.4 6.2l6 7 M8.4 6.2l-6 7 M10.8 3.6c.1-.9.7-1.4 1.5-1.4s1.4.5 1.4 1.2c0 1.2-2.9 1.8-2.9 3.4h3" },
  subscript: { lines: "M2.4 2.8l6 7 M8.4 2.8l-6 7 M10.8 10.6c.1-.9.7-1.4 1.5-1.4s1.4.5 1.4 1.2c0 1.2-2.9 1.8-2.9 3.4h3" },
  highlight: { lines: "M9.6 2.4l3.8 3.8-5 5H6L4.8 10V7.4z M7 5l3.8 3.8 M2.4 13.8h11.2" },
  bullets: { lines: "M6.4 4h7.2 M6.4 8h7.2 M6.4 12h7.2", filled: dot(3.1, 4, 1) + dot(3.1, 8, 1) + dot(3.1, 12, 1) },
  numbers: { lines: "M7 4h6.6 M7 8h6.6 M7 12h6.6 M2.4 3 3.6 2.4v3.4 M2.4 10.6c.2-.7 1.9-.8 1.9.3 0 .9-1.9 1.3-1.9 2.5h2" },
  citation: { lines: "M5.4 2.8H3v10.4h2.4 M10.6 2.8H13v10.4h-2.4 M8.9 5.6 7.6 6.2 M8.2 6v4.4" },
  comment: { lines: "M2.4 3h11.2v7.6H7.4l-3 2.8v-2.8h-2z M5 5.8h6 M5 7.9h3.8" },
  changes: { lines: "M2.4 12.8h6.4 M2.6 9.8l.6-2.7 5.4-5.3 2.1 2.1-5.4 5.3z M11 12.8h2.8 M12.4 11.4v2.8" },
  link: { lines: "M6.7 9.3a2.8 2.8 0 0 0 4 0l2-2a2.8 2.8 0 0 0-4-4l-.9.9 M9.3 6.7a2.8 2.8 0 0 0-4 0l-2 2a2.8 2.8 0 0 0 4 4l.9-.9" },

  // What is put in a document or on a slide.
  formula: { lines: "M1.8 9l1.5-.8 2 4.8L7.6 3.4h6.6 M9 6.6l4 5 M13 6.6l-4 5" },
  equation: { lines: "M11.8 5V3H4.4l4 5-4 5h7.4v-2" },
  text: { lines: "M2.4 2.4h11.2v11.2H2.4z M5.4 6.2v-.8h5.2v.8 M8 5.4v5.2 M7 10.6h2" },
  rectangle: { lines: "M2.2 4h11.6v8H2.2z" },
  ellipse: { lines: "M2 8a6 4.2 0 1 0 12 0a6 4.2 0 1 0 -12 0z" },
  line: { lines: "M3 13 13 3" },
  arrow: { lines: "M3 13 13 3 M7.4 3H13v5.6" },
  picture: { lines: `${FRAME} M2.4 11.4 6 7.8l2.5 2.5 1.9-1.9 3.2 3.1`, filled: dot(10.4, 6, 1) },
  table: { lines: `${FRAME} M2.4 6.4h11.2 M2.4 9.6h11.2 M6.4 3.4v9.2` },
  chart: { lines: "M2.6 2.4v11h11 M5.4 13.4V8.6 M8.4 13.4V4.8 M11.4 13.4V7" },
  graph: { lines: "M2.6 2.4v11h11 M5 10.4l2.4-3 2 1.6 3.6-5" },

  // Slides, screens, talking.
  newSlide: { lines: "M13.6 7.4V3H2.2v8.6h5.6 M11.4 9.8v4.4 M9.2 12h4.4" },
  present: { lines: "M2 2.8h12 M3 2.8v7.6h10V2.8 M8 10.4v1.8 M5.4 14 8 12.2l2.6 1.8" },
  play: { filled: "M4.8 3.2v9.6L12.6 8z", lines: "M4.8 3.2v9.6L12.6 8z" },
  blackScreen: { filled: FRAME, lines: FRAME },
  whiteScreen: { lines: FRAME },
  freeze: { lines: "M8 2v12 M2.8 5l10.4 6 M13.2 5 2.8 11 M6.4 3.2 8 4.6l1.6-1.4 M6.4 12.8 8 11.4l1.6 1.4" },
  timer: { lines: "M3 9a5 5 0 1 0 10 0a5 5 0 1 0 -10 0z M8 9V6.4 M6.4 2h3.2 M8 2v2" },
  reset: { lines: "M3.4 6A5.2 5.2 0 1 1 2.8 8.4 M3 2.6V6h3.4" },
  smaller: { lines: "M1.8 12.6 5.4 3.4 9 12.6 M3 9.6h4.8 M10.8 6h3.6" },
  larger: { lines: "M1.8 12.6 5.4 3.4 9 12.6 M3 9.6h4.8 M10.8 6h3.6 M12.6 4.2v3.6" },
  halves: { lines: `${FRAME} M8 3.4v9.2 M10 6h2 M10 8h2 M10 10h2` },
  rehearse: { lines: "M6 4.2a2 2 0 0 1 4 0v3.6a2 2 0 0 1-4 0z M3.6 7.8a4.4 4.4 0 0 0 8.8 0 M8 12.2v2" },
  secondScreen: { lines: "M5 5V2.8h9v6.4h-2.4 M2 5h9.6v7H2z M5 14h3.6" },
  swap: { lines: "M2.8 5.4h9.6 M9.8 2.8l2.6 2.6L9.8 8 M13.2 10.6H3.6 M6.2 8l-2.6 2.6 2.6 2.6" },
  help: { lines: "M2.2 8a5.8 5.8 0 1 0 11.6 0a5.8 5.8 0 1 0 -11.6 0z M6.3 6.4c0-1 .7-1.6 1.7-1.6s1.7.6 1.7 1.5c0 1.3-1.7 1.3-1.7 2.6", filled: dot(8, 11, 0.8) },
  laser: { lines: "M8 1.8v2 M8 12.2v2 M1.8 8h2 M12.2 8h2", filled: dot(8, 8, 2.2) },
  pen: { lines: "M2.6 13.4l1-3.6L10.8 2.6l2.6 2.6-7.2 7.2z M3.6 9.8l2.6 2.6" },
  eraser: { lines: "M6 13.4h7.6 M9.4 2.8l3.8 3.8-6.8 6.8H5l-2.6-2.6z M5.6 6.6l3.8 3.8" },

  // The state of an element.
  lock: { lines: "M3.8 7.4h8.4v6H3.8z M5.4 7.4V5.2a2.6 2.6 0 0 1 5.2 0v2.2" },
  unlock: { lines: "M3.8 7.4h8.4v6H3.8z M5.4 7.4V4.8a2.6 2.6 0 0 1 5-1" },
  eye: { lines: EYE },
  hidden: { lines: `${EYE} M3 13.4 13 2.6` },
  builds: { filled: "M8 2.2l1.7 3.7 4 .5-3 2.7.8 4L8 11.1l-3.5 2 .8-4-3-2.7 4-.5z" },

  // Files.
  newFile: { lines: `${SHEET} M8 7.4v4 M6 9.4h4` },
  file: { lines: SHEET },
  folder: { lines: "M2 3.6h4.2l1.5 1.7H14v7.5H2z" },
  import: { lines: "M8 2.4v7.2 M5 6.8l3 3 3-3 M2.6 10.4v3h10.8v-3" },
  layouts: { lines: `${FRAME} M2.4 6.2h11.2 M7 6.4v6.2` },
  library: { lines: "M2.6 3h2.6v10H2.6z M5.2 3h2.6v10H5.2z M9 3.6l2.4-.7 2.5 9.6-2.4.7z" },
  note: { lines: "M3 2.6h10v7.6L9.8 13.4H3z M13 10.2H9.8v3.2 M5.4 5.6h5.2 M5.4 8h3.4" },
  people: { lines: "M3.8 5.2a2.2 2.2 0 1 0 4.4 0a2.2 2.2 0 1 0 -4.4 0z M2 13c.2-2.6 1.7-4 4-4s3.8 1.4 4 4 M10.4 3.2a2.2 2.2 0 0 1 0 4 M11.4 9.3c1.6.4 2.5 1.7 2.6 3.7" },
} satisfies Record<string, Drawing>;

/** The name of an icon. */
export type IconName = keyof typeof drawings;

/** Every icon, by its name. */
export const ICONS: Record<IconName, Drawing> = drawings;
