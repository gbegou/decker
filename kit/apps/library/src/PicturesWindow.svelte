<!--
  The pictures of a library: small ones to choose from at the left, with a search and the keywords; at the right, what is
  known of the one chosen, which is saved as it is typed. **Insert** puts a copy in the document at the top of the window.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import type { OpenLibrary } from "$ui/library/open.svelte";
  import { listedPictures } from "$ui/library/pictures";
  import { toggled } from "$ui/parts/bibliography/keywords";
  import ManagerFrame from "$ui/parts/library/ManagerFrame.svelte";
  import type { LibraryPictures } from "$ui/wire/LibraryPictures";
  import { say } from "$ui/words/words";
  import type { Dropped, LibraryBackend } from "./backend";
  import PictureDetail from "./PictureDetail.svelte";
  import SmallPicture from "./SmallPicture.svelte";
  import type { Tools } from "./tools";

  interface Props {
    backend: LibraryBackend;
    library: OpenLibrary;
    tools: Tools;
  }
  let { backend, library, tools }: Props = $props();

  let found = $state.raw<LibraryPictures | null>(null);
  let query = $state("");
  /** The keywords a picture must have to be listed. */
  let wanted: string[] = $state([]);
  /** The file of the picture shown at the right. */
  let chosen: string | null = $state(null);
  /** Whether files are held over the window. */
  let over = $state(false);
  let searchBox: HTMLInputElement | undefined = $state();

  const listed = $derived(listedPictures(found?.pictures ?? [], query, wanted));
  const one = $derived(found?.pictures.find((picture) => picture.file === chosen) ?? null);

  // The list is asked again whenever the file changes, here or elsewhere.
  $effect(() => {
    void library.revision;
    let late = false;
    void library.pictures().then((pictures) => {
      if (late || !pictures) return;
      found = pictures;
      // A keyword no picture has any more would hide them all.
      wanted = wanted.filter((word) => pictures.keywords.some((known) => known.keyword === word));
    });
    return () => (late = true);
  });

  /** Copies files into the library, as one step of undo, and shows the last. */
  async function add(files: Dropped[]): Promise<void> {
    if (files.length === 0) return;
    const group = Date.now();
    await tools.run(async () => {
      let [count, there] = [0, 0];
      for (const file of files) {
        const kept = await library.keepPicture(file, group);
        if (kept.how === "New") count += 1;
        else there += 1;
        chosen = kept.file;
      }
      return say("pictures.taken", { count, there });
    });
  }

  function remove(file: string): void {
    void tools.run(async () => {
      await library.changePictures({ type: "Remove", value: { files: [file] } });
      chosen = null;
      return say("pictures.removed");
    });
  }

  const insert = (file: string): void => void tools.use([file], true);

  onMount(() => backend.onDrop((files) => void add(files), (at) => (over = at !== null)));

  /** The arrows go from one picture to the next; Mod+Enter inserts, as the citations are cited. */
  function keyDown(event: KeyboardEvent): void {
    if (tools.covered) return;
    const mod = event.ctrlKey || event.metaKey;
    if (mod && event.key.toLowerCase() === "f") searchBox?.focus();
    else if (mod && event.key === "Enter" && chosen) insert(chosen);
    else return;
    event.preventDefault();
  }

  /** Moves among the small pictures with the arrows. */
  function move(event: KeyboardEvent): void {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const cards = [...(event.currentTarget as HTMLElement).querySelectorAll<HTMLElement>("[role=option]")];
    const next = cards[cards.indexOf(document.activeElement as HTMLElement) + step];
    next?.focus();
    next?.click();
  }
</script>

<svelte:window onkeydown={keyDown} />

<div class="pictures" class:over>
  <ManagerFrame title={say("manager.name.Pictures")} count={say("pictures.count", { count: found?.pictures.length ?? 0 })} hint={say("pictures.pick")} windowed busy={one !== null}>
    {#snippet head()}{/snippet}
    {#snippet list()}
      <div class="tools">
        <button type="button" onclick={() => void backend.choosePictures().then(add)}>{say("pictures.add")}</button>
      </div>
      <input type="search" bind:this={searchBox} bind:value={query} aria-label={say("pictures.search")} placeholder={say("pictures.search")} />
      {#if found && found.keywords.length > 0}
        <div class="keywords" role="group" aria-label={say("manager.keywords")}>
          {#each found.keywords as { keyword, count } (keyword)}
            <button type="button" class="chip" aria-pressed={wanted.includes(keyword)} onclick={() => (wanted = toggled(wanted, keyword))}>{keyword} <span class="count">{count}</span></button>
          {/each}
        </div>
      {/if}
      <!-- svelte-ignore a11y_interactive_supports_focus (the options take the keyboard) -->
      <div class="cards" role="listbox" aria-label={say("manager.name.Pictures")} onkeydown={move}>
        {#each listed as picture, rank (picture.file)}
          <!-- svelte-ignore a11y_click_events_have_key_events (the arrows choose, Mod+Enter inserts) -->
          <div
            class="card"
            role="option"
            tabindex={picture.file === chosen || (rank === 0 && !listed.some((other) => other.file === chosen)) ? 0 : -1}
            aria-selected={picture.file === chosen}
            onclick={() => (chosen = picture.file)}
            ondblclick={() => insert(picture.file)}
          >
            <SmallPicture {library} file={picture.file} missing={picture.missing} />
            <span class="name">{picture.caption || picture.file}</span>
            {#if picture.credit}<span class="credit">{picture.credit}</span>{/if}
          </div>
        {/each}
      </div>
      {#if found && listed.length === 0}
        <p class="hint">{found.pictures.length === 0 ? say("pictures.empty") : say("pictures.nothing")}</p>
      {/if}
    {/snippet}
    {#snippet detail()}
      {#if one}
        {#key one.file}
          <PictureDetail
            {library}
            picture={one}
            known={found?.keywords ?? []}
            mayInsert={tools.target !== null}
            onset={(file, texts) => void tools.run(() => library.changePictures({ type: "Set", value: { file, texts } }))}
            oninsert={() => insert(one.file)}
            onremove={() => remove(one.file)}
          />
        {/key}
      {/if}
    {/snippet}
  </ManagerFrame>
</div>

<style>
  .pictures {
    height: 100%;
  }
  .over {
    outline: 2px dashed var(--accent);
    outline-offset: -4px;
  }
  .tools,
  .keywords {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .keywords .count {
    color: var(--ink-soft);
  }
  .keywords [aria-pressed="true"] {
    background-color: var(--accent-soft);
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
    gap: 8px;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
    padding: 6px;
    cursor: default;
  }
  .card[aria-selected="true"] {
    border-color: var(--accent);
    background-color: var(--accent-soft);
  }
  .name,
  .credit {
    overflow: hidden;
    font-size: var(--text-small);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .credit {
    color: var(--ink-soft);
  }
</style>
