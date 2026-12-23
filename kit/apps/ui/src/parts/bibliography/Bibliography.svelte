<!--
  The bibliography manager: the works of the document's `.bib` files, as a list beside the
  pages, with a form to add and edit them.

  The list is asked again from the session whenever the document changes (its `revision`
  grows). Every change of a work goes through `document.changeWorks`: the session writes
  the `.bib` file without touching what it did not change, and the change is one step of
  undo. "Cite" puts a citation of the work at the caret.

  The panel is drawn by `ManagerFrame.svelte`, in a window of its own or beside the pages: the
  same component either way (see `panels/panels.ts`). "Cite" and "Insert" go through the
  session, so they work from another window; `onwent` then asks the pages' window to show the
  place and take the keyboard.

  The panel has two sources, this document's works and the person's master library
  (`LibraryList.svelte`), and two views of each: the works, and their keywords
  (`KeywordsView.svelte`). A keyword chosen in either filters the list; the search box
  matches keywords too.
-->
<script lang="ts">
  import type { OpenDocument } from "../../document/open.svelte";
  import type { CitationUse } from "../../wire/CitationUse";
  import type { ImportReport } from "../../wire/ImportReport";
  import type { LibraryView } from "../../wire/LibraryView";
  import type { Work } from "../../wire/Work";
  import type { WorkEdit } from "../../wire/WorkEdit";
  import type { Works } from "../../wire/Works";
  import { say } from "../../words/words";
  import ManagerFrame from "../library/ManagerFrame.svelte";
  import UnsavedForm from "../library/UnsavedForm.svelte";
  import SourceTabs from "../library/SourceTabs.svelte";
  import KeywordsView from "./KeywordsView.svelte";
  import LibraryList from "./LibraryList.svelte";
  import PasteImport from "./PasteImport.svelte";
  import WorkForm from "./WorkForm.svelte";
  import WorkRow from "./WorkRow.svelte";
  import { byKeywords, mergeKnown, toggled } from "./keywords";
  import { citationOf, editOf, emptyWork, filterWorks, sortWorks, type SortBy } from "./works";
  import Icon from "../../icons/Icon.svelte";

  interface Props {
    document: OpenDocument;
    /** Grows when the person asks for a new work (a command): the form opens. */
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

  let works = $state<Works | null>(null);
  let query = $state("");
  let sort: SortBy = $state("author");
  /** The work in the form, and the key it has in the file (`null` for a new one). */
  let editing: { work: WorkEdit; old: string | null; keywords: string[] } | null = $state(null);
  /** The form, asked whether it holds something not saved before it goes away. */
  let form: WorkForm | undefined = $state();
  /** What to do once the person agreed to drop what the form holds; `null`: nothing waits. */
  let leaving: (() => void) | null = $state.raw(null);
  /** Whose works are listed: this document's or the master library's. */
  let source: "document" | "library" = $state("document");
  /** Whether the list shows the works or their keywords. */
  let mode: "works" | "keywords" = $state("works");
  let library = $state<LibraryView | null>(null);
  /** The keywords the list is filtered by. */
  let picked = $state<string[]>([]);
  /** How many rows of the document's works are drawn (a long list is drawn in pages). */
  let limit = $state(100);
  /** Whether "Keep only cited works" waits for a yes. */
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
    void document.works().then((found) => (works = found));
  });

  /** Asks for the library again (`reload` reads its file again). It is not watched. */
  async function refresh(reload = false): Promise<void> {
    library = await document.library(reload);
    works = await document.works();
  }
  // The library is read when the panel opens.
  $effect(() => {
    void refresh(false);
  });

  // Its file was changed elsewhere: in decker Library, by another program.
  $effect(() => {
    if (document.libraryRevision > 0) void refresh(true);
  });

  // A request for a new work (the command) opens the form.
  let seen = 0;
  $effect(() => {
    if (newRequest !== seen) {
      seen = newRequest;
      newWork();
    }
  });

  const shown = $derived(sortWorks(byKeywords(filterWorks(works?.works ?? [], query), picked), sort));
  const shownLibrary = $derived(sortWorks(byKeywords(filterWorks(library?.works ?? [], query), picked), sort));
  const known = $derived(mergeKnown(works?.keywords ?? [], library?.keywords ?? []));
  const inLibrary = $derived(new Set((library?.works ?? []).map((work) => work.key)));
  /** The cited works the document lacks and the library has. */
  const missing = $derived((works?.unknown ?? []).filter((key) => inLibrary.has(key)));
  /** The works of the first file that are never cited: what "Keep only cited works" removes. */
  const uncited = $derived(
    (works?.works ?? []).filter((work) => work.file === works?.files[0] && works.uncited.includes(work.key)),
  );
  const keys = $derived((works?.works ?? []).map((work) => work.key));

  /** Does `next`, which takes the place of the form: asks first when the form holds something typed. */
  function leaveForm(next: () => void): void {
    if (editing !== null && form?.changed()) leaving = next;
    else next();
  }

  /** Opens the form on a work, or on an empty one (`old` is `null`). */
  function openForm(work: WorkEdit, old: string | null, keywords: string[]): void {
    leaveForm(() => {
      pasting = false;
      editing = { work, old, keywords };
    });
  }

  function newWork(): void {
    source = "document";
    openForm(emptyWork(), null, []);
  }

  /** Runs a change of the works; says what it did, or why it could not. */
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
    const sentence = say("bibliography.report", {
      added: report.added.length,
      skipped: report.duplicates.length,
      renamed: report.renamed.length,
    });
    const why = report.duplicates.map((one) =>
      say("bibliography.reportSame", { key: one.key, of: one.of, why: say(`bibliography.why.${one.reason}`) }),
    );
    return [sentence, ...why].join(" ");
  }

  async function save(work: WorkEdit): Promise<void> {
    const old = editing?.old ?? null;
    const file = old === null ? null : (works?.works.find((one: Work) => one.key === old)?.file ?? null);
    const done = await change(async () => {
      await document.changeWorks({ type: "Put", value: { old, work } }, file);
      return null;
    });
    if (done) {
      leaving = null;
      editing = null;
    }
  }

  async function importText(text: string): Promise<void> {
    const done = await change(async () => {
      const report = (await document.changeWorks({ type: "Import", value: { text } })).import;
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

  function edit(work: Work): void {
    openForm(editOf(work), work.key, work.keywords);
  }

  function act(work: Work, job: () => Promise<unknown>): void {
    void change(async () => {
      await job();
      return null;
    });
  }

  function cite(work: Work): void {
    document.input({ type: "Put", value: [citationOf(work.key)] });
    onwent?.();
  }

  /** Renames a keyword in the works of the source shown (a merge is a rename to another keyword). */
  async function renameKeyword(from: string, to: string): Promise<void> {
    await change(async () => {
      if (source === "library") {
        const done = await document.changeLibrary({ type: "RenameKeyword", value: { from, to } });
        await refresh(false);
        return say("keywords.changed", { count: done.count });
      }
      return forEachFile((file) => document.changeWorks({ type: "RenameKeyword", value: { from, to } }, file));
    });
  }

  /** Takes a keyword out of every work of the source shown. */
  async function deleteKeyword(keyword: string): Promise<void> {
    await change(async () => {
      if (source === "library") {
        const done = await document.changeLibrary({ type: "DeleteKeyword", value: { keyword } });
        await refresh(false);
        return say("keywords.changed", { count: done.count });
      }
      return forEachFile((file) => document.changeWorks({ type: "DeleteKeyword", value: { keyword } }, file));
    });
  }

  /** Makes a change in each bibliography file of the document, and says how many works changed. */
  async function forEachFile(job: (file: string) => Promise<{ count: number }>): Promise<string> {
    let count = 0;
    for (const file of works?.files ?? []) count += (await job(file)).count;
    return say("keywords.changed", { count });
  }

  /** The Keywords view's "Show the works": filters by the keyword and goes to the list. */
  function showKeyword(keyword: string): void {
    picked = [keyword];
    mode = "works";
  }

  /** Removes the works that are never cited from the first file: one step of undo. */
  async function keepCited(): Promise<void> {
    sure = false;
    const file = works?.files[0] ?? null;
    await change(async () => {
      const done = await document.changeWorks({ type: "RemoveUncited" }, file);
      return say("library.removed", { count: done.count });
    });
  }

  /** Copies into the document the cited works it lacks and the library has. */
  async function addMissing(): Promise<void> {
    await change(async () => {
      const done = await document.changeWorks({ type: "FromLibrary", value: { keys: missing, replace: false, cite: false } });
      await refresh(false);
      return say("library.added", { keys: done.copied.join(", ") });
    });
  }

  /** Writes a work of the document into the library file. */
  async function send(key: string): Promise<void> {
    await change(async () => {
      const done = await document.changeLibrary({ type: "Send", value: { keys: [key] } });
      await refresh(false);
      return say("library.sent", { count: done.count });
    });
  }

  /** Takes the library's version of a work of the document. */
  async function update(work: Work): Promise<void> {
    await change(async () => {
      await document.changeWorks({ type: "FromLibrary", value: { keys: [work.key], replace: true, cite: false } }, work.file);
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
  count={say("bibliography.count", { count: keys.length })}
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
      <button type="button" aria-pressed={mode === "works"} onclick={() => (mode = "works")}>{say("bibliography.mode.works")}</button>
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
      <!-- A form is made for one work: another work is another form, never the same one refilled. -->
      {#key editing}
      <WorkForm bind:this={form} work={editing.work} old={editing.old} keywords={editing.keywords} {known} separator={works?.separator} taken={keys.filter((key) => key !== editing?.old)} onsave={(work) => void save(work)} oncancel={() => ((leaving = null), (editing = null))} />
      {/key}
    {/if}
  {/snippet}
  {#snippet list()}
  {#if source === "document"}
    <div class="tools">
      <button type="button" class="main" onclick={newWork}>{say("bibliography.new")}</button>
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
    </div>
    {#if sure}
      <div class="sure" role="alert">
        <p>{say("library.keepCitedSure", { count: uncited.length, file: works?.files[0] ?? "" })}</p>
        <button type="button" onclick={() => void keepCited()}>{say("library.keepCitedYes")}</button>
        <button type="button" onclick={() => (sure = false)}>{say("bibliography.cancel")}</button>
      </div>
    {/if}
  {/if}
  {#if said}
    <p class="said" class:failed role={failed ? "alert" : "status"}>{said}</p>
  {/if}
  {#if source === "document" && works && works.unknown.length > 0}
    <p class="said failed">{say("bibliography.unknown", { keys: works.unknown.join(", ") })}</p>
  {/if}
  {#if mode === "works"}
    <div class="tools">
      <input type="search" bind:this={searchBox} bind:value={query} aria-label={say("bibliography.search")} placeholder={say("bibliography.search")} />
      <select bind:value={sort} aria-label={say("bibliography.sort")}>
        {#each SORTS as by (by)}
          <option value={by}>{say(`bibliography.sort.${by}`)}</option>
        {/each}
      </select>
    </div>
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
      {#each shown.slice(0, limit) as work (work.file + work.key)}
        <WorkRow
          {work}
          oncite={() => cite(work)}
          onedit={() => edit(work)}
          onduplicate={() => act(work, () => document.changeWorks({ type: "Duplicate", value: { key: work.key } }, work.file))}
          ondelete={() => act(work, () => document.changeWorks({ type: "Remove", value: { key: work.key } }, work.file))}
          ongo={go}
          onupdate={() => void update(work)}
          onsend={() => void send(work.key)}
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
    <KeywordsView rows={works?.keywords ?? []} similar={works?.similar ?? []} onrename={(from, to) => void renameKeyword(from, to)} ondelete={(word) => void deleteKeyword(word)} onshow={showKeyword} />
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
