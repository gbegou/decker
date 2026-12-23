<!--
  The languages of the notation file: the list, which one is the default (the first: the one
  every text falls back on), and adding and removing. A language cannot be removed while a
  text that needs one (a symbol, the short form of an acronym) exists only in it: the
  session refuses and the panel says why.
-->
<script lang="ts">
  import { say } from "../../words/words";
  import { languageProblem, withDefault } from "./notations";
  import Icon from "../../icons/Icon.svelte";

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

<div class="card languages" role="group" aria-label={say("notations.languages")}>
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
        <button type="button" class="quiet icon" aria-label={say("notations.removeLanguage", { language })} disabled={languages.length < 2} onclick={() => void onchange(languages.filter((one) => one !== language))}><Icon name="close" size={14} /></button>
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
    gap: 8px;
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
    align-items: center;
    gap: 4px;
  }
  form {
    display: flex;
    gap: 6px;
  }
  .mark {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .note {
    margin: 0;
    font-size: var(--text-small);
    color: var(--ink-soft);
  }
  .note.warn {
    color: var(--error);
  }
</style>
