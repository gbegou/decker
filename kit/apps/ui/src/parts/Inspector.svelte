<!--
  The panel of what is selected: a formula in a line, an equation, a citation, a
  reference. It shows the fields of the thing and changes it as they are edited.

  Which panel shows is decided by the selection the session describes
  (`document.shown`): an atom of a text, or a block selected as a whole. For a block
  the panel asks the session for the block as it is now.
-->
<script lang="ts">
  import type { OpenDocument } from "../document/open.svelte";
  import type { Block } from "../wire/Block";
  import type { CitationForm } from "../wire/CitationForm";
  import type { ReferenceForm } from "../wire/ReferenceForm";
  import type { Words } from "../words/en";
  import { say } from "../words/words";
  import Formula from "./inspect/Formula.svelte";

  interface Props {
    document: OpenDocument;
    /** Called when the person is done in a field: the keyboard goes back to the pages. */
    onwent?: () => void;
  }
  let { document, onwent }: Props = $props();

  const atom = $derived(document.shown?.atom ?? null);
  const selection = $derived(document.shown?.selection ?? null);
  /** The id of the block that is selected as a whole, if one is. */
  const blockId = $derived(selection?.type === "Block" ? selection.value : null);

  /** The selected block, as the session last gave it. */
  let block: Block | null = $state(null);
  // Asked again when another block is selected, and after every change.
  $effect(() => {
    void document.revision;
    if (blockId === null) block = null;
    else void document.block(blockId).then((found) => (block = found));
  });

  /** The field of the formula, to give it the keyboard. */
  let formula: Formula | undefined = $state();

  /** Whether the keyboard is wanted in the panel as soon as its field is there. */
  let wanted = false;

  /**
   * Gives the keyboard to the field of the formula, now or as soon as it shows (the
   * panel of something just inserted appears a moment after it is asked for).
   */
  export function focusSoon(): void {
    wanted = true;
    if (formula) take();
  }

  function take(): void {
    wanted = false;
    formula?.focus();
  }

  // Runs when the field of the formula appears.
  $effect(() => {
    if (formula && wanted) take();
  });

  const citationForms: Record<CitationForm, keyof Words> = {
    Parenthetical: "citation.parenthetical",
    Narrative: "citation.narrative",
    YearOnly: "citation.yearOnly",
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
    if (JSON.stringify(copy.kind) !== JSON.stringify(block.kind)) {
      document.run({ type: "ChangeBlock", value: { block: copy.id, kind: copy.kind } });
    }
    if (JSON.stringify(copy.attrs) !== JSON.stringify(block.attrs)) {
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
  h2 {
    margin: 0;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  label.check {
    flex-direction: row;
    align-items: center;
  }
  label > span {
    color: var(--ink-soft);
  }
  input:not([type]),
  select {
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
