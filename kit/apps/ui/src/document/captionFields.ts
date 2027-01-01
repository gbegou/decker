// The options of captions, numbered titles and references in the panel Document and layout.
//
// The same options are given twice: for the whole document, and for one kind of thing, whose kinds
// decker lists (`KindSample`), so that a new kind has them without a change here. See
// docs/dev/architecture/captions-and-references.md.

import type { CaptionHas } from "../wire/CaptionHas";
import type { CaptionOptions } from "../wire/CaptionOptions";
import type { Layout } from "../wire/Layout";
import type { ReferenceOptions } from "../wire/ReferenceOptions";
import type { Words } from "../words/en";
import type { Field, Group } from "./fields";

/** A choice left to what comes after: to the document for a kind, to decker for the document. */
const AUTO = (kind: string | null) => ({ value: "auto", words: kind === null ? ("layout.auto" as const) : ("layout.asDocument" as const) });

/** The groups that change with the kind. */
export const CAPTION_GROUPS: readonly (keyof Words)[] = ["layout.captions", "layout.references"];

/** What a kind of figure has: everything. */
const EVERYTHING: CaptionHas = { label: true, text: true, position: true, lines: true, reference: true };

/**
 * The options of the captions and the references, for the whole document (`null`) or for the kind of this key, which
 * has what `has` says.
 */
export function captionGroups(kind: string | null, has: CaptionHas = EVERYTHING): Group[] {
  const of = (table: string) => (kind === null ? table : `${table}.kinds.${kind}`);
  const captions = of("captions");
  const references = of("references");
  const auto = AUTO(kind);
  const names: Field[] = [
    { kind: "text", path: `${captions}.name`, words: "layout.kindName", hint: "layout.automatic", short: true },
    { kind: "text", path: `${captions}.plural_name`, words: "layout.kindPlural", hint: "layout.automatic", short: true },
    { kind: "text", path: `${captions}.short_name`, words: "layout.kindShortName", hint: "layout.automatic", short: true },
    { kind: "text", path: `${captions}.short_plural_name`, words: "layout.kindShortPlural", hint: "layout.automatic", short: true },
  ];
  const label: Field[] = [
    {
      kind: "choice",
      path: `${captions}.label`,
      words: "layout.captionLabel",
      choices: [
        auto,
        { value: "word", words: "form.full" },
        { value: "short", words: "form.short" },
        { value: "number", words: "form.number" },
        { value: "none", words: "layout.captionLabelNone" },
      ],
    },
    {
      kind: "choice",
      path: `${captions}.style`,
      words: "layout.nameStyle",
      choices: [
        auto,
        { value: "plain", words: "layout.nameStylePlain" },
        { value: "bold", words: "layout.nameStyleBold" },
        { value: "italic", words: "layout.nameStyleItalic" },
        { value: "small-caps", words: "layout.nameStyleSmallCaps" },
        { value: "capitals", words: "layout.nameStyleCapitals" },
      ],
    },
  ];
  const separator: Field = {
    kind: "choice",
    path: `${captions}.separator`,
    words: "layout.separator",
    choices: [
      auto,
      { value: "period", words: "layout.separatorPeriod" },
      { value: "colon", words: "layout.separatorColon" },
      { value: "en-dash", words: "layout.separatorEnDash" },
      { value: "em-dash", words: "layout.separatorEmDash" },
      { value: "space", words: "layout.separatorSpace" },
      { value: "line-break", words: "layout.separatorLineBreak" },
    ],
  };
  const position: Field = {
    kind: "choice",
    path: `${captions}.position`,
    words: "layout.captionPosition",
    choices: [auto, { value: "above", words: "layout.captionAbove" }, { value: "below", words: "layout.captionBelow" }],
  };
  const align: Field = {
    kind: "choice",
    path: `${captions}.align`,
    words: "layout.captionAlign",
    choices: [
      auto,
      { value: "one-line", words: "layout.captionAlignOneLine" },
      { value: "centered", words: "layout.captionAlignCentered" },
      { value: "left", words: "layout.captionAlignLeft" },
      { value: "justified", words: "layout.captionAlignJustified" },
    ],
  };
  // A kind without a size of its own has that of the document: its field is empty.
  const size: Field = { kind: "decimal", path: `${captions}.size`, words: "layout.captionSize", min: 0.5, max: 2, nullable: kind !== null };
  const inText: Field[] = [
    {
      kind: "choice",
      path: `${references}.form`,
      words: "layout.referenceForm",
      choices: [
        auto,
        { value: "full", words: "form.full" },
        { value: "short", words: "form.short" },
        { value: "number", words: "form.number" },
        { value: "parens", words: "form.parens" },
        { value: "title", words: "form.title" },
      ],
    },
    {
      kind: "choice",
      path: `${references}.page`,
      words: "layout.referencePage",
      choices: [auto, { value: "yes", words: "layout.referencePageYes" }, { value: "no", words: "layout.referencePageNo" }],
    },
    {
      kind: "choice",
      path: `${references}.capitals`,
      words: "layout.referenceCapitals",
      choices: [auto, { value: "always", words: "layout.referenceCapitalsAlways" }, { value: "sentence-start", words: "layout.referenceCapitalsStart" }],
    },
  ];
  const whole: Field[] = [
    { kind: "check", path: "references.no_break", words: "layout.referenceNoBreak" },
    { kind: "check", path: "references.links", words: "layout.referenceLinks" },
  ];
  return [
    {
      title: "layout.captions",
      said: true,
      fields: [
        ...(kind === null ? [] : names),
        ...(has.label ? label : []),
        ...(has.label && has.text ? [separator] : []),
        // The title of a theorem and the number of an equation are in lines of text, and have a size all the same.
        ...(has.label ? [size] : []),
        ...(has.position ? [position] : []),
        ...(has.lines ? [align] : []),
      ],
    },
    { title: "layout.references", said: true, fields: [...(has.reference ? inText : []), ...(kind === null ? whole : [])] },
  ];
}

/** What a kind that says nothing has. */
const NO_CAPTION: CaptionOptions = { name: "", short_name: "", plural_name: "", short_plural_name: "", label: "auto", separator: "auto", style: "auto", size: 0, position: "auto", align: "auto" };
const NO_REFERENCE: ReferenceOptions = { form: "auto", page: "auto", capitals: "auto" };

/** A layout where a kind has all its options, for its fields to show. */
export function withKind(layout: Layout, kind: string | null): Layout {
  if (kind === null) return layout;
  const copy = structuredClone(layout);
  const caption = { ...NO_CAPTION, ...copy.captions.kinds[kind] };
  // An empty field stands for the size of the document, which the file writes 0.
  copy.captions.kinds[kind] = { ...caption, size: caption.size || (null as unknown as number) };
  copy.references.kinds[kind] = { ...NO_REFERENCE, ...copy.references.kinds[kind] };
  return copy;
}

/** The layout to keep of one that `withKind` gave and a person changed: a kind that was not there and says nothing goes. */
export function withoutKind(changed: Layout, before: Layout, kind: string | null): Layout {
  if (kind === null) return changed;
  const copy = structuredClone(changed);
  const caption = copy.captions.kinds[kind];
  if (caption) caption.size ??= 0;
  const empty = (one: unknown, none: unknown) => JSON.stringify(one) === JSON.stringify(none);
  const ordered = { ...NO_CAPTION, ...caption };
  if (!before.captions.kinds[kind] && empty(ordered, NO_CAPTION)) delete copy.captions.kinds[kind];
  if (!before.references.kinds[kind] && empty({ ...NO_REFERENCE, ...copy.references.kinds[kind] }, NO_REFERENCE)) delete copy.references.kinds[kind];
  return copy;
}

/** The kinds that have something of their own in a layout, which the list of kinds marks. */
export function changedKinds(layout: Layout): Set<string> {
  const said = (options: object | undefined) => Object.values(options ?? {}).some((value) => value !== "auto" && value !== "" && value !== 0);
  const keys = [...Object.keys(layout.captions.kinds), ...Object.keys(layout.references.kinds)];
  return new Set(keys.filter((key) => said(layout.captions.kinds[key]) || said(layout.references.kinds[key])));
}

/** The field of an option of a kind, `captions.kinds.table.label`, with its key; `null` for another path. */
export function kindField(path: string): { kind: string; group: Group; field: Field } | null {
  const kind = /^(?:captions|references)\.kinds\.([^.]+)\./.exec(path)?.[1];
  if (kind === undefined) return null;
  for (const group of captionGroups(kind)) {
    const field = group.fields.find((one) => one.path === path);
    if (field) return { kind, group, field };
  }
  return null;
}

/** Whether the captions or the references of a layout are not those of another, for any kind. */
export const captionsDiffer = (title: string, layout: object, usual: object): boolean => {
  const table = title === "layout.captions" ? "captions" : "references";
  const written = (of: object): string => JSON.stringify((of as Partial<Layout>)[table] ?? null);
  return written(layout) !== written(usual);
};
