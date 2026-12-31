<!--
  The bibliography manager: the entries of the document's `.bib` files, as a list beside the
  pages, with a form to add and edit them.

  The list is asked again from the session whenever the document changes (its `revision`
  grows). Every change of an entry goes through `document.changeBibEntries`: the session writes
  the `.bib` file without touching what it did not change, and the change is one step of
  undo. "Cite" puts a citation of the entry at the caret.

  The panel is drawn by `ManagerFrame.svelte`, in a window of its own or beside the pages: the
  same component either way (see `panels/panels.ts`). "Cite" and "Insert" go through the
  session, so they entry from another window; `onwent` then asks the pages' window to show the
  place and take the keyboard.

  The panel has two sources, this document's entries and the person's library
  (`LibraryList.svelte`), and two views of each: the entries, and their keywords
  (`KeywordsView.svelte`). A keyword chosen in either filters the list; the search box
  matches keywords too.
-->
<script lang="ts">
  import type { OpenDocument } from "../../document/open.svelte";
  import type { CitationUse } from "../../wire/CitationUse";
  import type { ImportReport } from "../../wire/ImportReport";
  import type { LibraryView } from "../../wire/LibraryView";
  import type { BibEntryRow } from "../../wire/BibEntryRow";
  import type { BibEntryEdit } from "../../wire/BibEntryEdit";
  import type { BibEntries } from "../../wire/BibEntries";
  import { say, told } from "../../words/words";
  import ManagerFrame from "../library/ManagerFrame.svelte";
  import UnsavedForm from "../library/UnsavedForm.svelte";
  import SourceTabs from "../library/SourceTabs.svelte";
  import KeywordsView from "./KeywordsView.svelte";
  import LibraryList from "./LibraryList.svelte";
  import PasteImport from "./PasteImport.svelte";
  import BibEntryForm from "./BibEntryForm.svelte";
  import BibEntryItem from "./BibEntryItem.svelte";
  import { byKeywords, mergeKnown, toggled } from "./keywords";
  import { citationOf, editOf, emptyBibEntry, filterBibEntries, importLine, sortBibEntries, type SortBy } from "./bibEntries";
  import Icon from "../../icons/Icon.svelte";

  interface Props {
    document: OpenDocument;
    /** Grows when the person asks for a new entry (a command): the form opens. */
    newRequest?: number;
    /** Called after a click that goes to the pages, so that the app gives them the keyboard. */
    onwent?: () => void;
    /** Whether the manager is in a window of its own: the search box has the keyboard from the start. */
    windowed?: boolean;
    /** Moves the manager between the side of the pages and a window of its own. */
    onplace?: () => void;
  }
  let { document, newRequest = 0, onwent, windowed = false, onplace }: Props = $props();

  const SORTS: SortBy[] = ["author", "year", "title", "key", "uses"];

  let entries = $state<BibEntries | null>(null);
  let query = $state("");
  let sort: SortBy = $state("author");
  /** The work in the form, and the key it has in the file (`null` for a new one). */
  let editing: { entry: BibEntryEdit; old: string | null; keywords: string[] } | null = $state(null);
  /** The form, asked whether it holds something not saved before it goes away. */
  let form: BibEntryForm | undefined = $state();
  /** What to do once the person agreed to drop what the form holds; `null`: nothing waits. */
  let leaving: (() => void) | null = $state.raw(null);
  /** Whose entries are listed: this document's or the library's. */
  let source: "document" | "library" = $state("document");
  /** Whether the list shows the entries or their keywords. */
  let mode: "entries" | "keywords" = $state("entries");
  let library = $state<LibraryView | null>(null);
  /** The keywords the list is filtered by. */
  let picked = $state<string[]>([]);
  /** How many rows of the document's entries are drawn (a long list is drawn in pages). */
  let limit = $state(100);
  /** Whether "Keep only cited entries" waits for a yes. */
  let sure = $state(false);
  let pasting = $state(false);
  /** What the last change said, or why it failed. */
  let said = $state("");
  let failed = $state(false);
  let fileField: HTMLInputElement | undefined = $state();
  /** The search box, which has the keyboard when the manager opens in a window. */
  let searchBox: HTMLInputElement | undefined = $state();

  $effect(() => {
    if (windowed) searchBox?.focus();
  });

  $effect(() => {
    void document.revision;
    void document.entries().then((found) => (entries = found));
  });

  /** Asks for the library again (`reload` reads its file again). It is not watched. */
  async function refresh(reload = false): Promise<void> {
    library = await document.library(reload);
    entries = await document.entries();
  }
  // The library is read when the panel opens.
  $effect(() => {
    void refresh(false);
  });

  // Its file was changed elsewhere: in decker Library, by another program.
  $effect(() => {
    if (document.libraryRevision > 0) void refresh(true);
  });

  // A request for a new entry (the command) opens the form.
  let seen = 0;
  $effect(() => {
    if (newRequest !== seen) {
      seen = newRequest;
      newBibEntry();
    }
  });

  const shown = $derived(sortBibEntries(byKeywords(filterBibEntries(entries?.entries ?? [], query), picked), sort));
  const shownLibrary = $derived(sortBibEntries(byKeywords(filterBibEntries(library?.entries ?? [], query), picked), sort));
  const known = $derived(mergeKnown(entries?.keywords ?? [], library?.keywords ?? []));
  const inLibrary = $derived(new Set((library?.entries ?? []).map((entry) => entry.key)));
  /** The cited entries the document lacks and the library has. */
  const missing = $derived((entries?.unknown ?? []).filter((key) => inLibrary.has(key)));
  /** The entries of the first file that are never cited: what "Keep only cited entries" removes. */
  const uncited = $derived(
    (entries?.entries ?? []).filter((entry) => entry.file === entries?.files[0] && entries.uncited.includes(entry.key)),
  );
  /** The entries of the document the library lacks: they can go there at once. */
  const unsent = $derived((entries?.entries ?? []).filter((entry) => entry.in_library === false).map((entry) => entry.key));
  const keys = $derived((entries?.entries ?? []).map((entry) => entry.key));

  /** Does `next`, which takes the place of the form: asks first when the form holds something typed. */
  function leaveForm(next: () => void): void {
    if (editing !== null && form?.changed()) leaving = next;
    else next();
  }

  /** Opens the form on an entry, or on an empty one (`old` is `null`). */
  function openForm(entry: BibEntryEdit, old: string | null, keywords: string[]): void {
    leaveForm(() => {
      pasting = false;
      editing = { entry, old, keywords };
    });
  }

  function newBibEntry(): void {
    source = "document";
    openForm(emptyBibEntry(), null, []);
  }

  /** Runs a change of the entries; says what it did, or why it could not. */
  async function change(job: () => Promise<string | null | undefined>): Promise<boolean> {
    try {
      said = (await job()) ?? "";
      failed = false;
      return true;
    } catch (error) {
      said = String(error instanceof Error ? error.message : error);
      failed = true;
      return false;
    }
  }

  /** The words that tell what an import did. */
  function reportLine(report: ImportReport): string {
    const why = report.duplicates.map((one) =>
      say("bibliography.reportSame", { key: one.key, of: one.of, why: say(`bibliography.why.${one.reason}`) }),
    );
    const taken = report.renamed.map(([taken, key]) => say("bibliography.reportTaken", { taken, key }));
    return [importLine(report), ...taken, ...why].join(" ");
  }

  async function save(entry: BibEntryEdit): Promise<void> {
    const old = editing?.old ?? null;
    const file = old === null ? null : (entries?.entries.find((one: BibEntryRow) => one.key === old)?.file ?? null);
    const done = await change(async () => {
      await document.changeBibEntries({ type: "Put", value: { old, entry } }, file);
      return null;
    });
    if (done) {
      leaving = null;
      editing = null;
    }
  }

  async function importText(text: string): Promise<void> {
    const done = await change(async () => {
      const report = (await document.changeBibEntries({ type: "Import", value: { text } })).import;
      return report ? reportLine(report) : null;
    });
    if (done) pasting = false;
  }

  /** Reads the file chosen and imports it. */
  async function chosen(event: Event): Promise<void> {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (file) await importText(await file.text());
  }

  function edit(entry: BibEntryRow): void {
    openForm(editOf(entry), entry.key, entry.keywords);
  }

  function act(entry: BibEntryRow, job: () => Promise<unknown>): void {
    void change(async () => {
      await job();
      return null;
    });
  }

  function cite(entry: BibEntryRow): void {
    document.input({ type: "Put", value: [citationOf(entry.key)] });
    onwent?.();
  }

  /** Renames a keyword in the entries of the source shown (a merge is a rename to another keyword). */
  async function renameKeyword(from: string, to: string): Promise<void> {
    await change(async () => {
      if (source === "library") {
        const done = await document.changeLibrary({ type: "RenameKeyword", value: { from, to } });
        await refresh(false);
        return say("keywords.changed", { count: done.count });
      }
      return forEachFile((file) => document.changeBibEntries({ type: "RenameKeyword", value: { from, to } }, file));
    });
  }

  /** Takes a keyword out of every entry of the source shown. */
  async function deleteKeyword(keyword: string): Promise<void> {
    await change(async () => {
      if (source === "library") {
        const done = await document.changeLibrary({ type: "DeleteKeyword", value: { keyword } });
        await refresh(false);
        return say("keywords.changed", { count: done.count });
      }
      return forEachFile((file) => document.changeBibEntries({ type: "DeleteKeyword", value: { keyword } }, file));
    });
  }

  /** Makes a change in each bibliography file of the document, and says how many entries changed. */
  async function forEachFile(job: (file: string) => Promise<{ count: number }>): Promise<string> {
    let count = 0;
    for (const file of entries?.files ?? []) count += (await job(file)).count;
    return say("keywords.changed", { count });
  }

  /** The Keywords view's "Show the entries": filters by the keyword and goes to the list. */
  function showKeyword(keyword: string): void {
    picked = [keyword];
    mode = "entries";
  }

  /** Removes the entries that are never cited from the first file: one step of undo. */
  async function keepCited(): Promise<void> {
    sure = false;
    const file = entries?.files[0] ?? null;
    await change(async () => {
      const done = await document.changeBibEntries({ type: "RemoveUncited" }, file);
      return say("library.removed", { count: done.count });
    });
  }

  /** Copies into the document the cited entries it lacks and the library has. */
  async function addMissing(): Promise<void> {
    await change(async () => {
      const done = await document.changeBibEntries({ type: "FromLibrary", value: { keys: missing, clash: "Ask", cite: false } });
      await refresh(false);
      return say("library.added", { keys: done.copied.join(", ") });
    });
  }

  /** Writes an entry of the document into the library file. */
  async function send(sent: string[]): Promise<void> {
    await change(async () => {
      const done = await document.changeLibrary({ type: "Send", value: { keys: sent } });
      await refresh(false);
      return say("library.sent", { count: done.count });
    });
  }

  /** Takes the library's version of an entry of the document. */
  async function update(entry: BibEntryRow): Promise<void> {
    await change(async () => {
      await document.changeBibEntries({ type: "FromLibrary", value: { keys: [entry.key], clash: "Replace", cite: false } }, entry.file);
      await refresh(false);
      return null;
    });
  }

  function go(use: CitationUse): void {
    document.input({ type: "Select", value: { type: "Text", value: { anchor: use.at, focus: use.at } } });
    onwent?.();
  }
</script>

<ManagerFrame
  title={say("bibliography.title")}
  count={source === "document" ? say("bibliography.count", { count: keys.length }) : ""}
  hint={say("bibliography.hint")}
  {windowed}
  {onplace}
  busy={(editing !== null || pasting) && source === "document"}
>
  {#snippet head()}
    <div class="tools tabs">
      <SourceTabs {source} onselect={(next) => ((source = next), next === "library" && void refresh(false))} />
      <span class="gap"></span>
      <div class="segments">
      <button type="button" aria-pressed={mode === "entries"} onclick={() => (mode = "entries")}>{say("bibliography.mode.entries")}</button>
      <button type="button" aria-pressed={mode === "keywords"} onclick={() => (mode = "keywords")}>{say("bibliography.mode.keywords")}</button>
      </div>
    </div>
  {/snippet}
  {#snippet detail()}
    {#if pasting && source === "document"}
      <PasteImport onimport={(text) => void importText(text)} oncancel={() => (pasting = false)} />
    {/if}
    {#if editing && source === "document"}
      {#if leaving}
        <UnsavedForm name={editing.old ?? ""} onstay={() => (leaving = null)} ondrop={() => {
          const next = leaving;
          leaving = null;
          next?.();
        }} />
      {/if}
      <!-- A form is made for one entry: another entry is another form, never the same one refilled. -->
      {#key editing}
      <BibEntryForm bind:this={form} entry={editing.entry} old={editing.old} keywords={editing.keywords} {known} separator={entries?.separator} taken={keys.filter((key) => key !== editing?.old)} makeKey={(entry) => document.makeKey(entry, editing?.old ?? null)} makesKey={editing.old === null} onsave={(entry) => void save(entry)} oncancel={() => ((leaving = null), (editing = null))} />
      {/key}
    {/if}
  {/snippet}
  {#snippet list()}
  {#if source === "document"}
    <div class="tools">
      <button type="button" class="main" onclick={newBibEntry}>{say("bibliography.new")}</button>
      <button type="button" onclick={() => leaveForm(() => ((pasting = !pasting), (editing = null)))}>{say("bibliography.paste")}</button>
      <button type="button" onclick={() => fileField?.click()}>{say("bibliography.import")}</button>
      <input bind:this={fileField} type="file" accept=".bib,.json,.txt" hidden onchange={chosen} />
    </div>
    <div class="tools">
      {#if uncited.length > 0 && !sure}
        <button type="button" onclick={() => (sure = true)}>{say("library.keepCited", { count: uncited.length })}</button>
      {/if}
      {#if missing.length > 0}
        <button type="button" onclick={() => void addMissing()}>{say("library.addMissing", { count: missing.length })}</button>
      {/if}
      {#if unsent.length > 0}
        <button type="button" onclick={() => void send(unsent)}>{say("library.sendMissing", { count: unsent.length })}</button>
      {/if}
    </div>
    {#if sure}
      <div class="sure" role="alert">
        <p>{say("library.keepCitedSure", { count: uncited.length, file: entries?.files[0] ?? "" })}</p>
        <button type="button" onclick={() => void keepCited()}>{say("library.keepCitedYes")}</button>
        <button type="button" onclick={() => (sure = false)}>{say("bibliography.cancel")}</button>
      </div>
    {/if}
  {/if}
  {#if said}
    <p class="said" class:failed role={failed ? "alert" : "status"}>{told(said)}</p>
  {/if}
  {#if source === "document" && entries && entries.unknown.length > 0}
    <p class="said failed">{say("bibliography.unknown", { keys: entries.unknown.join(", ") })}</p>
  {/if}
  {#if mode === "entries"}
    {#if source === "document" || library?.path}
    <div class="tools">
      <input type="search" bind:this={searchBox} bind:value={query} aria-label={say("bibliography.search")} placeholder={say("bibliography.search")} />
      <select bind:value={sort} aria-label={say("bibliography.sort")}>
        {#each SORTS as by (by)}
          <option value={by}>{say(`bibliography.sort.${by}`)}</option>
        {/each}
      </select>
    </div>
    {/if}
    {#if picked.length > 0}
      <div class="tools" role="group" aria-label={say("keywords.filter")}>
        {#each picked as word (word)}
          <button type="button" class="chip" onclick={() => (picked = toggled(picked, word))}>{word}<Icon name="close" size={12} /></button>
        {/each}
        <button type="button" onclick={() => (picked = [])}>{say("keywords.clearFilter")}</button>
      </div>
    {/if}
    {#if source === "library"}
      <LibraryList {document} {library} shown={shownLibrary} {known} run={change} {refresh} {onwent} />
    {:else}
      {#each shown.slice(0, limit) as entry (entry.file + entry.key)}
        <BibEntryItem
          {entry}
          oncite={() => cite(entry)}
          onedit={() => edit(entry)}
          onduplicate={() => act(entry, () => document.changeBibEntries({ type: "Duplicate", value: { key: entry.key } }, entry.file))}
          ondelete={() => act(entry, () => document.changeBibEntries({ type: "Remove", value: { key: entry.key } }, entry.file))}
          ongo={go}
          onupdate={() => void update(entry)}
          onsend={() => void send([entry.key])}
          onkeyword={(word) => (picked = toggled(picked, word))}
        />
      {:else}
        <p class="empty">{say(keys.length === 0 ? "bibliography.none" : "bibliography.noMatch")}</p>
      {/each}
      {#if shown.length > limit}
        <button type="button" onclick={() => (limit += 200)}>{say("library.showMore", { count: shown.length - limit })}</button>
      {/if}
    {/if}
  {:else if source === "library"}
    <p class="note">{say("library.outside")}</p>
    <KeywordsView rows={library?.keywords ?? []} similar={library?.similar ?? []} onrename={(from, to) => void renameKeyword(from, to)} ondelete={(word) => void deleteKeyword(word)} onshow={showKeyword} />
  {:else}
    <KeywordsView rows={entries?.keywords ?? []} similar={entries?.similar ?? []} onrename={(from, to) => void renameKeyword(from, to)} ondelete={(word) => void deleteKeyword(word)} onshow={showKeyword} />
  {/if}
  {/snippet}
</ManagerFrame>

<style>
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .tools input[type="search"] {
    flex: 1;
    min-width: 0;
  }
  .said {
    font-size: var(--text-small);
    color: var(--ink-soft);
  }
  .said.failed {
    color: var(--error);
  }
  .empty,
  .note {
    color: var(--ink-soft);
  }
  .note {
    font-size: var(--text-small);
  }
  .gap {
    flex: 1;
  }
  .sure {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 8px 10px;
    border-radius: var(--radius);
    background: var(--warning-soft);
  }
  .sure p {
    flex-basis: 100%;
  }
</style>
