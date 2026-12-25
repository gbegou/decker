<!--
  The sections of the document, as a list. A click goes to the section. The menu of a chapter
  (right click, or the menu key) keeps it in a file of its own, or in the main file, and opens one
  that has its own, which shows a sheet, in a window alone.

  The list is asked again from the session whenever the document changes (its
  `revision` grows).
-->
<script lang="ts">
  import type { OpenDocument } from "../document/open.svelte";
  import type { OutlineEntry } from "../wire/OutlineEntry";
  import Icon from "../icons/Icon.svelte";
  import { say } from "../words/words";
  import ContextMenu, { type Line } from "./ContextMenu.svelte";

  interface Props {
    document: OpenDocument;
    /** Called after a click, so that the app gives the keyboard back to the pages. */
    onwent?: () => void;
    /** Opens a chapter alone, from its file. */
    onalone?: (file: string) => void;
  }
  let { document, onwent, onalone }: Props = $props();

  let entries: OutlineEntry[] = $state([]);
  /** The menu that is open: of which chapter, and where. */
  let menu: { entry: OutlineEntry; x: number; y: number } | null = $state(null);

  $effect(() => {
    // Reading `revision` here is what makes this run again after every change.
    void document.revision;
    void document.outline().then((found) => (entries = found));
  });

  /** Puts the caret at the start of a heading; the pages scroll to it. */
  function go(entry: OutlineEntry): void {
    const at = { block: entry.block, part: { type: "Body" as const }, offset: 0 };
    document.input({ type: "Select", value: { type: "Text", value: { anchor: at, focus: at } } });
    onwent?.();
  }

  /** Opens the menu of a chapter; the other sections have none. */
  function openMenu(event: MouseEvent, entry: OutlineEntry): void {
    // The files of the chapters are changed in the main document.
    if (!entry.chapter || document.chapter) return;
    event.preventDefault();
    menu = { entry, x: event.clientX, y: event.clientY };
  }

  /** The lines of the menu of a chapter. */
  function lines(entry: OutlineEntry): Line[] {
    const { file } = entry;
    const inFile = file !== null;
    const alone = inFile && onalone ? [{ label: say("outline.openChapter"), name: "openChapter", run: () => onalone(file) }] : [];
    return [
      ...alone,
      {
        label: say(inFile ? "outline.keepInMain" : "outline.keepInFile"),
        name: inFile ? "keepInMain" : "keepInFile",
        run: () => document.keepChapters(!inFile, [entry.block]),
      },
    ];
  }
</script>

<nav class="pane outline" aria-label={say("outline.title")}>
  <h2 class="pane-title">{say("outline.title")}</h2>
  {#each entries as entry (entry.block)}
    <button type="button" class="row-button" style:padding-left="{(entry.level - 1) * 14 + 12}px" data-tip={entry.file ? say("outline.file", { file: entry.file }) : undefined} oncontextmenu={(event) => openMenu(event, entry)} onclick={() => go(entry)}>
      <span>{entry.title}</span>{#if entry.file}<Icon name="file" />{/if}
    </button>
  {:else}
    <p>{say("outline.empty")}</p>
  {/each}
</nav>
{#if menu}
  <ContextMenu lines={lines(menu.entry)} x={menu.x} y={menu.y} label={menu.entry.title} onclose={() => (menu = null)} />
{/if}

<style>
  .outline {
    overflow: auto;
  }
  button {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: none;
    min-height: 26px;
    padding: 3px 12px;
    border-radius: 0;
  }
  span {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  button :global(svg) {
    flex: none;
    color: var(--ink-soft);
  }
  p {
    padding: 4px 12px;
    color: var(--ink-soft);
  }
</style>
