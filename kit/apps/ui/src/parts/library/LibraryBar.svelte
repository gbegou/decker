<!--
  The top of a library file's list, shared by the bibliography and the notation panels: which
  file it is, buttons to choose, reload and clear it, the reminder that changes to it are
  outside the document's undo, and why it cannot be read when that is so.
-->
<script lang="ts">
  import type { OpenDocument } from "../../document/open.svelte";
  import type { LibraryKind } from "../../wire/LibraryKind";
  import { say } from "../../words/words";

  interface Props {
    document: OpenDocument;
    /** Which library file this is. */
    kind: LibraryKind;
    /** Its path, when one is set. */
    path: string | null | undefined;
    /** Why it cannot be read, when that is so. */
    error: string | null | undefined;
    /** What to say when no file is chosen yet. */
    none: string;
    /** Runs a change, saying what it did or why it failed; gives whether it worked. */
    run: (job: () => Promise<string | null | undefined>) => Promise<boolean>;
    /** Asks the file again (`reload` reads it again). */
    refresh: (reload?: boolean) => Promise<void>;
  }
  let { document, kind, path, error, none, run, refresh }: Props = $props();

  async function choose(): Promise<void> {
    const chosen = await document.chooseLibrary(kind);
    if (chosen) await set(chosen);
  }

  async function set(next: string | null): Promise<void> {
    await run(async () => {
      await document.setLibrary(kind, next);
      await refresh(true);
      return null;
    });
  }
</script>

<div class="bar">
  <p class="path">{path ? say("library.path", { path }) : none}</p>
  <div class="tools">
    {#if path}
      <button type="button" class="main" onclick={() => void document.showLibrary(kind)}>{say("manager.open")}</button>
    {/if}
    <button type="button" onclick={() => void choose()}>{say("library.choose")}</button>
    {#if path}
      <button type="button" onclick={() => void refresh(true)}>{say("library.reload")}</button>
      <button type="button" onclick={() => void set(null)}>{say("library.clear")}</button>
    {/if}
  </div>
  <p class="note">{say("library.outside")}</p>
  {#if error}<p class="failed" role="alert">{say("library.error", { error })}</p>{/if}
</div>

<style>
  .bar {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .path,
  .note {
    font-size: var(--text-small);
    color: var(--ink-soft);
    overflow-wrap: anywhere;
  }
  .failed {
    color: var(--error);
    font-size: var(--text-small);
  }
</style>
