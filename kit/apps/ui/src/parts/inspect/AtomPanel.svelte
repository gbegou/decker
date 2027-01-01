<!--
  The panel of what is selected in a line of text: a formula, a citation, a reference, an
  acronym, an index mark. Shared by a document and the text of a slide: it is given the
  atom, and gives it back changed.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import { ACRONYM_FORMS, CITATION_FORMS, labelsOf, REFERENCE_FORMS } from "../../document/atoms";
  import type { AcronymForm } from "../../wire/AcronymForm";
  import type { CitationForm } from "../../wire/CitationForm";
  import type { FormSample } from "../../wire/FormSample";
  import type { InlineKind } from "../../wire/InlineKind";
  import type { Offer } from "../../wire/Offer";
  import type { Reference } from "../../wire/Reference";
  import type { ReferenceForm } from "../../wire/ReferenceForm";
  import type { Words } from "../../words/en";
  import { say } from "../../words/words";
  import type { Spelled } from "../../wire/Spelled";
  import type { EntrySummary } from "../../wire/EntrySummary";
  import SummaryText from "../library/SummaryText.svelte";
  import Formula from "./Formula.svelte";
  import IndexPanel from "./IndexPanel.svelte";

  interface Props {
    atom: InlineKind;
    /** Called with the atom as it is to become. */
    onchange: (atom: InlineKind) => void;
    /** Called when the person is done: the keyboard goes back to the text. */
    ondone: () => void;
    /** Reads a formula written in LaTeX (see `Formula`). */
    latex?: (source: string) => Promise<string | null>;
    /** What can complete a name in a formula. */
    names?: (typed: string) => Promise<Offer[]>;
    /** Whether a formula can have a color and be displayed: on a slide. */
    looks?: boolean;
    /** What a reference prints in each form it can have, in the language of the text. */
    examples?: (reference: Reference) => Promise<FormSample[]>;
    /** What is known of the entries cited, and how their formulas are drawn. */
    library?: { summaries: (keys: string[]) => Promise<EntrySummary[]>; draw: (symbols: Spelled[]) => Promise<(string | null)[]> };
  }
  let { atom: given, onchange, ondone, names, latex, looks = false, library, examples }: Props = $props();
  /**
   * The atom with the changes made here, until the session gives it back: the page of a second entry
   * cited, typed right after that of the first, starts from it, or it would undo it.
   */
  let atom = $derived(given);
  function change(changed: InlineKind): void {
    atom = changed;
    onchange(changed);
  }
  const kept = keptFields();

  /** The entries of the citation that have a summary in the person's library. */
  let summaries: EntrySummary[] = $state.raw([]);
  $effect(() => {
    const keys = atom.type === "Citation" ? atom.value.items.map((item) => item.key) : [];
    let late = false;
    if (keys.length === 0) summaries = [];
    else void library?.summaries(keys).then((found) => late || (summaries = found));
    return () => (late = true);
  });

  /** What the reference prints in each form. */
  let printed: FormSample[] = $state.raw([]);
  $effect(() => {
    const reference = atom.type === "Reference" ? atom.value : null;
    let late = false;
    if (!reference) printed = [];
    else void examples?.(reference).then((found) => late || (printed = found));
    return () => (late = true);
  });

  /** A form in the list: what it prints, with a word for the two that a number alone does not tell from the others. */
  function shownAs({ form, printed }: FormSample): string {
    if (form === "Auto") return say("reference.auto", { example: printed });
    return form === "Page" ? say("reference.pageAlone", { example: printed }) : printed;
  }

  let formula: Formula | undefined = $state();
  let index: IndexPanel | undefined = $state();
  let form: HTMLSelectElement | undefined = $state();

  /** Gives the keyboard to the first field. */
  export function focus(): void {
    if (formula) formula.focus();
    else if (index) index.focus();
    else form?.focus();
  }
</script>

{#snippet forms(title: keyof Words, now: string, all: Record<string, keyof Words>, choose: (form: string) => void)}
  <label>
    <span>{say(title)}</span>
    <select
      bind:this={form}
      value={now}
      onchange={(event) => {
        choose(event.currentTarget.value);
        ondone();
      }}
    >
      {#each Object.entries(all) as [value, words]}
        <option {value}>{say(words)}</option>
      {/each}
    </select>
  </label>
{/snippet}

{#if atom.type === "Math"}
  <h2>{say("inspector.formula")}</h2>
  <Formula
    bind:this={formula}
    source={atom.value.source}
    onchange={(source) => change({ type: "Math", value: { source } })}
    {ondone}
    {names}
    {latex}
    looks={looks ? "all" : undefined}
  />
{:else if atom.type === "Citation"}
  {@const citation = atom.value}
  <h2>{say("inspector.citation")}</h2>
  <p class="keys">{citation.items.map((item) => item.key).join(", ")}</p>
  {@render forms("citation.form", citation.form, CITATION_FORMS, (form) =>
    change({ type: "Citation", value: { ...citation, form: form as CitationForm } }),
  )}
  {#each citation.items as item, rank}
    <label>
      <span>{say("citation.locator", { key: item.key })}</span>
      <input
        placeholder={say("citation.locatorHint")}
        {@attach kept(() => item.locator, (locator) => {
          const items = citation.items.map((other, at) => (at === rank ? { ...other, locator } : other));
          change({ type: "Citation", value: { ...citation, items } });
        })}
        onkeydown={(event) => {
          if (event.key === "Enter") {
            event.currentTarget.blur();
            ondone();
          }
        }}
      />
    </label>
  {/each}
  {#each summaries as entry (entry.key)}
    <section class="about" aria-label={say("citation.summary")}>
      <h3>{entry.title || entry.key}</h3>
      {#if library}<SummaryText text={entry.summary} draw={library.draw} />{/if}
    </section>
  {/each}
{:else if atom.type === "Reference"}
  {@const reference = atom.value}
  <h2>{say("inspector.reference")}</h2>
  <label>
    <span>{say("reference.labels")}</span>
    <input
      class="keys"
      spellcheck="false"
      autocomplete="off"
      data-tip={say("reference.labelsTitle")}
      {@attach kept(() => [reference.label, ...(reference.more ?? [])].join(", "), (typed) => {
        const labels = labelsOf(typed);
        if (!labels) return false;
        change({ type: "Reference", value: { ...reference, ...labels } });
      })}
    />
  </label>
  <label>
    <span>{say("reference.form")}</span>
    <select
      bind:this={form}
      data-field="reference-form"
      value={reference.form}
      onchange={(event) => {
        change({ type: "Reference", value: { ...reference, form: event.currentTarget.value as ReferenceForm } });
        ondone();
      }}
    >
      <!-- Each form is shown as it prints there: "figure 3", "(3)". -->
      {#each printed as one (one.form)}
        <option value={one.form}>{shownAs(one)}</option>
      {:else}
        <option value={reference.form}>{say(REFERENCE_FORMS[reference.form])}</option>
      {/each}
    </select>
  </label>
{:else if atom.type === "Acronym"}
  {@const acronym = atom.value}
  <h2>{say("inspector.acronym")}</h2>
  <p class="keys">{acronym.key}</p>
  {@render forms("acronym.form", acronym.form, ACRONYM_FORMS, (form) =>
    change({ type: "Acronym", value: { ...acronym, form: form as AcronymForm } }),
  )}
{:else if atom.type === "IndexMark"}
  <IndexPanel
    bind:this={index}
    entry={atom.value.entry}
    onchange={(entry) => change({ type: "IndexMark", value: { entry } })}
    {ondone}
  />
{/if}

<style>
  .about {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    margin-top: var(--space-4);
    padding-top: var(--space-4);
    border-top: 1px solid var(--line);
  }
  .keys {
    margin: 0;
    font-family: var(--mono);
    font-size: var(--text-small);
    overflow-wrap: anywhere;
  }
</style>
