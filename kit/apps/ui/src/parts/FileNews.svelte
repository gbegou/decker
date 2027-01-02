<!--
  The lines over the pages about the file that is open: what was just done with it, and what the
  person is asked: to recover unsaved work, to choose when someone else changed the file, to wait
  for Typst code that takes long.
-->
<script lang="ts">
  import type { FileWork } from "../session/fileWork.svelte";
  import type { OpenFile } from "../session/openFile.svelte";
  import { say } from "../words/words";
  import { fileAt, folderOf } from "../backend/files";
  import Busy from "./Busy.svelte";
  import Told from "./Told.svelte";

  interface Props {
    /** The document or the presentation. */
    file: OpenFile;
    /** What the window does with files. */
    work: FileWork;
    /** Whether a copy can be saved elsewhere: not of a chapter that is open alone. */
    copies?: boolean;
  }
  let { file, work, copies = true }: Props = $props();

  /** What was written: one file by its path, several by their folder and their names. */
  function done({ path, files = [] }: { path: string; files?: string[] }): string {
    if (files.length < 2) return say("export.done", { path });
    return say("export.doneSeveral", { count: files.length, folder: folderOf(path), files: files.join(", ") });
  }

  /** How the name of a file of layouts ends: only decker reads one, to take layouts from. */
  const LAYOUTS = ".dkl";
</script>

{#if file.told}<Told text={file.told} onclose={() => (file.told = null)} />{/if}
{#if file.saveWaits && file.macro}
  <div class="question" role="status" data-question="save-waits">
    {say(file.macro.asks ? "save.waitsAnswer" : "save.waits", { name: file.macro.name })}
  </div>
{/if}
{#if file.recovery}
  <div class="question" role="alert">
    {say("recovery.question")}
    <button type="button" data-answer="take" onclick={() => file.recover(true)}>{say("recovery.take")}</button>
    <button type="button" data-answer="drop" onclick={() => file.recover(false)}>{say("recovery.drop")}</button>
  </div>
{/if}
{#if file.takesLong}
  <div class="question" role="alert" data-question="takes-long">
    {say("takesLong.question")}
    <button type="button" data-answer="wait" onclick={() => file.answerLong(true)}>{say("takesLong.wait")}</button>
    <button type="button" data-answer="stop" onclick={() => file.answerLong(false)}>{say("takesLong.stop")}</button>
  </div>
{/if}
<!-- Not while it waits for an answer about the drawings. -->
{#if work.exporting && !work.drawings}<Busy text={say("export.doing", { name: fileAt(work.exporting) })} />{/if}
{#if work.exported}
  <Told
    text={done(work.exported)}
    problems={work.exported.problems}
    label={say("export.problems")}
    onopen={work.exported.path.endsWith(LAYOUTS) || (work.exported.files?.length ?? 0) > 1 ? undefined : () => void work.openExported(false)}
    onshow={() => void work.openExported(true)}
    onclose={() => (work.exported = null)}
  />
{/if}
{#if file.fileChanged}
  <div class="question" role="alert" data-question="file-changed">
    {#if file.chaptersChanged.length > 0}
      {say("fileChanged.chapters", { files: file.chaptersChanged.join(", ") })}
    {:else}
      {say("fileChanged.question")}
    {/if}
    <button type="button" data-answer="replace" onclick={() => void work.replaceTheirVersion()}>{say("fileChanged.replace")}</button>
    {#if copies}<button type="button" data-answer="copy" onclick={() => void work.saveAs()}>{say("fileChanged.copy")}</button>{/if}
    <button type="button" data-answer="reload" onclick={() => file.reload()}>{say("outside.reload")}</button>
    <button type="button" data-answer="keep" onclick={() => (file.fileChanged = false)}>{say("fileChanged.keep")}</button>
  </div>
{/if}
<!-- Not under the question about the next change: that one is of now. -->
{#if file.fileChanged}{:else if file.outside === "Reloaded"}
  <Told text={say("outside.reloaded")} onclose={() => (file.outside = "Nothing")} />
{:else if file.chaptersRead.length > 0}
  <Told text={say("outside.chapters", { files: file.chaptersRead.join(", ") })} onclose={() => (file.chaptersRead = [])} />
{/if}
