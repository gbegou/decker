<!--
  The panel of one element selected on the canvas: its place and size, what belongs
  to its kind (the paragraphs of a text, the fill of a shape, the file of a picture,
  the rows of a table, the source of a formula, the numbers of a chart), and its builds.

  The fields are drawn from descriptions (slides/fields.ts). A change gives a changed
  copy, sent whole: `ChangeAttrs` for the place, `ChangeElement` for the kind,
  `FormatParagraphs` for the paragraphs (all of them at once).
-->
<script lang="ts">
  import type { Group } from "../../document/fields";
  import type { CellPlace } from "../../document/tables";
  import { keptRatio } from "../../slides/arrange";
  import { changeFields } from "../../slides/changes";
  import { providedColors } from "../../slides/colors";
  import { inGroup, onPage } from "../../slides/geometry";
  import type { ElementAttrs } from "../../wire/ElementAttrs";
  import type { Element } from "../../wire/Element";
  import type { ElementKind } from "../../wire/ElementKind";
  import type { PictureInfo } from "../../wire/PictureInfo";
  import type { Rect } from "../../wire/Rect";
  import type { Size } from "../../wire/Size";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import type { SlideParagraph } from "../../wire/SlideParagraph";
  import type { SlideShape } from "../../wire/SlideShape";
  import {
    CREDITS, SYMBOLS, FORMULA, OUTLINE, PARAGRAPHS, paragraphChanges, PICTURE, PLACE, REFERENCES, SHAPE, shapeChanged, shapeFields, TABLE, TEXT_BOX, TYPST, VIDEO,
  } from "../../slides/fields";
  import { say } from "../../words/words";
  import type { Offer } from "../../wire/Offer";
  import Fields from "../inspect/Fields.svelte";
  import Transparency from "../inspect/Transparency.svelte";
  import Formula from "../inspect/Formula.svelte";
  import Spoken from "../inspect/Spoken.svelte";
  import Builds from "./Builds.svelte";
  import CellPanel from "./CellPanel.svelte";
  import ChartTable from "./ChartTable.svelte";
  import type { PictureCalls } from "../../document/pictureInfo";
  import PictureCredit from "../inspect/PictureCredit.svelte";
  import PictureCut from "./PictureCut.svelte";

  interface Props {
    element: Element;
    /** Where the group it is in stands on the page; `null` for an element in no group. */
    group?: Rect | null;
    /** Whether it is on a layout or a theme, not on a slide. */
    onLayout?: boolean;
    /** How many clicks its slide has; `null` in a drawing of a document, which is never presented. */
    clicks: number | null;
    /** Runs a command on the element (it is the one selected). */
    run: (command: SlideCommand) => void;
    /** For a table: the cell the caret is in; `null` for none. */
    cell: CellPlace | null;
    /** The rank of the paragraph whose options are shown: that of the caret. */
    rank?: number;
    /** What is known of the pictures of the presentation: captions and credits. */
    pictures: PictureInfo[];
    /** Asks about a picture: the presentation or the drawing it is in. */
    calls: PictureCalls;
    /** Asks for the natural size of a picture. */
    measure: (source: string) => Promise<Size | null>;
    /** What can complete a name in a formula. */
    names?: (typed: string) => Promise<Offer[]>;
    /** Reads a formula written in LaTeX (see `Formula`). */
    latex?: (source: string) => Promise<string | null>;
    /** The words the PDF gives to a formula nobody described. */
    spoken: (source: string) => Promise<string | null>;
    /** Called when the person is done with a formula: the keyboard goes back to the canvas. */
    onwent?: () => void;
    /** Undo and redo, for the cells of a chart: Ctrl+Z there is about the last change made. */
    onundo: () => void;
    onredo: () => void;
  }
  let { element, group = null, onLayout = false, clicks, run, cell, rank = 0, pictures, calls, measure, names, latex, spoken, onwent, onundo, onredo }: Props = $props();

  let formula: Formula | undefined = $state();

  /** Whether a figure has a white plate when nobody chose: on a dark slide. */
  const themed = providedColors();
  const usualPlate = $derived(themed()?.dark === true && !onLayout);

  /** Gives the keyboard to the field of the formula; says whether there is one. */
  export function focusFormula(): boolean {
    formula?.focus();
    return formula !== undefined;
  }

  /** The fields of each kind that has some. */
  const KINDS: Partial<Record<ElementKind["type"], Group[]>> = {
    Text: TEXT_BOX,
    Shape: SHAPE,
    Picture: PICTURE,
    Table: TABLE,
    Formula: FORMULA,
    Typst: TYPST,
    Video: VIDEO,
    Outline: OUTLINE,
    References: REFERENCES,
    Credits: CREDITS,
    Symbols: SYMBOLS,
  };

  /** A paragraph with no options of its own: what an empty box shows. */
  const PLAIN: SlideParagraph = { text: [], align: null, bullet: null, numbers: null, start: null, mark: null, rtl: null, space_before: null, space_after: null, line_spacing: null, size: null, font: null, click: null };

  const kindFields = $derived(element.kind.type === "Shape" ? shapeFields(element.kind.value) : (KINDS[element.kind.type] ?? []));
  /** The paragraph of the caret in a text box or a shape, else the first: the options shown are its. */
  const paragraph = $derived.by((): SlideParagraph | null => {
    const kind = element.kind;
    if (kind.type !== "Text" && kind.type !== "Shape") return null;
    return kind.value.body.paragraphs[rank] ?? kind.value.body.paragraphs[0] ?? PLAIN;
  });

  /** Whether a width or a height typed changes the other too; on at first for pictures and videos. */
  // svelte-ignore state_referenced_locally
  let keepRatio = $state(element.kind.type === "Picture" || element.kind.type === "Video");

  /** The attributes with the rectangle in points of the page, which an element in a group has in fractions of it. */
  const placed = $derived(group ? { ...element.attrs, rect: onPage(element.attrs.rect, group) } : element.attrs);

  /** Sends changed attributes, the proportions kept when asked. */
  function changeAttrs(attrs: ElementAttrs): void {
    const kept = keepRatio ? keptRatio(placed.rect, attrs.rect) : attrs.rect;
    const rect = group ? inGroup(element.attrs.rect, kept, group) : kept;
    const command = changeFields({ type: "Attributes" }, element.attrs, { ...attrs, rect });
    if (command) run(command);
  }

  /** Sends what differs in a changed copy of the content of the element. */
  function changeKind(value: unknown): void {
    const command = changeFields({ type: "Content" }, element.kind, { type: element.kind.type, value });
    if (command) run(command);
  }

  /** Sends what the fields of the kind changed. */
  function changeFieldsOfKind(value: unknown): void {
    const kind = element.kind;
    changeKind(kind.type === "Shape" ? shapeChanged(kind.value, value as SlideShape) : value);
  }

  /** Sends what changed in the options of the paragraphs. */
  function changeParagraphs(changed: SlideParagraph): void {
    if (!paragraph) return;
    for (const change of paragraphChanges(paragraph, changed)) run({ type: "FormatParagraphs", value: change });
  }
</script>

<div class="panel" data-element-panel={element.id}>
  <Fields of={placed} groups={PLACE} onchange={changeAttrs} />
  <label class="keep"><input type="checkbox" data-keep-ratio bind:checked={keepRatio} /> {say("inspect.keepRatio")}</label>
  {#if element.kind.type === "Formula"}
    {@const box = element.kind}
    <Formula
      bind:this={formula}
      source={box.value.source}
      onchange={(source) => changeKind({ ...box.value, source })}
      ondone={() => onwent?.()}
      {names}
      {latex}
      looks="color"
    />
  {/if}
  {#if element.kind.type === "Typst"}
    {@const box = element.kind.value}
    <ChartTable source={box.source} onchange={(source) => changeKind({ ...box, source })} {onundo} {onredo} />
  {/if}
  {#if kindFields.length > 0}
    <Fields of={element.kind.value} groups={kindFields} onchange={changeFieldsOfKind} />
  {/if}
  {#if element.kind.type === "Formula"}
    {@const box = element.kind.value}
    <Spoken alt={box.alt} source={box.source} {spoken} onchange={(alt) => changeKind({ ...box, alt })} />
  {/if}
  {#if element.kind.type === "Table"}
    {@const table = element.kind.value.table}
    <div class="table">
      <span>{say("inspect.rows", { count: table.rows.length })}</span>
      <button type="button" onclick={() => run({ type: "InsertRow", value: { at: table.rows.length } })}>{say("inspect.addRow")}</button>
      <button
        type="button"
        aria-label={say("inspect.removeRow")}
        disabled={table.rows.length < 2}
        onclick={() => run({ type: "RemoveRow", value: { row: table.rows.length - 1 } })}
      >
        {say("inspect.removeLast")}
      </button>
      <span>{say("inspect.columns", { count: table.columns.length })}</span>
      <button type="button" onclick={() => run({ type: "InsertColumn", value: { at: table.columns.length } })}>{say("inspect.addColumn")}</button>
      <button
        type="button"
        aria-label={say("inspect.removeColumn")}
        disabled={table.columns.length < 2}
        onclick={() => run({ type: "RemoveColumn", value: { column: table.columns.length - 1 } })}
      >
        {say("inspect.removeLast")}
      </button>
    </div>
    <CellPanel box={element.kind.value} {cell} {run} />
  {:else if element.kind.type === "Picture"}
    {@const picture = element.kind.value}
    <label class="keep" data-tip={say("picture.plateHint")}>
      <input
        type="checkbox"
        data-plate
        checked={picture.plate ?? usualPlate}
        onchange={(event) => {
          const on = event.currentTarget.checked;
          changeKind({ ...picture, plate: on === usualPlate ? null : on });
        }}
      />
      {say("picture.plate")}
    </label>
    <label class="keep">
      {say("fields.transparency")}
      <Transparency
        seen={(picture.opacity ?? 1) * 100}
        onchange={(seen) => changeKind({ ...picture, opacity: seen >= 100 ? null : Math.round(seen) / 100 })}
      />
    </label>
    <PictureCredit
      file={picture.picture.source}
      {pictures}
      printed={picture.picture.caption}
      credit={picture.picture.credit}
      onSlide={clicks !== null}
      alt={picture.picture.alt}
      {calls}
      onchange={(info) => run({ type: "SetPictureInfo", value: info })}
      oncaption={(shown) => run({ type: "ShowPictureCaption", value: shown })}
      oncredit={(credit) => changeKind({ ...picture, picture: { ...picture.picture, credit } })}
    />
    <PictureCut box={picture} {measure} {run} />
  {/if}
  {#if paragraph}
    <Fields of={paragraph} groups={PARAGRAPHS} onchange={changeParagraphs} />
  {/if}
  {#if clicks !== null}<Builds {element} {clicks} {run} />{/if}
</div>

<style>
  .panel {
    /* Not a flex column, for its fieldsets: see controls.css. */
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }
  .keep {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: -10px;
  }
  .table {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  /* How many there are is over the two buttons: beside them it leaves no room for longer words than the English ones. */
  .table > span {
    grid-column: 1 / -1;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
</style>
