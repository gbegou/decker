<!--
  The box where the person sets their name: it signs their tracked changes and their
  comments. It is the only setting for now; others will join it here.
-->
<script lang="ts">
  import { say } from "../words/words";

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
  let field: HTMLInputElement | undefined = $state();
  // The field takes the keyboard as soon as it shows.
  $effect(() => field?.focus());
</script>

<!-- A click beside the box closes it, keeping what was typed. -->
<div class="veil" role="presentation" onclick={() => ondone(typed)}>
  <div
    role="dialog"
    tabindex="-1"
    aria-label={say("settings.title")}
    onclick={(event) => event.stopPropagation()}
    onkeydown={(event) => {
      // Escape leaves the name as it was.
      if (event.key === "Escape") ondone(name);
    }}
  >
  <form
    class="box"
    onsubmit={(event) => {
      event.preventDefault();
      ondone(typed);
    }}
  >
    <h2>{say("settings.title")}</h2>
    <p>{say("settings.lead")}</p>
    <input bind:this={field} bind:value={typed} aria-label={say("settings.title")} autocomplete="name" />
    <button type="submit">{say("settings.done")}</button>
  </form>
  </div>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 25%);
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding-top: 18vh;
    z-index: 20;
  }
  .box {
    width: 360px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 16px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 8px;
    box-shadow: 0 12px 40px rgb(0 0 0 / 25%);
  }
  h2 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }
  p {
    margin: 0;
    color: var(--ink-soft);
  }
  input {
    height: 28px;
    padding: 0 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: #1d2230;
    font: inherit;
  }
  button {
    align-self: flex-end;
    border: 0;
    border-radius: var(--radius);
    background: var(--accent);
    color: white;
    padding: 6px 16px;
    cursor: pointer;
  }
</style>
