<!--
  The panel of one element selected on the canvas: its place and size, what belongs
  to its kind (the paragraphs of a text, the fill of a shape, the file of a picture,
  the rows of a table, the source of a formula), and its builds.

  The fields are drawn from descriptions (slides/fields.ts). A change gives a changed
  copy, sent whole: `ChangeAttrs` for the place, `ChangeElement` for the kind,
  `FormatParagraphs` for the paragraphs (all of them at once).
-->
<script lang="ts">
  import type { Group } from "../../document/fields";
  import type { Element } from "../../wire/Element";
  import type { ElementKind } from "../../wire/ElementKind";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import type { SlideParagraph } from "../../wire/SlideParagraph";
  import { FORMULA, PARAGRAPHS, paragraphChanges, PICTURE, PLACE, SHAPE, TABLE, TEXT_BOX, TYPST } from "../../slides/fields";
  import { say } from "../../words/words";
  import Fields from "../inspect/Fields.svelte";
  import Builds from "./Builds.svelte";

  interface Props {
    element: Element;
    /** How many clicks its slide has. */
    clicks: number;
    /** Runs a command on the element (it is the one selected). */
    run: (command: SlideCommand) => void;
  }
  let { element, clicks, run }: Props = $props();

  /** The fields of each kind that has some. */
  const KINDS: Partial<Record<ElementKind["type"], Group[]>> = {
    Text: TEXT_BOX,
    Shape: SHAPE,
    Picture: PICTURE,
    Table: TABLE,
    Formula: FORMULA,
    Typst: TYPST,
  };

  /** A paragraph with no options of its own: what an empty box shows. */
  const PLAIN: SlideParagraph = { text: [], align: "Left", bullet: null, size: null, font: null };

  const kindFields = $derived(KINDS[element.kind.type] ?? []);
  /** The first paragraph of a text box or a shape: the options shown are its. */
  const paragraph = $derived.by((): SlideParagraph | null => {
    const kind = element.kind;
    if (kind.type !== "Text" && kind.type !== "Shape") return null;
    return kind.value.body.paragraphs[0] ?? PLAIN;
  });

  /** Sends a changed copy of the content of the element. */
  function changeKind(value: unknown): void {
    run({ type: "ChangeElement", value: { type: element.kind.type, value } as ElementKind });
  }

  /** Sends what changed in the options of the paragraphs. */
  function changeParagraphs(changed: SlideParagraph): void {
    if (!paragraph) return;
    for (const change of paragraphChanges(paragraph, changed)) run({ type: "FormatParagraphs", value: change });
  }
</script>

<div class="panel" data-element-panel={element.id}>
  <Fields of={element.attrs} groups={PLACE} onchange={(attrs) => run({ type: "ChangeAttrs", value: attrs })} />
  {#if kindFields.length > 0}
    <Fields of={element.kind.value} groups={kindFields} onchange={changeKind} />
  {/if}
  {#if element.kind.type === "Table"}
    {@const table = element.kind.value.table}
    <div class="table">
      <span>{say("inspect.rows", { count: table.rows.length })}</span>
      <button type="button" onclick={() => run({ type: "InsertRow", value: { at: table.rows.length } })}>{say("inspect.addRow")}</button>
      <button type="button" disabled={table.rows.length < 2} onclick={() => run({ type: "RemoveRow", value: { row: table.rows.length - 1 } })}>
        {say("inspect.removeRow")}
      </button>
      <span>{say("inspect.columns", { count: table.columns.length })}</span>
      <button type="button" onclick={() => run({ type: "InsertColumn", value: { at: table.columns.length } })}>{say("inspect.addColumn")}</button>
      <button
        type="button"
        disabled={table.columns.length < 2}
        onclick={() => run({ type: "RemoveColumn", value: { column: table.columns.length - 1 } })}
      >
        {say("inspect.removeColumn")}
      </button>
    </div>
  {/if}
  {#if paragraph}
    <Fields of={paragraph} groups={PARAGRAPHS} onchange={changeParagraphs} />
  {/if}
  <Builds {element} {clicks} {run} />
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .table {
    display: grid;
    grid-template-columns: 1fr auto auto;
    align-items: center;
    gap: 6px;
  }
  button {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
    padding: 3px 8px;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
