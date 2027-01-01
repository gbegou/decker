<!--
  The box where the person sets their name, which signs their tracked changes and their
  comments, the language of the interface and that of new documents, which change at once.
-->
<script lang="ts">
  import { chooseNewLanguage, newLanguage } from "../words/language.svelte";
  import { say } from "../words/words";
  import { dialog } from "./dialog";
  import LanguageField from "./LanguageField.svelte";
  import LanguageSelect from "./LanguageSelect.svelte";

  interface Props {
    /** The name as it is now. */
    name: string;
    /** Called with the name when the person is done. */
    ondone: (name: string) => void;
  }
  let { name, ondone }: Props = $props();

  // The field starts with the name as it is, and is then the person's to type in.
  // svelte-ignore state_referenced_locally
  let typed = $state(name);
</script>

<!-- A click beside the box, Escape and Cancel leave the name as it was. -->
<div class="veil" role="presentation" onclick={(event) => event.target === event.currentTarget && ondone(name)}>
  <div
    role="dialog"
    tabindex="-1"
    aria-label={say("settings.title")}
    use:dialog={() => ondone(name)}
  >
  <form
    class="dialog box"
    onsubmit={(event) => {
      event.preventDefault();
      ondone(typed);
    }}
  >
    <h2>{say("settings.title")}</h2>
    <label>
      <span>{say("settings.name")}</span>
      <input bind:value={typed} autocomplete="name" />
    </label>
    <p>{say("settings.lead")}</p>
    <LanguageField />
    <LanguageSelect
      label={say("settings.newLanguage")}
      help={say("settings.newLanguageHelp")}
      field="new-language"
      inherit
      same={say("settings.newLanguageSame")}
      value={newLanguage()}
      onchoose={(tag) => void chooseNewLanguage(tag)}
    />
    <div class="end">
      <button type="button" onclick={() => ondone(name)}>{say("settings.cancel")}</button>
      <button type="submit" class="main">{say("settings.done")}</button>
    </div>
  </form>
  </div>
</div>

<style>
  .box {
    width: 380px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 20px;
  }
  p {
    color: var(--ink-soft);
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  label > span {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .end {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 4px;
  }
  [role="dialog"] {
    max-width: 100%;
    outline: none;
  }
</style>
