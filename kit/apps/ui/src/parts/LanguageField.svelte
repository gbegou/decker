<!--
  The choice of the interface's language: that of the system, or one of those decker has. It changes at once, here and
  in the other programs of decker when they next start. A document has a language of its own.
-->
<script lang="ts">
  import { chosenLanguage, chooseLanguage, languageName, languages, systemLanguage } from "../words/language.svelte";
  import { say } from "../words/words";
</script>

<label class="language">
  <span>{say("settings.language")}</span>
  <select value={chosenLanguage() ?? ""} onchange={(event) => void chooseLanguage(event.currentTarget.value || null)}>
    <option value="">{say("settings.systemLanguage", { language: languageName(systemLanguage()) })}</option>
    {#each languages as tag (tag)}<option value={tag} lang={tag}>{languageName(tag)}</option>{/each}
  </select>
</label>

<style>
  .language {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-5);
    color: var(--ink-soft);
  }
  select {
    flex: 1 1 280px;
    min-width: 0;
  }
</style>
