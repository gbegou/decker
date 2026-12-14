<!--
  The panel of what is selected: a formula in a line, an equation, a citation, a
  reference, a figure, the table the caret is in. It shows the fields of the thing and changes it as they are edited.

  Which panel shows is decided by the selection the session describes
  (`document.shown`): an atom of a text, or a block selected as a whole. For a block
  the panel asks the session for the block as it is now.
-->
<script lang="ts">
  import type { OpenDocument } from "../document/open.svelte";
  import { isDrawing } from "../document/drawing";
  import { THEOREMS } from "../document/shapes";
  import { cellOf } from "../document/tables";
  import type { Align } from "../wire/Align";
  import type { Block } from "../wire/Block";
  import type { CitationForm } from "../wire/CitationForm";
  import type { ReferenceForm } from "../wire/ReferenceForm";
  import type { Words } from "../words/en";
  import { say } from "../words/words";
  import Formula from "./inspect/Formula.svelte";
  import IndexPanel from "./inspect/IndexPanel.svelte";
  import RawPanel from "./inspect/RawPanel.svelte";

  interface Props {
    document: OpenDocument;
    /** Called when the person is done in a field: the keyboard goes back to the pages. */
    onwent?: () => void;
    /** Opens a drawing of a figure on the canvas; without it, drawings have no button. */
    ondrawing?: (source: string) => void;
  }
  let { document, onwent, ondrawing }: Props = $props();

  const atom = $derived(document.shown?.atom ?? null);
  const selection = $derived(document.shown?.selection ?? null);
  /** The cell of a table the caret is in, if it is in one. */
  const cell = $derived(cellOf(selection));
  /** Whether the caret is in the words of a theorem, which has a panel. */
  const inTheorem = $derived(document.shown?.shape?.type === "Theorem");
  /** The id of the block the panel is about: one selected as a whole, or the table or
      the figure the caret is in (in a cell, in a caption). Ordinary text has no panel:
      its block is not asked for at every letter typed. */
  const blockId = $derived(
    selection?.type === "Block"
      ? selection.value
      : selection?.type === "Text" && (selection.value.focus.part.type !== "Body" || inTheorem)
        ? selection.value.focus.block
        : null,
  );

  /** The selected block, as the session last gave it. */
  let block: Block | null = $state(null);
  // Asked again when another block is selected, and after every change.
  $effect(() => {
    void document.revision;
    const asked = changes;
    if (blockId === null) block = null;
    else {
      void document.block(blockId).then((found) => {
        // An answer asked for before the last change made here shows the block as it
        // was before it: it is dropped, and the answer that follows the change is
        // awaited (see `changeBlock`).
        if (asked === changes) block = found;
      });
    }
  });

  /** How many changes of a block were made in this panel. */
  let changes = 0;

  /** The field of the formula, to give it the keyboard. */
  let formula: Formula | undefined = $state();

  /** The field of the code of a block of code, to give it the keyboard. */
  let codeField: HTMLTextAreaElement | undefined = $state();
  /** The panels of raw Typst and of an index mark, to give them the keyboard. */
  let rawPanel: RawPanel | undefined = $state();
  let indexPanel: IndexPanel | undefined = $state();

  /** Whether a panel with a field to give the keyboard to shows. */
  const hasField = (): boolean => Boolean(formula || codeField || rawPanel || indexPanel);

  /** Whether the keyboard is wanted in the panel as soon as its field is there. */
  let wanted = false;

  /**
   * Gives the keyboard to the field of the formula, now or as soon as it shows (the
   * panel of something just inserted appears a moment after it is asked for).
   */
  export function focusSoon(): void {
    wanted = true;
    if (hasField()) take();
  }

  function take(): void {
    wanted = false;
    formula?.focus();
    codeField?.focus();
    rawPanel?.focus();
    indexPanel?.focus();
  }

  // Runs when the field of the formula appears.
  $effect(() => {
    if (hasField() && wanted) take();
  });

  const citationForms: Record<CitationForm, keyof Words> = {
    Parenthetical: "citation.parenthetical",
    Narrative: "citation.narrative",
    YearOnly: "citation.yearOnly",
  };
  const aligns: Record<Align, keyof Words> = {
    Left: "table.left",
    Center: "table.center",
    Right: "table.right",
  };
  const referenceForms: Record<ReferenceForm, keyof Words> = {
    Full: "reference.full",
    Number: "reference.number",
    Page: "reference.page",
  };

  /** Changes fields of the selected block: `change` gets a copy to modify. */
  function changeBlock(change: (copy: Block) => void): void {
    if (!block) return;
    // A deep copy: the block shown must not change before the session says so.
    const copy = structuredClone($state.snapshot(block)) as Block;
    change(copy);
    const before = block;
    // Shown at once, without waiting for the session to say so: a second change made
    // right after the first (two fields filled one after the other) must start from
    // the first, not from the block as it was.
    block = copy;
    changes += 1;
    if (JSON.stringify(copy.kind) !== JSON.stringify(before.kind)) {
      document.run({ type: "ChangeBlock", value: { block: copy.id, kind: copy.kind } });
    }
    if (JSON.stringify(copy.attrs) !== JSON.stringify(before.attrs)) {
      document.run({ type: "ChangeAttrs", value: { block: copy.id, attrs: copy.attrs } });
    }
  }
</script>

<section class="inspector" aria-label={say("inspector.title")}>
  {#if atom?.type === "Math"}
    <h2>{say("inspector.formula")}</h2>
    <Formula
      bind:this={formula}
      source={atom.value.source}
      onchange={(source) => document.input({ type: "SetAtom", value: { type: "Math", value: { source } } })}
      ondone={() => onwent?.()}
    />
  {:else if atom?.type === "Citation"}
    {@const citation = atom.value}
    <h2>{say("inspector.citation")}</h2>
    <p class="keys">{citation.items.map((item) => item.key).join(", ")}</p>
    <label>
      <span>{say("citation.form")}</span>
      <select
        value={citation.form}
        onchange={(event) => {
          const form = event.currentTarget.value as CitationForm;
          document.input({ type: "SetAtom", value: { type: "Citation", value: { ...citation, form } } });
          onwent?.();
        }}
      >
        {#each Object.entries(citationForms) as [form, words]}
          <option value={form}>{say(words)}</option>
        {/each}
      </select>
    </label>
    {#each citation.items as item, rank}
      <label>
        <span>{say("citation.locator", { key: item.key })}</span>
        <input
          value={item.locator}
          placeholder={say("citation.locatorHint")}
          onchange={(event) => {
            const items = citation.items.map((other, at) =>
              at === rank ? { ...other, locator: event.currentTarget.value } : other,
            );
            document.input({ type: "SetAtom", value: { type: "Citation", value: { ...citation, items } } });
          }}
        />
      </label>
    {/each}
  {:else if atom?.type === "Reference"}
    {@const reference = atom.value}
    <h2>{say("inspector.reference")}</h2>
    <p class="keys">{reference.label}</p>
    <label>
      <span>{say("reference.form")}</span>
      <select
        value={reference.form}
        onchange={(event) => {
          const form = event.currentTarget.value as ReferenceForm;
          document.input({ type: "SetAtom", value: { type: "Reference", value: { ...reference, form } } });
          onwent?.();
        }}
      >
        {#each Object.entries(referenceForms) as [form, words]}
          <option value={form}>{say(words)}</option>
        {/each}
      </select>
    </label>
  {:else if atom?.type === "IndexMark"}
    <IndexPanel
      bind:this={indexPanel}
      entry={atom.value.entry}
      onchange={(entry) => document.input({ type: "SetAtom", value: { type: "IndexMark", value: { entry } } })}
      ondone={() => onwent?.()}
    />
  {:else if block?.kind.type === "Raw"}
    <RawPanel
      bind:this={rawPanel}
      raw={block.kind.value}
      onchange={(raw) =>
        changeBlock((copy) => {
          if (copy.kind.type === "Raw") copy.kind.value = raw;
        })}
    />
  {:else if block?.kind.type === "Equation"}
    {@const equation = block.kind.value}
    <h2>{say("inspector.equation")}</h2>
    <Formula
      bind:this={formula}
      source={equation.source}
      onchange={(source) =>
        changeBlock((copy) => {
          if (copy.kind.type === "Equation") copy.kind.value.source = source;
        })}
      ondone={() => onwent?.()}
    />
    <label class="check">
      <input
        type="checkbox"
        checked={equation.numbered}
        onchange={(event) =>
          changeBlock((copy) => {
            if (copy.kind.type === "Equation") copy.kind.value.numbered = event.currentTarget.checked;
          })}
      />
      <span>{say("equation.numbered")}</span>
    </label>
    <label>
      <span>{say("block.label")}</span>
      <input
        value={block.attrs.label ?? ""}
        placeholder={say("block.labelHint")}
        spellcheck="false"
        onchange={(event) =>
          changeBlock((copy) => {
            copy.attrs.label = event.currentTarget.value.trim() || null;
          })}
      />
    </label>
  {:else if block?.kind.type === "Table" && cell}
    {@const table = block.kind.value}
    {@const column = table.columns[cell.column]}
    <h2>{say("inspector.table")}</h2>
    {#if column}
      <label>
        <span>{say("table.align")}</span>
        <select
          value={column.align}
          onchange={(event) => {
            const align = event.currentTarget.value as Align;
            document.run({
              type: "SetColumn",
              value: { block: cell.block, column: cell.column, to: { ...column, align } },
            });
            onwent?.();
          }}
        >
          {#each Object.entries(aligns) as [align, words]}
            <option value={align}>{say(words)}</option>
          {/each}
        </select>
      </label>
    {/if}
    <label>
      <span>{say("table.headerRows")}</span>
      <input
        type="number"
        min="0"
        max={table.rows.length}
        value={table.header_rows}
        onchange={(event) =>
          document.run({
            type: "SetHeaderRows",
            value: { block: cell.block, rows: Number(event.currentTarget.value) },
          })}
      />
    </label>
  {:else if block?.kind.type === "Code"}
    {@const code = block.kind.value}
    <h2>{say("inspector.code")}</h2>
    <label>
      <span>{say("code.language")}</span>
      <input
        value={code.language}
        placeholder={say("code.languageHint")}
        spellcheck="false"
        onchange={(event) =>
          changeBlock((copy) => {
            if (copy.kind.type === "Code") copy.kind.value.language = event.currentTarget.value.trim();
          })}
      />
    </label>
    <label>
      <span>{say("code.source")}</span>
      <!-- Tab in the code would leave the field; code is indented with spaces here. -->
      <textarea
        bind:this={codeField}
        class="code"
        rows="12"
        spellcheck="false"
        value={code.source}
        onchange={(event) =>
          changeBlock((copy) => {
            if (copy.kind.type === "Code") copy.kind.value.source = event.currentTarget.value;
          })}
      ></textarea>
    </label>
  {:else if block?.kind.type === "Theorem"}
    {@const theorem = block.kind.value}
    <h2>{say("inspector.theorem")}</h2>
    <label>
      <span>{say("theorem.kind")}</span>
      <select
        value={theorem.kind}
        onchange={(event) => {
          changeBlock((copy) => {
            if (copy.kind.type === "Theorem") copy.kind.value.kind = event.currentTarget.value;
          });
          onwent?.();
        }}
      >
        {#each THEOREMS as kind}
          <option value={kind}>{say(`shape.${kind}`)}</option>
        {/each}
        <!-- A kind of one's own, written in the source, is kept as it is. -->
        {#if !THEOREMS.some((kind) => kind === theorem.kind)}
          <option value={theorem.kind}>{theorem.kind}</option>
        {/if}
      </select>
    </label>
    <label>
      <span>{say("theorem.name")}</span>
      <input
        value={theorem.name}
        placeholder={say("theorem.nameHint")}
        onchange={(event) =>
          changeBlock((copy) => {
            if (copy.kind.type === "Theorem") copy.kind.value.name = event.currentTarget.value.trim();
          })}
      />
    </label>
    <label>
      <span>{say("block.label")}</span>
      <input
        value={block.attrs.label ?? ""}
        placeholder={say("theorem.labelHint")}
        spellcheck="false"
        onchange={(event) =>
          changeBlock((copy) => {
            copy.attrs.label = event.currentTarget.value.trim() || null;
          })}
      />
    </label>
  {:else if block?.kind.type === "Figure"}
    {@const figure = block.kind.value}
    <h2>{say("inspector.figure")}</h2>
    {#each figure.pictures as picture, rank}
      <p class="keys">{picture.source}</p>
      {#if ondrawing && isDrawing(picture.source)}
        <button type="button" class="drawing" data-action="edit-drawing" onclick={() => ondrawing(picture.source)}>
          {say("editDrawing")}
        </button>
      {/if}
      <label>
        <span>{say("figure.alt")}</span>
        <input
          value={picture.alt}
          onchange={(event) =>
            changeBlock((copy) => {
              const changed = copy.kind.type === "Figure" ? copy.kind.value.pictures[rank] : undefined;
              if (changed) changed.alt = event.currentTarget.value;
            })}
        />
      </label>
    {/each}
    <label>
      <span>{say("figure.width")}</span>
      <input
        type="number"
        min="5"
        max="100"
        step="5"
        value={figure.width === null ? "" : Math.round(figure.width * 100)}
        placeholder={say("figure.widthHint")}
        onchange={(event) =>
          changeBlock((copy) => {
            // An empty field gives the width back to the layout.
            const percent = event.currentTarget.valueAsNumber;
            if (copy.kind.type === "Figure") {
              copy.kind.value.width = Number.isFinite(percent) ? Math.min(Math.max(percent, 5), 100) / 100 : null;
            }
          })}
      />
    </label>
    <label>
      <span>{say("block.label")}</span>
      <input
        value={block.attrs.label ?? ""}
        placeholder={say("figure.labelHint")}
        spellcheck="false"
        onchange={(event) =>
          changeBlock((copy) => {
            copy.attrs.label = event.currentTarget.value.trim() || null;
          })}
      />
    </label>
  {:else}
    <h2>{say("inspector.title")}</h2>
    <p class="empty">{say("inspector.empty")}</p>
  {/if}
</section>

<style>
  .inspector {
    display: flex;
    flex-direction: column;
    gap: 10px;
    height: 100%;
    box-sizing: border-box;
    padding: 10px;
    overflow: auto;
    background: var(--panel);
  }
  .drawing {
    align-self: flex-start;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--ink);
    padding: 3px 10px;
    cursor: pointer;
  }
  .inspector :global(h2) {
    margin: 0;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  .inspector :global(label) {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .inspector :global(label.check) {
    flex-direction: row;
    align-items: center;
  }
  .inspector :global(label > span) {
    color: var(--ink-soft);
  }
  .inspector :global(textarea.code) {
    padding: 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: #1d2230;
    font-family: ui-monospace, "SF Mono", Menlo, Consolas, monospace;
    font-size: 12px;
    resize: vertical;
    white-space: pre;
  }
  .inspector :global(input:not([type])),
  .inspector :global(input[type="number"]),
  .inspector :global(select) {
    height: 26px;
    padding: 0 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: #1d2230;
    font: inherit;
  }
  .keys {
    margin: 0;
    font-family: ui-monospace, "SF Mono", Menlo, Consolas, monospace;
  }
  .empty {
    margin: 0;
    color: var(--ink-soft);
  }
</style>
