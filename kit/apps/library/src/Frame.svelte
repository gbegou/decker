<!--
  What every window of decker Library has around its list: the name of the file and whose it is,
  Undo and Redo, the document the entries go to, the options and the help; and at the bottom, for
  a moment, what was done or why it could not be.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { onMount } from "svelte";
  import { onMac, shownShortcut } from "$ui/commands/shortcut";
  import Icon from "$ui/icons/Icon.svelte";
  import { askLibraries, libraryOptions, type OpenLibrary } from "$ui/library/open.svelte";
  import { toldApart } from "$ui/library/places";
  import { diagnosis } from "$ui/diagnosis/diagnosis.svelte";
  import type { ManagerOptions } from "$ui/wire/ManagerOptions";
  import type { OnClash } from "$ui/wire/OnClash";
  import type { OpenPlace } from "$ui/wire/OpenPlace";
  import { say, told } from "$ui/words/words";
  import type { LibraryBackend } from "./backend";
  import HelpBox from "./HelpBox.svelte";
  import { ALL_KINDS, kindOf, KINDS, nameOf } from "$ui/library/kinds";
  import OptionsBox from "./OptionsBox.svelte";
  import type { Tools } from "./tools";

  interface Props {
    backend: LibraryBackend;
    library: OpenLibrary;
    /** The document that asked for the window: the entries go to it at first. */
    from: string | null;
    content: Snippet<[Tools]>;
  }
  let { backend, library, from, content }: Props = $props();

  let options = $state.raw<ManagerOptions | null>(null);
  let places: OpenPlace[] = $state.raw([]);
  /** The document the person chose for the entries. */
  let chosen: string | null = $state(null);
  let box: "options" | "help" | null = $state(null);
  let said: { text: string; failed: boolean; path?: string } | null = $state(null);
  /** Entries the document has with another content: what to do with them is asked. */
  let clash: { names: string[]; keys: string[]; insert: boolean; place: OpenPlace } | null = $state.raw(null);
  let forget: ReturnType<typeof setTimeout> | undefined;

  const target = $derived(places.find((one) => one.place === chosen) ?? places[0] ?? null);
  const kind = $derived(library.state.kind);
  const own = $derived(options ? KINDS[kind].own(options) === library.state.path : null);

  // A document that asks for the window is the one to cite in.
  $effect(() => {
    if (from) chosen = from;
    void lookForPlaces();
  });

  /** Asks which documents are open in the other apps, for the entries to go to. */
  async function lookForPlaces(): Promise<void> {
    try {
      places = toldApart(await library.places());
    } catch {
      // The other apps cannot be asked: the library is of use without them.
      places = [];
    }
    // Another window may have made this file the person's own, or changed a choice. Not under the
    // box that changes them; but a box asked for before they were read waits for them.
    if (box !== "options" || !options) options = await libraryOptions(backend);
  }

  onMount(() => () => clearTimeout(forget));

  // The diagnostics say what this window shows.
  $effect(() => diagnosis()?.describing(() => [`library: ${kind}, session ${library.session}, revision ${library.state.revision}, error ${library.state.error ?? "none"}`]));

  /** Says what was done, or why it could not be, at the bottom of the window. */
  function tell(text: string, failed: boolean, path?: string): void {
    clearTimeout(forget);
    said = text === "" ? null : { text, failed, path };
    // A failure stays until it is closed: it may say what to do. So does a file that can be opened.
    if (!failed && !path) forget = setTimeout(() => (said = null), 6000);
  }

  /** Opens the file just written, or shows it in its folder. */
  function open(show: boolean): void {
    const path = said?.path;
    if (path) void run(() => backend.openExported(path, show));
  }

  // What is asked is done in the order it was asked: each step finds what the one before left.
  let last: Promise<unknown> = Promise.resolve();
  function run(job: Parameters<Tools["run"]>[0]): Promise<boolean> {
    const done = last.then(() => attempt(job));
    last = done;
    return done;
  }

  /** Does one thing asked and says how it went: `true` when it was done. */
  async function attempt(job: Parameters<Tools["run"]>[0]): Promise<boolean> {
    try {
      const done = (await job()) ?? "";
      if (typeof done === "string") tell(done, false);
      else tell(done.text, false, done.path);
      return true;
    } catch (error) {
      tell(error instanceof Error ? error.message : String(error), true);
      return false;
    }
  }

  /** Puts entries in the document at `place`. When it has some of these names with another content, the person is asked, and this is called again with the answer. */
  async function give(names: string[], insert: boolean, onClash: OnClash, place: OpenPlace): Promise<void> {
    await run(async () => {
      const { clashes, renamed, credited } = await library.use(names, place.place, { insert, clash: onClash });
      if (clashes.length > 0) {
        clash = { names, keys: clashes, insert, place };
        return null;
      }
      // Under another key there than here: what is written in the text is that one.
      if (renamed.length > 0) return say(insert ? "manager.citedAs" : "manager.addedAs", { name: place.name, keys: renamed.map(([, key]) => key).join(", ") });
      if (credited) return say("manager.insertedCredited", { name: place.name });
      return say(insert ? (kind === "Bibliography" ? "manager.cited" : "manager.inserted") : "manager.added", { name: place.name });
    });
  }

  /** Gives again what the document has with another content, now that the person said what to do. */
  function answer(onClash: OnClash): void {
    if (clash) void give(clash.names, clash.insert, onClash, clash.place);
    clash = null;
  }

  const tools: Tools = {
    get target() {
      return target;
    },
    get places() {
      return places;
    },
    get options() {
      return options;
    },
    get covered() {
      return box !== null || clash !== null;
    },
    chose: (next) => (options = next),
    run,
    async use(names, insert) {
      await lookForPlaces();
      if (target && names.length > 0) await give(names, insert, "Ask", target);
      else await run(() => Promise.reject(new Error(say("manager.noTarget"))));
    },
  };

  /** Takes this file as the person's own library. */
  async function makeOwn(): Promise<void> {
    await run(async () => {
      await askLibraries(backend, { type: "Choose", value: { kind, path: library.state.path } });
      options = await libraryOptions(backend);
      return say("manager.made");
    });
  }

  /** Asks for a file, and shows it in a window of its own: what is typed here stays. */
  async function openFile(): Promise<void> {
    const path = await backend.chooseAnyLibrary();
    if (path) await run(() => backend.showLibrary(kindOf(path), path));
  }

  const mac = onMac();
  /** The settings are about papers, keys and their files: a library of pictures has none. */
  const hasSettings = $derived(kind !== "Pictures");
  function keyDown(event: KeyboardEvent): void {
    const mod = mac ? event.metaKey : event.ctrlKey;
    const typing = event.target instanceof HTMLElement && event.target.closest("input, textarea, select") !== null;
    const key = event.key.toLowerCase();
    if (event.key === "F1") box = "help";
    else if (mod && key === "o") void openFile();
    else if (mod && key === "," && hasSettings) box = "options";
    else if (mod && key === "w") backend.closeSelf();
    else if (mod && key === "z" && !typing) void run(() => library.step(!event.shiftKey));
    else if (mod && key === "y" && !typing) void run(() => library.step(false));
    else return;
    event.preventDefault();
  }
</script>

<svelte:window onkeydown={keyDown} onfocus={() => void lookForPlaces()} />

<div class="window">
  <header>
    <h1 data-tip={library.state.path}>{nameOf(kind, library.state.path)}</h1>
    {#if own === true}
      <span class="badge" data-tip={say("manager.ownHelp")}>{say("manager.own")}</span>
    {:else if own === false}
      <span class="badge warn" data-tip={say("manager.otherHelp")}>{say("manager.other")}</span>
      <button type="button" class="link" onclick={() => void makeOwn()}>{say("manager.makeOwn")}</button>
    {/if}
    <span class="gap"></span>
    <button
      type="button"
      class="quiet icon"
      disabled={!library.state.undo}
      aria-label={say("manager.undo")}
      data-tip="{library.state.undo ? say('manager.undoStep', { step: library.state.undo }) : say('manager.undo')} ({shownShortcut('Mod+Z', mac)})"
      onclick={() => void run(() => library.step(true))}><Icon name="undo" /></button>
    <button
      type="button"
      class="quiet icon"
      disabled={!library.state.redo}
      aria-label={say("manager.redo")}
      data-tip="{library.state.redo ? say('manager.redoStep', { step: library.state.redo }) : say('manager.redo')} ({shownShortcut('Mod+Shift+Z', mac)})"
      onclick={() => void run(() => library.step(false))}><Icon name="redo" /></button>
    <label class="target">
      <span>{say("manager.target")}</span>
      <select value={target?.place ?? ""} data-tip={target?.place ?? say("manager.noTarget")} disabled={places.length === 0} onchange={(event) => (chosen = event.currentTarget.value)}>
        {#each places as place (place.place)}
          <option value={place.place} title={place.place}>{place.name}</option>
        {:else}
          <option value="">{say("manager.noTarget")}</option>
        {/each}
      </select>
    </label>
    {#each ALL_KINDS.filter((one) => one !== kind) as other (other)}
      <button type="button" class="quiet" onclick={() => void run(() => backend.showLibrary(other, null))}>{say(`manager.show.${other}`)}</button>
    {/each}
    <button type="button" class="quiet" data-tip="{say('manager.openFile')} ({shownShortcut('Mod+O', mac)})" onclick={() => void openFile()}>{say("manager.openFile")}</button>
    {#if hasSettings}<button type="button" class="quiet" data-tip="{say('manager.options')} ({shownShortcut('Mod+,', mac)})" onclick={() => (box = "options")}>{say("manager.options")}</button>{/if}
    <button type="button" class="quiet" data-tip="{say('manager.help')} (F1)" onclick={() => (box = "help")}>{say("manager.help")}</button>
  </header>
  {#if library.state.error}
    <p class="notice" role="alert">{say("manager.unreadable", { why: library.state.error })}</p>
  {:else if library.state.old_encoding}
    <p class="notice" role="status">{say("manager.oldEncoding")}</p>
  {/if}
  <main>{@render content(tools)}</main>
  {#if clash}
    <div class="notice ask" role="alert">
      <p>{say("manager.clash", { name: clash.place.name, keys: clash.keys.join(", ") })}</p>
      <button type="button" onclick={() => answer("Replace")}>{say("manager.replace")}</button>
      {#if kind === "Bibliography"}<button type="button" onclick={() => answer("KeepBoth")}>{say("manager.keepBoth")}</button>{/if}
      <button type="button" onclick={() => (clash = null)}>{say("manager.keep")}</button>
    </div>
  {/if}
  {#if said}
    <div class="toast" role={said.failed ? "alert" : "status"}>
      <span>{told(said.text)}</span>
      {#if said.path}
        <button type="button" onclick={() => open(false)}>{say("export.open")}</button>
        <button type="button" onclick={() => open(true)}>{say("export.show")}</button>
      {/if}
      <button type="button" class="quiet icon" aria-label={say("manager.close")} data-tip={say("manager.close")} onclick={() => (said = null)}><Icon name="close" /></button>
    </div>
  {/if}
</div>

{#if box === "options" && options}
  <OptionsBox {backend} {options} {kind} ondone={(next) => ((options = next ?? options), (box = null))} />
{:else if box === "help"}
  <HelpBox {kind} onclose={() => (box = null)} />
{/if}

<style>
  .window {
    display: flex;
    flex-direction: column;
    height: 100vh;
    background: var(--panel);
  }
  header {
    flex: none;
    display: flex;
    align-items: center;
    /* In a narrow window the last buttons go to a second line, and the name stays readable. */
    flex-wrap: wrap;
    gap: var(--space-3);
    min-height: 40px;
    padding: var(--space-2) var(--space-5);
    border-bottom: 1px solid var(--line);
  }
  header button {
    white-space: nowrap;
  }
  h1 {
    min-width: 0;
    max-width: 100%;
    overflow: hidden;
    font-size: var(--text-title);
    letter-spacing: 0;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .gap {
    flex: 1;
  }
  .target {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin-left: var(--space-4);
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .target select {
    width: 170px;
  }
  main {
    flex: 1;
    min-height: 0;
  }
  .toast {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }
  .toast button {
    flex: none;
    white-space: nowrap;
  }
  .notice {
    padding: var(--space-4) var(--space-5);
    background: var(--warning-soft);
    font-size: var(--text-small);
  }
  .ask {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-4);
  }
  .ask p {
    flex: 1;
  }
</style>
