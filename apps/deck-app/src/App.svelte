<script lang="ts">
  // The same bundle serves the three windows: the window's label picks
  // the view (a URL fragment is not reliable on every platform). The hash
  // remains as a fallback for a plain browser.
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import Editor from "./lib/Editor.svelte";
  import Audience from "./lib/Audience.svelte";
  import Presenter from "./lib/Presenter.svelte";
  import PaperEditor from "./lib/PaperEditor.svelte";
  import { paper, type Recovery } from "./lib/paper";

  const label = (() => {
    try {
      return getCurrentWindow().label;
    } catch {
      return location.hash.replace("#", "") || "editor";
    }
  })();

  // The editor window shows a presentation or a written document.
  let written = $state(false);
  /** Written documents whose changes were lost when decker stopped. */
  let recoveries = $state<Recovery[]>([]);
  if (label === "editor") {
    paper.view([], true).then((v) => {
      written = v.open;
      if (!v.open) paper.recoveries().then((r) => (recoveries = r)).catch(() => {});
    }).catch(() => {});
  }
  async function recover(r: Recovery, open: boolean) {
    recoveries = recoveries.filter((x) => x.key !== r.key);
    const view = await paper.recover(r.key, open);
    if (view) {
      recoveries = [];
      written = true;
    }
  }
  const when = (t: number) => new Date(t * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
  // A drawing of the document, edited with the tools of the slides: its file.
  let drawing = $state<string | null>(null);
  if (label === "editor") paper.drawing().then((d) => (drawing = d ?? null)).catch(() => {});
  /** The figure of that drawing, shown again on the way back. */
  let drawn = $state<number | null>(null);
  async function editDrawing(block: number) {
    drawing = await paper.editDrawing(block);
    drawn = block;
  }
  async function leaveDrawing(save: boolean) {
    await paper.closeDrawing(save);
    drawing = null;
  }
  /** Opens a written document (a new one for no path) and shows its editor. */
  async function openPaper(path: string | null) {
    await (path === null ? paper.create() : paper.open(path));
    written = true;
  }
</script>

{#if label === "audience"}
  <Audience />
{:else if label === "presenter"}
  <Presenter />
{:else if written && drawing === null}
  <PaperEditor onleave={() => { written = false; drawn = null; }} ondraw={editDrawing} focus={drawn} />
{:else}
  <Editor onpaper={openPaper} {drawing} ondrawn={leaveDrawing} />
{/if}

{#if label === "editor" && !written && recoveries.length}
  <div class="recover">
    <div class="box" role="dialog" aria-label="Documents to recover">
      <h3>Documents to recover</h3>
      <p>decker stopped with changes to these written documents that were not saved. A copy of each was kept.</p>
      {#each recoveries as r (r.key)}
        <div class="item">
          <div class="what">
            <strong>{r.title || "Untitled"}</strong>
            <span class="muted">{r.placed ? r.file : "never saved"} · {when(r.time)}</span>
          </div>
          <button class="primary" onclick={() => recover(r, true)}>Recover</button>
          <button onclick={() => recover(r, false)}>Discard</button>
        </div>
      {/each}
      <div class="row"><button onclick={() => (recoveries = [])}>Later</button></div>
    </div>
  </div>
{/if}

<style>
  .recover { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.6); display: flex; align-items: center; justify-content: center; z-index: 80; }
  .box { background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 16px; width: 520px; max-height: 80vh; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; }
  .box h3 { margin: 0; font-size: 14px; }
  .box p { margin: 0; }
  .item { display: flex; gap: 8px; align-items: center; }
  .what { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  .what .muted { color: var(--muted); font-size: 12px; overflow-wrap: anywhere; }
  .row { display: flex; justify-content: flex-end; }
</style>
