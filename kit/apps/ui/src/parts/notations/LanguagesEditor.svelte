<!--
  The languages of the notation file: the list, which one is the default (the first: the one
  every text falls back on), and adding and removing. A language cannot be removed while a
  text that needs one (a symbol, the short form of an acronym) exists only in it: the
  session refuses and the panel says why.
-->
<script lang="ts">
  import { say } from "../../words/words";
  import { languageProblem, withDefault } from "./notations";

  interface Props {
    languages: string[];
    /** Sets the languages, the default first; says whether it was done. */
    onchange: (languages: string[]) => Promise<boolean>;
  }
  let { languages, onchange }: Props = $props();

  let code = $state("");
  const problem = $derived(languageProblem(code, languages));

  async function add(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (problem !== null) return;
    if (await onchange([...languages, code.trim()])) code = "";
  }
</script>

<div class="languages" role="group" aria-label={say("notations.languages")}>
  <h3>{say("notations.languages")}</h3>
  <ul>
    {#each languages as language, rank (language)}
      <li>
        <strong>{language}</strong>
        {#if rank === 0}
          <span class="mark">{say("notations.default")}</span>
        {:else}
          <button type="button" aria-label={say("notations.makeDefault", { language })} onclick={() => void onchange(withDefault(languages, language))}>{say("notations.makeDefaultShort")}</button>
        {/if}
        <button type="button" aria-label={say("notations.removeLanguage", { language })} disabled={languages.length < 2} onclick={() => void onchange(languages.filter((one) => one !== language))}>×</button>
      </li>
    {/each}
  </ul>
  <form onsubmit={(event) => void add(event)} aria-label={say("notations.addLanguage")}>
    <input bind:value={code} aria-label={say("notations.languageCode")} placeholder={say("notations.languageCode")} spellcheck="false" aria-invalid={problem === "form" || problem === "taken"} />
    <button type="submit" disabled={problem !== null}>{say("notations.addLanguage")}</button>
  </form>
  {#if problem === "form"}<p class="note warn">{say("notations.languageForm")}</p>{/if}
  {#if problem === "taken"}<p class="note warn">{say("notations.languageTaken")}</p>{/if}
  <p class="note">{say("notations.languagesNote")}</p>
</div>

<style>
  .languages {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  h3 {
    margin: 0;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  ul {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: baseline;
    gap: 4px;
  }
  form {
    display: flex;
    gap: 6px;
  }
  input {
    padding: 4px 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--paper-ink);
    font: inherit;
  }
  input[aria-invalid="true"] {
    border-color: var(--error);
  }
  .mark {
    color: var(--ink-soft);
    font-size: 11px;
  }
  .note {
    margin: 0;
    font-size: 11px;
    color: var(--ink-soft);
  }
  .note.warn {
    color: var(--error);
  }
</style>
