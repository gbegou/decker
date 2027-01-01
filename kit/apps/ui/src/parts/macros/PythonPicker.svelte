<!--
  The list of Pythons that macros can run on, like the interpreter list of VS Code: type to
  filter, arrows and Enter to choose. The first line enters a path; the last ones go back to the
  automatic choice, and remove decker's own Python.

  What each line is and does is in pythons.svelte.ts.
-->
<script lang="ts">
  import type { Line, Pythons } from "../../macros/pythons.svelte";
  import { say, told } from "../../words/words";
  import { dialog } from "../dialog";

  interface Props {
    pythons: Pythons;
  }
  let { pythons }: Props = $props();

  let typed = $state("");
  /** The key of the highlighted line, which stays the same when the list comes in; the first Python by default. */
  let at = $state<string | null>(null);

  const found = $derived.by(() => {
    if (pythons.typing) return [];
    const words = typed.toLowerCase().split(/\s+/);
    return pythons.lines().filter((line) => words.every((word) => `${line.name} ${line.aside} ${line.detail}`.toLowerCase().includes(word)));
  });
  /** The lines that can be chosen: the arrows go over the others. */
  const able = $derived(found.filter((line) => line.enabled));
  /**
   * The list starts on the Python in use: Enter then changes nothing. Until the Pythons are there, nothing is
   * highlighted by itself: Enter must not do another thing than a moment before.
   */
  const byItself = $derived(able.find((line) => line.used) ?? able.find((line) => line.key !== "path") ?? (pythons.list === null ? undefined : able[0]));
  const chosen = $derived(able.find((line) => line.key === at) ?? byItself);
  const busy = $derived(pythons.trying || pythons.progress !== null);

  let field: HTMLInputElement | undefined = $state();
  let lines: HTMLElement | undefined = $state();
  // A path is typed in the same field as the filter. The line that was clicked is gone, and the keyboard with it.
  $effect(() => {
    if (pythons.typing) field?.focus();
  });
  // The highlighted line may be far down a long list.
  $effect(() => {
    if (chosen) lines?.querySelector(".chosen")?.scrollIntoView({ block: "nearest" });
  });

  function go(line: Line | undefined): void {
    if (!line?.enabled || busy) return;
    typed = "";
    void line.go();
  }

  /** Goes down the list, or up. */
  function move(step: number): void {
    if (!chosen) at = able[0]?.key ?? null;
    else at = able[Math.min(Math.max(able.indexOf(chosen) + step, 0), able.length - 1)]?.key ?? null;
  }

  function enter(): void {
    if (!pythons.typing) go(chosen);
    else if (typed.trim() !== "" && !busy) void pythons.choose(typed.trim());
  }

  /** Heard before the box hears it (`onkeydowncapture`): `use:dialog` keeps the keys from what is above it. */
  function keyDown(event: KeyboardEvent): void {
    if (event.key === "ArrowDown") move(1);
    else if (event.key === "ArrowUp") move(-1);
    else if (event.key === "Enter") enter();
    else return;
    event.preventDefault();
  }

  const hint = $derived(pythons.typing ? say("python.pathHint") : say("python.filter"));
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="veil" onclick={() => pythons.close()}>
  <div class="dialog pythons" role="dialog" tabindex="-1" aria-label={say("python.title")} aria-busy={busy} onclick={(event) => event.stopPropagation()} use:dialog={() => pythons.close()}>
    {#if pythons.waiting}<p class="ask">{say("python.ask")}</p>{/if}
    <input bind:this={field} bind:value={typed} placeholder={hint} aria-label={hint} oninput={() => (at = null)} onkeydowncapture={keyDown} />
    {#if pythons.problem}<p class="problem" role="alert">{told(pythons.problem)}</p>{/if}
    {#if pythons.progress !== null}
      <p class="soft" role="status">{say("python.getting", { percent: Math.floor(pythons.progress * 100) })} <button type="button" onclick={() => void pythons.giveUp()}>{say("macros.cancel")}</button></p>
      <progress value={pythons.progress} aria-label={say("python.title")}></progress>
    {/if}
    {#if pythons.typing}
      <div class="row">
        {#if pythons.canBrowse}<button type="button" onclick={() => void pythons.browse()}>{say("python.browse")}</button>{/if}
        <button type="button" class="main" disabled={typed.trim() === "" || busy} onclick={enter}>{say("macros.pythonSet")}</button>
      </div>
    {:else}
      <ul role="listbox" bind:this={lines} aria-label={say("python.title")}>
        {#each found as line (line.key)}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <li
            role="option"
            data-python={line.key}
            aria-selected={line === chosen}
            aria-disabled={!line.enabled}
            class:chosen={line === chosen}
            class:unfit={!line.enabled}
            onmousemove={() => line.enabled && (at = line.key)}
            onclick={() => go(line)}
          >
            <span class="name">{line.name}{#if line.used}<span class="badge">{say("python.used")}</span>{/if}</span>
            <span class="soft">{line.aside}</span>
            {#if line.detail}<span class="detail soft">{line.detail}</span>{/if}
          </li>
        {/each}
        {#if pythons.looking}<li class="soft" role="presentation">{say("python.looking")}</li>{/if}
      </ul>
    {/if}
    <label class="only"><input type="checkbox" bind:checked={pythons.forDocument} /> {say("python.only")}</label>
  </div>
</div>

<style>
  .pythons {
    width: min(620px, 92vw);
    overflow: hidden;
  }
  .ask,
  .problem,
  p.soft {
    margin: 10px 16px;
  }
  .problem {
    color: var(--error);
    overflow-wrap: anywhere;
  }
  .soft {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .pythons > input {
    width: 100%;
    padding: 13px 16px;
    border: 0;
    border-bottom: 1px solid var(--line);
    border-radius: 0;
    outline: none;
    background: none;
    font-size: var(--text-title);
  }
  progress {
    display: block;
    width: calc(100% - 32px);
    margin: 0 16px 10px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 4px;
    max-height: 50vh;
    overflow: auto;
  }
  li {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0 12px;
    padding: 6px 10px;
    border-radius: var(--radius);
    cursor: pointer;
  }
  li.chosen {
    background: var(--accent-soft);
  }
  li.unfit {
    cursor: default;
  }
  li.unfit .name {
    color: var(--ink-soft);
  }
  .badge {
    margin-left: 8px;
  }
  .detail {
    grid-column: 1 / -1;
    overflow-wrap: anywhere;
  }
  .row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 10px 16px;
  }
  .only {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 16px;
    border-top: 1px solid var(--line);
    color: var(--ink-soft);
  }
</style>
