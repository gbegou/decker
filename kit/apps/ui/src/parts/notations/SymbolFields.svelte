<!--
  The symbol of a notation: by default one pair of boxes (Typst and LaTeX) for every
  language, the way most symbols are. "Different per language" opens a pair of boxes for each
  language of the file; the default language's is the one the others fall back on, so turning
  the option off keeps that one and drops the rest.
-->
<script lang="ts">
  import type { Spelled } from "../../wire/Spelled";
  import { say } from "../../words/words";
  import { isPerLanguage, sameEverywhere, spellingIn, withSpelling } from "./notations";

  interface Props {
    symbol: Spelled[];
    /** The languages of the file, the default first. */
    languages: string[];
    onchange: (symbol: Spelled[]) => void;
  }
  let { symbol, languages, onchange }: Props = $props();

  /** Whether the person asked for one symbol per language, even before a second is typed. */
  // The switch starts from the symbol it is given and is then its own: that is the point.
  // svelte-ignore state_referenced_locally
  let wanted = $state(isPerLanguage(symbol));
  const several = $derived(languages.length > 1);
  const shown = $derived(wanted && several ? languages : languages.slice(0, 1));

  function toggle(on: boolean): void {
    wanted = on;
    if (!on) onchange(sameEverywhere(symbol, languages));
  }

  function set(language: string, field: "typst" | "latex", value: string): void {
    const now = spellingIn(symbol, language) ?? { language, latex: "", typst: "" };
    onchange(withSpelling(symbol, language, { latex: now.latex, typst: now.typst, [field]: value }, languages));
  }
</script>

{#if several}
  <label class="switch">
    <input type="checkbox" checked={wanted} onchange={(event) => toggle(event.currentTarget.checked)} />
    <span>{say("notations.perLanguage")}</span>
  </label>
{/if}
{#each shown as language, rank (language)}
  {@const now = spellingIn(symbol, language)}
  <label>
    <span>{wanted && several ? say("notations.inLanguage", { label: say("notations.typst"), language }) : say("notations.typst")}</span>
    <input value={now?.typst ?? ""} oninput={(event) => set(language, "typst", event.currentTarget.value)} spellcheck="false" />
  </label>
  <label>
    <span>{wanted && several ? say("notations.inLanguage", { label: say("notations.latex"), language }) : say("notations.latex")}</span>
    <input value={now?.latex ?? ""} oninput={(event) => set(language, "latex", event.currentTarget.value)} spellcheck="false" />
  </label>
  {#if rank > 0}<p class="note">{say("notations.fallsBack", { language: languages[0] ?? "" })}</p>{/if}
{/each}

<style>
  label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 11px;
    color: var(--ink-soft);
  }
  label.switch {
    flex-direction: row;
    align-items: center;
    gap: 6px;
  }
  .note {
    margin: 0;
    font-size: 11px;
    color: var(--ink-soft);
  }
  input:not([type="checkbox"]) {
    padding: 4px 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--paper-ink);
    font: inherit;
  }
</style>
