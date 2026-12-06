<script lang="ts">
  // The same bundle serves the three windows: the window's label picks
  // the view (a URL fragment is not reliable on every platform). The hash
  // remains as a fallback for a plain browser.
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import Editor from "./lib/Editor.svelte";
  import Audience from "./lib/Audience.svelte";
  import Presenter from "./lib/Presenter.svelte";
  import PaperEditor from "./lib/PaperEditor.svelte";
  import { paper } from "./lib/paper";

  const label = (() => {
    try {
      return getCurrentWindow().label;
    } catch {
      return location.hash.replace("#", "") || "editor";
    }
  })();

  // The editor window shows a presentation or a written document.
  let written = $state(false);
  if (label === "editor") paper.view([], true).then((v) => (written = v.open)).catch(() => {});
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
