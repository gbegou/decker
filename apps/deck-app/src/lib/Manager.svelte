<script lang="ts" module>
  /** One row of a manager's list. */
  export interface ManagerItem {
    id: string;
    /** In bold, then what follows it on the first line. */
    lead: string;
    after?: string;
    /** The second line. */
    title: string;
    /** The small third line (a key, a kind). */
    note?: string;
    /** A dot: in use (cited, used in the deck). */
    used?: boolean;
    /** Problems, shown as a "!" with them as its tip. */
    problems?: string[];
    /** A heading before this row (a new kind, a new group). */
    heading?: string;
  }
</script>

<script lang="ts">
  // The window shared by the managers of entries (the bibliography, the
  // notations): a title bar, a row of tools with a search, the list of
  // entries on the left and the selected entry's form on the right.
  import type { Snippet } from "svelte";

  let {
    title,
    items,
    selected,
    filter = $bindable(""),
    placeholder = "Search…",
    error = "",
    empty = "Nothing yet.",
    onselect,
    onclose,
    tools,
    above,
    form,
    blank,
  }: {
    title: string;
    /** The rows, already filtered; `null` shows `blank` instead of the panes. */
    items: ManagerItem[] | null;
    selected: string | null;
    filter?: string;
    placeholder?: string;
    error?: string;
    /** What the list says when it has no row. */
    empty?: string;
    onselect: (id: string) => void;
    onclose: () => void;
    /** Buttons after the search. */
    tools?: Snippet;
    /** Between the tools and the panes (a paste box, settings). */
    above?: Snippet;
    /** The form of the selected entry (or what to say without one). */
    form: Snippet;
    /** Instead of everything, when there is nothing to manage yet. */
    blank?: Snippet;
  } = $props();
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<div class="modal" onclick={onclose} onkeydown={(e) => e.stopPropagation()}>
  <div class="manager" onclick={(e) => e.stopPropagation()}>
    <div class="head">
      <h2>{title}</h2>
      <button onclick={onclose}>Close</button>
    </div>
    {#if items === null}
      {@render blank?.()}
      {#if error}<p class="error">{error}</p>{/if}
    {:else}
      <div class="tools">
        <input class="search" {placeholder} bind:value={filter} />
        {@render tools?.()}
      </div>
      {@render above?.()}
      {#if error}<p class="error">{error}</p>{/if}
      <div class="panes">
        <div class="list" role="listbox" aria-label="Entries">
          {#each items as item (item.id)}
            {#if item.heading}<div class="heading">{item.heading}</div>{/if}
            <button role="option" aria-selected={item.id === selected} class:on={item.id === selected} onclick={() => onselect(item.id)}
                    title={item.problems?.length ? item.problems.join("; ") : ""}>
              <span class="line"><b>{item.lead || "—"}</b> {item.after ?? ""}<span class="marks">{#if item.used}<span class="used" title="Used in the deck">●</span>{/if}{#if item.problems?.length}<span class="warn" title={item.problems.join("; ")}>!</span>{/if}</span></span>
              <span class="title">{item.title}</span>
              {#if item.note}<span class="note">{item.note}</span>{/if}
            </button>
          {:else}
            <p class="muted">{filter.trim() ? "Nothing matches." : empty}</p>
          {/each}
        </div>
        <div class="form">
          {@render form()}
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .modal { position: fixed; inset: 0; background: rgba(0,0,0,0.6); display: flex; align-items: center; justify-content: center; z-index: 30; }
  .manager { width: min(1000px, 94vw); height: min(680px, 90vh); background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 14px 16px; display: flex; flex-direction: column; gap: 8px; }
  .head { display: flex; justify-content: space-between; align-items: center; }
  h2 { margin: 0; font-size: 15px; }
  .tools { display: flex; gap: 6px; flex-wrap: wrap; }
  .search { flex: 1; min-width: 160px; }
  .panes { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(240px, 2fr) 3fr; gap: 12px; }
  .list { overflow-y: auto; display: flex; flex-direction: column; gap: 3px; padding-right: 4px; }
  .list button { display: flex; flex-direction: column; align-items: stretch; text-align: left; gap: 1px; padding: 5px 8px; }
  .list button.on { border-color: var(--accent); }
  .heading { font-size: 10px; text-transform: uppercase; letter-spacing: 0.05em; color: var(--muted); margin: 6px 0 1px; }
  .line { display: flex; gap: 6px; align-items: baseline; font-size: 12px; }
  .marks { margin-left: auto; display: inline-flex; gap: 5px; }
  .title { font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .note { font-size: 10px; color: var(--muted); font-family: ui-monospace, "DejaVu Sans Mono", monospace; }
  .used { color: var(--accent); font-size: 9px; }
  .warn { color: #e0a23f; font-weight: 700; }
  .form { overflow-y: auto; display: flex; flex-direction: column; gap: 6px; padding-right: 4px; }
  .muted { color: var(--muted); font-size: 12px; }
  .error { color: #e0703f; font-size: 12px; margin: 0; }
  /* The forms inside share these. */
  .manager :global(input), .manager :global(select), .manager :global(textarea) { background: var(--bg); color: var(--fg); border: 1px solid var(--border); border-radius: 6px; padding: 4px 6px; font: inherit; font-size: 12px; min-width: 0; }
  .manager :global(.form label) { display: flex; flex-direction: column; gap: 2px; font-size: 11px; color: var(--muted); }
  .manager :global(.form label.required) { color: var(--fg); }
  .manager :global(.form label.missing input) { border-color: #e0a23f; }
  .manager :global(.row) { display: flex; gap: 6px; align-items: flex-end; }
  .manager :global(.row.end) { justify-content: flex-end; }
  .manager :global(.grow) { flex: 1; }
  .manager :global(.muted) { color: var(--muted); font-size: 12px; }
  .manager :global(.error) { color: #e0703f; font-size: 12px; margin: 0; }
</style>
