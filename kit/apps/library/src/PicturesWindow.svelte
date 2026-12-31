<!--
  The pictures of a library: small ones to choose from at the left, with a search and the keywords; at the right, what is
  known of the one chosen, which is saved as it is typed. **Insert** puts a copy in the document at the top of the window.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import type { OpenLibrary } from "$ui/library/open.svelte";
  import { listedPictures } from "$ui/library/pictures";
  import { NOTHING, only, type Chosen } from "$ui/library/browse";
  import ManagedList from "$ui/parts/library/ManagedList.svelte";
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
  /** The picture shown at the right, by its file. */
  let chosen: Chosen = $state.raw(NOTHING);
  /** The pictures that the document at the top of the window has copies of. */
  let inDocument: string[] = $state.raw([]);
  /** Whether files are held over the window. */
  let over = $state(false);
  let listing: { focus: () => void; find: () => void } | undefined = $state();

  const listed = $derived(listedPictures(found?.pictures ?? [], query, wanted));
  const one = $derived(found?.pictures.find((picture) => picture.file === chosen.at) ?? null);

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

  /** Asks which pictures the document has. */
  async function lookInDocument(): Promise<void> {
    const place = tools.target?.place ?? null;
    const files = place === null ? [] : await library.picturesIn(place);
    if (place === (tools.target?.place ?? null)) inDocument = files;
  }

  // Again when another document is chosen, and when the library changed.
  $effect(() => {
    void [tools.target?.place, library.revision];
    // A document that was just closed has none.
    lookInDocument().catch(() => (inDocument = []));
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
        chosen = only(kept.file);
      }
      return say("pictures.taken", { count, there });
    });
  }

  function remove(file: string): void {
    void tools.run(async () => {
      await library.changePictures({ type: "Remove", value: { files: [file] } });
      chosen = NOTHING;
      return say("pictures.removed");
    });
  }

  /** Puts a copy of the picture chosen in the document. */
  async function insert(): Promise<void> {
    if (!one) return;
    await tools.use([one.file], true);
    await lookInDocument().catch(() => {});
  }

  onMount(() => backend.onDrop((files) => void add(files), (at) => (over = at !== null)));

  /** Mod+Enter inserts, as the citations are cited. */
  function keyDown(event: KeyboardEvent): void {
    if (tools.covered) return;
    const mod = event.ctrlKey || event.metaKey;
    if (mod && event.key.toLowerCase() === "f") listing?.find();
    else if (mod && event.key === "Enter") void insert();
    else return;
    event.preventDefault();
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
      <ManagedList
        bind:this={listing}
        items={listed}
        shape={{ type: "cards" }}
        keyOf={(picture) => picture.file}
        label={say("manager.name.Pictures")}
        empty={found === null ? "" : say(found.pictures.length === 0 ? "pictures.empty" : "pictures.nothing")}
        choice={{ chosen, onchoose: (next) => (chosen = next), onopen: () => void insert(), ondelete: () => one && remove(one.file) }}
        bind:query
        searchLabel={say("pictures.search")}
        keywords={found?.keywords}
        bind:wanted
      >
        {#snippet row(picture)}
          <SmallPicture {library} file={picture.file} missing={picture.missing} />
          <span class="name">{picture.caption || picture.file}</span>
          {#if picture.credit}<span class="credit">{picture.credit}</span>{/if}
          {#if inDocument.includes(picture.file)}<span class="badge">{say("library.inDocument")}</span>{/if}
        {/snippet}
      </ManagedList>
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
            oninsert={() => void insert()}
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
  .tools {
    display: flex;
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
  .badge {
    align-self: flex-start;
  }
</style>
