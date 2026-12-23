<!--
  The box where the person sets their name: it signs their tracked changes and their
  comments. It is the only setting for now; others will join it here.
-->
<script lang="ts">
  import { say } from "../words/words";
  import { dialog } from "./dialog";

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

<!-- A click beside the box closes it, keeping what was typed; Escape leaves the name as it was. -->
<div class="veil" role="presentation" onclick={(event) => event.target === event.currentTarget && ondone(typed)}>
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
    <p>{say("settings.lead")}</p>
    <input bind:value={typed} aria-label={say("settings.title")} autocomplete="name" />
    <button type="submit" class="main">{say("settings.done")}</button>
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
  button {
    align-self: flex-end;
    margin-top: 4px;
  }
  [role="dialog"] {
    max-width: 100%;
    outline: none;
  }
</style>
