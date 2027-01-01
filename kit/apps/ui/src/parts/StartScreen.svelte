<!--
  What an app shows while nothing is open: its name, what can be opened or made, what was
  opened lately. The same screen in the four apps, each with its own words and actions.

  The first action is the main one and the only filled button; the others are lines under it.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "../icons/Icon.svelte";
  import { onMac, shortcutOf, shownShortcut } from "../commands/shortcut";
  import type { IconName } from "../icons/icons";
  import { nameOf } from "../settings/settings";
  import { say } from "../words/words";
  import LanguageField from "./LanguageField.svelte";
  import DiagnosisRow from "./diagnosis/DiagnosisRow.svelte";

  /** One thing to do from this screen. */
  interface Action {
    name: string;
    icon: IconName;
    run: () => void;
    /** Its keys ("Mod+O"), those it has in the menus once something is open. */
    shortcut?: string;
    /** What it opens right under it, while that is open: the list of templates, the form to join a shared document. */
    under?: Snippet | false | null;
  }

  interface Props {
    title: string;
    /** What the app is for, in a sentence. */
    lead: string;
    actions: Action[];
    /** The paths opened lately, the last one first. */
    lately: string[];
    onopen: (path: string) => void;
    /** Why the last thing asked could not be opened; `null` when nothing went wrong. */
    failure: string | null;
    /** A last word under the actions. */
    hint?: string;
    /** The name that signs, and what to do with a new one; without it there is no field. */
    name?: string;
    onname?: (name: string) => void;
  }
  let { title, lead, actions, lately, onopen, failure, hint, name, onname }: Props = $props();

  const mac = onMac();

  /** The keys of the actions work from anywhere on the screen, also while the name is typed. */
  function keyDown(event: KeyboardEvent): void {
    const pressed = shortcutOf(event, mac);
    const action = pressed === null ? undefined : actions.find((one) => one.shortcut === pressed);
    if (!action || document.querySelector("[role=dialog], dialog[open]")) return;
    event.preventDefault();
    action.run();
  }

  /** What an action opened takes the keyboard. Escape closes it: its button, which has opened it, has the keyboard again. */
  function opened(node: HTMLElement, close: () => void): { destroy: () => void } {
    const button = node.previousElementSibling;
    node.querySelector<HTMLElement>("input, button")?.focus();
    const keyDown = (event: KeyboardEvent): void => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      if (button instanceof HTMLElement) button.focus();
      close();
    };
    node.addEventListener("keydown", keyDown);
    return { destroy: () => node.removeEventListener("keydown", keyDown) };
  }
</script>

<svelte:window onkeydown={keyDown} />

<div class="start" class:alone={lately.length === 0}>
  <div class="card-of-start">
    <header>
      <h1>{title}</h1>
      <p>{lead}</p>
    </header>
    {#if failure}<p class="failure" role="alert">{failure}</p>{/if}
    <div class="columns">
      <div class="actions-column">
        {#each actions as action, rank (action.name)}
          <button type="button" class={rank === 0 ? "main" : "row-button"} aria-keyshortcuts={action.shortcut && shownShortcut(action.shortcut, mac)} aria-expanded={action.under === undefined ? undefined : !!action.under} onclick={action.run}>
            <Icon name={action.icon} />{action.name}
            {#if action.shortcut}<kbd aria-hidden="true">{shownShortcut(action.shortcut, mac)}</kbd>{/if}
          </button>
          {#if action.under}<div class="under" use:opened={action.run}>{@render action.under()}</div>{/if}
        {/each}
        {#if hint}<p class="hint">{hint}</p>{/if}
      </div>
      {#if lately.length > 0}
        <nav aria-label={say("start.recent")}>
          <h2>{say("start.recent")}</h2>
          {#each lately as path (path)}
            <button type="button" class="row-button recent" data-tip={path} onclick={() => onopen(path)}>
              <strong>{nameOf(path)}</strong>
              <span>{path}</span>
            </button>
          {/each}
        </nav>
      {/if}
    </div>
    <footer>
      {#if onname}
        <label>
          <span>{say("start.name")}</span>
          <input value={name} autocomplete="name" onchange={(event) => onname(event.currentTarget.value)} />
        </label>
      {/if}
      <LanguageField />
      <DiagnosisRow />
    </footer>
  </div>
</div>

<style>
  .start {
    box-sizing: border-box;
    min-height: 100vh;
    display: flex;
    padding: var(--space-7) var(--space-6);
    background: var(--desk);
  }
  .card-of-start {
    box-sizing: border-box;
    width: min(760px, 100%);
    margin: auto;
    padding: 36px 40px 24px;
    border-radius: var(--radius-large);
    background: var(--surface);
    box-shadow: var(--shadow-menu);
  }
  .alone .card-of-start {
    width: min(480px, 100%);
  }
  header p {
    margin-top: var(--space-2);
    color: var(--ink-soft);
  }
  .failure {
    margin-top: var(--space-6);
    padding: var(--space-4) var(--space-5);
    border-radius: var(--radius);
    background: var(--error-soft);
    overflow-wrap: anywhere;
  }
  .columns {
    display: flex;
    flex-wrap: wrap;
    gap: 28px 40px;
    margin-top: 28px;
  }
  .actions-column {
    flex: 1 1 210px;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .actions-column > button {
    justify-content: flex-start;
    gap: 10px;
    min-height: 32px;
    padding: 4px 12px;
  }
  .actions-column > .main {
    min-height: 36px;
    margin-bottom: var(--space-2);
  }
  .under {
    /* Under the words of the button, past its icon. */
    margin: var(--space-2) 0 var(--space-5) 38px;
  }
  .actions-column kbd {
    margin-left: auto;
  }
  /* On the filled button, the color of its name: the soft one does not read there. */
  .main kbd {
    color: inherit;
  }
  .actions-column .hint {
    padding: var(--space-4) 12px 0;
  }
  nav {
    flex: 1.7 1 300px;
    min-width: 0;
  }
  nav h2 {
    padding: 0 8px var(--space-2);
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .recent {
    flex-direction: column;
    align-items: stretch;
    gap: 0;
  }
  .recent strong {
    font-weight: 500;
  }
  .recent strong,
  .recent span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .recent span {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  footer {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    margin-top: 32px;
    padding-top: var(--space-6);
    border-top: 1px solid var(--line);
  }
  label {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-5);
    color: var(--ink-soft);
  }
  label input {
    flex: 1 1 200px;
  }
</style>
