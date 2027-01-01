<!--
  A window of decker Library: the start screen, the bibliography, the notations or the pictures.

  A window shows one file and a file has one window: the Rust side sees to that (it brings the
  window there is to the front). The first time, there is no library: the window asks for one.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import type { IconName } from "$ui/icons/icons";
  import { askLibraries, OpenLibrary } from "$ui/library/open.svelte";
  import StartScreen from "$ui/parts/StartScreen.svelte";
  import { forget, recent, remember } from "$ui/settings/settings";
  import type { LibraryKind } from "$ui/wire/LibraryKind";
  import { say } from "$ui/words/words";
  import type { LibraryBackend } from "./backend";
  import BibliographyWindow from "./BibliographyWindow.svelte";
  import Frame from "./Frame.svelte";
  import { ALL_KINDS, kindOf, KINDS, nameOf } from "$ui/library/kinds";
  import NotationsWindow from "./NotationsWindow.svelte";
  import PicturesWindow from "./PicturesWindow.svelte";

  interface Props {
    backend: LibraryBackend;
  }
  let { backend }: Props = $props();

  let library: OpenLibrary | null = $state.raw(null);
  /** What the person came for, while there is no library to show for it. */
  let wanted: LibraryKind | null = $state(null);
  /** Whether what to show is known: nothing flashes before. */
  let ready = $state(false);
  let failure: string | null = $state(null);
  let lately = $state(recent(localStorage));
  /** The document that asked for this window. */
  let from: string | null = $state(null);

  async function show(kind: LibraryKind, path: string | null): Promise<void> {
    failure = null;
    try {
      const open = await OpenLibrary.open(backend, kind, path);
      wanted = kind;
      if (!open) return;
      library = open;
      remember(localStorage, open.state.path);
      backend.showing(kind, open.state.path);
    } catch (error) {
      const why = error instanceof Error ? error.message : String(error);
      failure = path ? say("manager.failed", { why }) : why;
      if (path) forget(localStorage, path);
    }
    lately = recent(localStorage);
  }

  // The window has the name of its library. An effect, because the language chosen in another program may come after the
  // file (`followLanguage`): written once, the title would stay in English above a page in French.
  $effect(() => {
    if (library) window.document.title = `${nameOf(library.state.kind, library.state.path)} – ${say(`manager.name.${library.state.kind}`)}`;
  });

  /** Takes a file as the person's own library, and shows it. */
  async function own(kind: LibraryKind, path: string | null | undefined, isNew: boolean): Promise<void> {
    if (!path) return;
    try {
      if (isNew) await askLibraries(backend, { type: "Create", value: { kind, path } });
      await askLibraries(backend, { type: "Choose", value: { kind, path } });
    } catch (error) {
      failure = say("manager.failed", { why: error instanceof Error ? error.message : String(error) });
      return;
    }
    await show(kind, null);
  }

  async function openAny(): Promise<void> {
    const path = await backend.chooseAnyLibrary();
    if (path) await show(kindOf(path), path);
  }

  onMount(() => {
    // Heard first: another document may ask while the page starts.
    const stop = backend.onAsked((place) => {
      if (place) from = place;
    });
    void backend.asked().then(async (asked) => {
      if (asked) {
        from = asked.from;
        await show(asked.kind, asked.path);
      }
      ready = true;
    });
    return stop;
  });

  interface Action {
    name: string;
    icon: IconName;
    run: () => void;
    shortcut?: string;
  }
  /** What the start screen offers: a library of the kind asked for, or one of all. */
  const actions: Action[] = $derived.by(() => {
    const kind = wanted;
    if (!kind) {
      return [
        ...ALL_KINDS.map((one): Action => ({ name: say(`manager.name.${one}`), icon: KINDS[one].icon, run: () => void show(one, null) })),
        { name: say("manager.openFile"), icon: "folder", run: () => void openAny(), shortcut: "Mod+O" },
      ];
    }
    return [
      { name: say(`manager.choose.${kind}`), icon: "folder", run: () => void backend.chooseLibrary?.(kind).then((path) => own(kind, path, false)) },
      { name: say("manager.create"), icon: "newFile", run: () => void backend.chooseNewLibrary(kind).then((path) => own(kind, path, true)) },
    ];
  });
</script>

{#if library}
  <Frame {backend} {library} {from}>
    {#snippet content(tools)}
      {#if library?.state.kind === "Bibliography"}
        <BibliographyWindow {backend} {library} {tools} />
      {:else if library?.state.kind === "Pictures"}
        <PicturesWindow {backend} {library} {tools} />
      {:else if library}
        <NotationsWindow {backend} {library} {tools} />
      {/if}
    {/snippet}
  </Frame>
{:else if ready}
  <StartScreen
    title={wanted ? say(`manager.name.${wanted}`) : say("manager.title")}
    lead={wanted ? say(`manager.first.${wanted}`) : say("manager.lead")}
    {actions}
    lately={wanted ? [] : lately}
    onopen={(path) => void show(kindOf(path), path)}
    {failure}
    hint={wanted === "Bibliography" ? say("manager.firstHint") : undefined}
  />
{/if}
