<script lang="ts">
  // The document as LaTeX typesets it: the export is compiled with the LaTeX
  // installed on the computer, and the pages of its PDF are shown.
  import { onMount } from "svelte";
  import { paper, type LatexPreview } from "./paper";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import ZoomIn from "@lucide/svelte/icons/zoom-in";
  import ZoomOut from "@lucide/svelte/icons/zoom-out";
  import X from "@lucide/svelte/icons/x";

  let { onclose }: { onclose: () => void } = $props();

  let result = $state<LatexPreview | null>(null);
  let failure = $state("");
  let running = $state(false);
  let zoom = $state(1);
  let dialog = $state<HTMLDivElement | null>(null);

  async function run() {
    if (running) return;
    running = true;
    failure = "";
    try {
      result = await paper.latexPreview();
    } catch (e) {
      failure = String(e);
    } finally {
      running = false;
    }
  }
  onMount(() => {
    dialog?.focus();
    run();
  });

  function onkey(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "Escape") { e.preventDefault(); onclose(); }
    else if (e.key === "F5" || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "r")) { e.preventDefault(); run(); }
  }
  const summary = $derived.by(() => {
    if (!result?.program) return "";
    const n = result.pages.length;
    return `${result.program} · ${n} page${n === 1 ? "" : "s"} · ${result.seconds.toFixed(1)} s`;
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="latex-preview" role="dialog" aria-modal="true" aria-label="Preview with LaTeX" tabindex="-1" bind:this={dialog} onkeydown={onkey}>
  <header>
    <b>Preview with LaTeX</b>
    <span class="muted summary">{running ? "LaTeX is running…" : summary}</span>
    <span class="grow"></span>
    <button class="icon" title="Smaller" aria-label="Smaller" onclick={() => (zoom = Math.max(0.4, zoom / 1.2))}><ZoomOut /></button>
    <span class="muted zoom">{Math.round(zoom * 100)} %</span>
    <button class="icon" title="Larger" aria-label="Larger" onclick={() => (zoom = Math.min(4, zoom * 1.2))}><ZoomIn /></button>
    <button title="Exports the document as it is now and runs LaTeX again (F5)" disabled={running} onclick={run}><RefreshCw />Refresh</button>
    <button title="Back to the document (Escape)" onclick={onclose}><X />Close</button>
  </header>
  <div class="body">
    <div class="sheets" class:stale={running}>
      {#if result?.pages.length}
        {#each result.pages as page, i (i)}
          <div class="sheet" style:width="{page.width * zoom}px" style:height="{page.height * zoom}px">
            <svg viewBox="0 0 {page.width} {page.height}" aria-label="Page {i + 1}">{@html page.svg}</svg>
          </div>
        {/each}
      {:else if running}
        <p class="note">Writing the LaTeX project and typesetting it…</p>
      {:else if failure}
        <p class="note error">{failure}</p>
      {:else if result && !result.program}
        <div class="note">
          <p><b>No LaTeX on this computer.</b></p>
          <p>The preview runs <code>pdflatex</code> (or <code>lualatex</code>, <code>xelatex</code>) from a TeX distribution: install
            MiKTeX or TeX Live, then choose Refresh. Without one, <b>File ▸ Export LaTeX…</b> still writes the project, to compile elsewhere.</p>
        </div>
      {:else if result}
        <p class="note error">LaTeX made no page: see what it says on the right.</p>
      {/if}
    </div>
    {#if result && (result.errors.length || result.warnings.length || result.program)}
      <aside>
        {#if result.errors.length}
          <h3 class="error">LaTeX stopped on</h3>
          <ul class="errors">{#each result.errors as e}<li>{e}</li>{/each}</ul>
        {/if}
        {#if result.warnings.length}
          <h3>To check</h3>
          <ul>{#each result.warnings as w}<li>{w}</li>{/each}</ul>
        {:else if !result.errors.length && result.program}
          <p class="muted">Nothing to report: everything of the document was carried to LaTeX.</p>
        {/if}
        {#if result.program}
          <h3>The project</h3>
          <p class="muted folder" title="The folder LaTeX ran in: main.tex, its log and the PDF">{result.folder}</p>
          <p class="muted">Files of the document's <code>latex</code> folder (a journal's class, its bibliography style) are copied beside <code>main.tex</code>.</p>
        {/if}
      </aside>
    {/if}
  </div>
</div>

<style>
  .latex-preview { position: fixed; inset: 0; z-index: 30; background: var(--bg); display: flex; flex-direction: column; outline: none; }
  header { display: flex; align-items: center; gap: 8px; padding: 8px 12px; border-bottom: 1px solid var(--border); background: var(--panel); }
  .grow { flex: 1; }
  .summary { margin-left: 8px; }
  .zoom { min-width: 44px; text-align: center; font-variant-numeric: tabular-nums; }
  .muted { color: var(--muted); font-size: 13px; }
  .body { flex: 1; display: flex; min-height: 0; }
  .sheets { flex: 1; overflow: auto; padding: 24px; display: flex; flex-direction: column; align-items: center; gap: 16px; }
  .sheets.stale .sheet { opacity: 0.55; }
  .sheet { background: white; box-shadow: 0 2px 12px rgba(0,0,0,0.5); flex: none; }
  .sheet svg { width: 100%; height: 100%; display: block; }
  .note { max-width: 520px; margin-top: 60px; color: var(--muted); line-height: 1.5; }
  .error { color: #ff7b72; }
  aside { width: 320px; flex: none; border-left: 1px solid var(--border); background: var(--panel); padding: 12px 14px; overflow-y: auto; font-size: 13px; }
  h3 { margin: 10px 0 6px; font-size: 12px; text-transform: uppercase; color: var(--muted); }
  h3.error { color: #ff7b72; }
  ul { margin: 0; padding-left: 18px; }
  li { margin-bottom: 6px; overflow-wrap: anywhere; }
  .errors li { font-family: ui-monospace, monospace; font-size: 12px; }
  .folder { overflow-wrap: anywhere; font-family: ui-monospace, monospace; font-size: 12px; user-select: text; }
  code { font-size: 12px; }
</style>
