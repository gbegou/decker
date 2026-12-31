<!--
  The notation manager: the notations and acronyms of a document's or a presentation's
  `notations.toml`, as a list beside the pages, with a form to add and edit them and a review to import the macros
  of a LaTeX preamble.

  The list is asked again from the session whenever the document changes (its `revision`
  grows). Every change goes through `document.changeNotations`: the session writes the file
  without touching what it did not change, a new name changes the formulas and the text
  that use the old one, and each change is one step of undo. "Insert" puts the entry at the
  caret.

  The panel is drawn by `ManagerFrame.svelte`, in a window of its own or beside the pages: the
  same component either way (see `panels/panels.ts`). "Cite" and "Insert" go through the
  session, so they work from another window; `onwent` then asks the pages' window to show the
  place and take the keyboard.

  The panel has two sources, this document's entries and the person's notation library
  (`NotationLibraryList.svelte`). Entries the document has that differ from their twin in
  the library file are marked, and can be updated from it or sent to it. The languages of the
  file are edited here too (`LanguagesEditor.svelte`). The named values of a document are under its notations
  (`Values.svelte`).

  decker Library shows a notation file by itself with this same component: `document` is then an
  `OpenLibrary`, there is nothing to compare or count uses in, and "Insert" goes to a document
  that is open elsewhere (`onuse`).
-->
<script lang="ts">
  import { DocumentCalls } from "../../document/calls";
  import { SharedFile } from "../../session/shared.svelte";
  import type { OpenLibrary } from "../../library/open.svelte";
  import type { EntryEdit } from "../../wire/EntryEdit";
  import type { ImportItem } from "../../wire/ImportItem";
  import type { NotationRow } from "../../wire/NotationRow";
  import type { NotationLibraryView } from "../../wire/NotationLibraryView";
  import type { NotationUse } from "../../wire/NotationUse";
  import type { Notations } from "../../wire/Notations";
  import type { Words } from "../../wire/Words";
  import { say, told } from "../../words/words";
  import ManagedList from "../library/ManagedList.svelte";
  import ManagerFrame from "../library/ManagerFrame.svelte";
  import SearchFilter from "../library/SearchFilter.svelte";
  import UnsavedForm from "../library/UnsavedForm.svelte";
  import SourceTabs from "../library/SourceTabs.svelte";
  import EntryForm from "./EntryForm.svelte";
  import ImportPreamble from "./ImportPreamble.svelte";
  import LanguagesEditor from "./LanguagesEditor.svelte";
  import NotationItem from "./NotationItem.svelte";
  import NotationLibraryList from "./NotationLibraryList.svelte";
  import PerLanguage from "./PerLanguage.svelte";
  import Values from "./Values.svelte";
  import { allKeywords, emptyEntry, filterLibrary, filterRows, insertionOf, keywordCounts, moveTarget, namesOf, nameProblem, sectionsOf, withKeywords } from "./notations";

  interface Props {
    document: SharedFile | OpenLibrary;
    /** Grows when the person asks for a new notation (a command): the form opens. */
    newRequest?: number;
    /** Called after a click that goes to the pages, so that the app gives them the keyboard. */
    onwent?: () => void;
    /** Whether the manager is in a window of its own: the search box has the keyboard from the start. */
    windowed?: boolean;
    /** Moves the manager between the side of the pages and a window of its own. */
    onplace?: () => void;
    /** Puts entries in a document that is open elsewhere, at its caret with `insert`. */
    onuse?: (names: string[], insert: boolean) => void;
    /** Whether such a document is open. */
    mayUse?: boolean;
    /** The document open elsewhere, and the entries it uses. */
    used?: { name: string; names: string[] } | null;
    /** Exports entries: those listed, all of them, and those of each group. */
    onexport?: (shown: string[], all: string[], groups: [string, string[]][]) => void;
  }
  let { document, newRequest = 0, onwent, windowed = false, onplace, onuse, mayUse = false, used = null, onexport }: Props = $props();

  /** The document or presentation whose notations these are; `null` for a library by itself. */
  const inDocument = $derived(document instanceof SharedFile ? document : null);

  let found = $state<Notations | null>(null);
  let query = $state("");
  /** The keywords the list is reduced to. */
  let wanted: string[] = $state([]);
  /** The entry in the form, and the name it has in the file (`null` for a new one). */
  let editing: { entry: EntryEdit; old: string | null } | null = $state(null);
  /** The form, asked whether it holds something not saved before it goes away. */
  let form: EntryForm | undefined = $state();
  /** What to do once the person agreed to drop what the form holds; `null`: nothing waits. */
  let leaving: (() => void) | null = $state.raw(null);
  let importing = $state(false);
  /** The entry being renamed, and the name being typed. */
  let renaming: { old: string; name: string } | null = $state(null);
  let grouping: { key: string; title: Words[] } | null = $state(null);
  /** Whose entries are listed: this document's or the library file's. */
  let source = $state<"document" | "library">("document");
  /** Whether the notations shown are those of the library, in the manager of a document. */
  const ofLibrary = $derived(source === "library" && Boolean(inDocument));
  let library = $state<NotationLibraryView | null>(null);
  let showLanguages = $state(false);
  /** Whether "Remove unused notations" waits for a yes. */
  let sure = $state(false);
  /** What the last change said, or why it failed. */
  let said = $state("");
  let failed = $state(false);
  /** The list, whose search has the keyboard when the manager opens in a window. */
  let entryList: { find: () => void } | undefined = $state();

  $effect(() => {
    if (windowed) entryList?.find();
  });

  $effect(() => {
    void document.revision;
    void document.notations().then((now) => (found = now));
  });

  /** Asks the library and the notations again (`reload` reads the library's file again). It is not watched. */
  async function refresh(reload = false): Promise<void> {
    if (inDocument) library = await inDocument.notationLibrary(reload);
    found = await document.notations();
  }
  // The library is read when the panel opens, and again when the document changes its language.
  $effect(() => {
    void language;
    void refresh(false);
  });

  // Its file was changed elsewhere: in decker Library, by another program.
  $effect(() => {
    if (inDocument && inDocument.libraryRevision > 0) void refresh(true);
  });

  // A request for a new notation (the command) opens the form.
  let seen = 0;
  $effect(() => {
    if (newRequest !== seen) {
      seen = newRequest;
      newEntry();
    }
  });

  const rows = $derived(found?.rows ?? []);
  /** The language the document prints, whose forms are shown. */
  const language = $derived(found?.language ?? "");
  const names = $derived(namesOf(rows));
  /** The entries of the document the library lacks: they can go there at once. */
  const unsent = $derived(library?.path ? rows.filter((row) => row.in_library === false).map((row) => row.entry.name) : []);
  const known = $derived(keywordCounts(rows));
  /** The keywords chosen that some entry still has: one that went must not hide them all. */
  const kept = $derived(wanted.filter((word) => known.some((one) => one.keyword === word)));
  const listed = $derived(filterRows(withKeywords(rows, kept), query));
  const sections = $derived(sectionsOf(listed, found?.groups ?? [], language).map((section) => ({ ...section, title: section.key === "" ? say("notations.ungrouped") : section.title })));
  const shownLibrary = $derived(filterLibrary(library?.entries ?? [], query));
  const languages = $derived(found?.languages?.length ? found.languages : ["en"]);
  const keywordChoices = $derived(allKeywords(found));
  const renameProblem = $derived.by(() => {
    const now = renaming;
    return now === null ? null : nameProblem(now.name, names.filter((one) => one !== now.old));
  });

  /** Does `next`, which takes the place of the form: asks first when the form holds something typed. */
  function leaveForm(next: () => void): void {
    if (editing !== null && form?.changed()) leaving = next;
    else next();
  }

  /** Opens the form on an entry, or on an empty one (`old` is `null`). */
  function openForm(entry: EntryEdit, old: string | null): void {
    leaveForm(() => {
      importing = false;
      renaming = null;
      editing = { entry, old };
    });
  }

  function newEntry(): void {
    openForm(emptyEntry("Notation", languages[0]), null);
  }

  /** Runs a change; says what it did (the sentence it gives back), or why it could not be done. */
  async function change(run: () => Promise<unknown>): Promise<boolean> {
    try {
      const result = await run();
      said = typeof result === "string" ? result : "";
      failed = false;
      return true;
    } catch (error) {
      said = String(error instanceof Error ? error.message : error);
      failed = true;
      return false;
    }
  }

  async function save(entry: EntryEdit): Promise<void> {
    const old = editing?.old ?? null;
    // What someone else changed in the file while the form was open is kept.
    const was = old === null ? null : (editing?.entry ?? null);
    if (await change(() => document.changeNotations({ type: "Put", value: { old, entry, was } }))) {
      leaving = null;
      editing = null;
    }
  }

  async function rename(): Promise<void> {
    if (!renaming || renameProblem !== null) return;
    const row = rows.find((one) => one.entry.name === renaming?.old);
    if (!row) return;
    const entry = { ...row.entry, name: renaming.name.trim() };
    if (await change(() => document.changeNotations({ type: "Put", value: { old: row.entry.name, entry, was: row.entry } }))) renaming = null;
  }

  async function saveGroup(): Promise<void> {
    if (!grouping) return;
    const { key, title } = grouping;
    if (await change(() => document.changeNotations({ type: "PutGroup", value: { old: null, key: key.trim(), title } }))) grouping = null;
  }

  /** Sets the languages of the file, the default first; says whether it was done. */
  async function setLanguages(next: string[]): Promise<boolean> {
    return change(() => document.changeNotations({ type: "SetLanguages", value: { languages: next } }));
  }

  /** Copies from the library file the entries the text uses and the file lacks. */
  async function addMissing(): Promise<void> {
    await change(async () => {
      const done = await document.changeNotations({ type: "AddMissing" });
      await refresh(false);
      return done.copied.length > 0 ? say("notations.added", { names: done.copied.join(", ") }) : say("library.nothingToAdd");
    });
  }

  /** Removes what the document never uses and nothing used needs: one step of undo. */
  async function keepUsed(): Promise<void> {
    sure = false;
    await change(async () => {
      const done = await document.changeNotations({ type: "KeepUsed" });
      return say("notations.removed", { count: done.count });
    });
  }

  /** Takes the library file's version of an entry. */
  async function update(row: NotationRow): Promise<void> {
    await change(async () => {
      const done = await document.changeNotations({ type: "UpdateFromLibrary", value: { names: [row.entry.name] } });
      await refresh(false);
      return say("notations.updated", { names: done.copied.join(", ") });
    });
  }

  /** Writes entries into the library file, with what they need there. */
  async function send(sent: string[]): Promise<void> {
    await change(async () => {
      const done = await inDocument?.changeNotationLibrary({ type: "Send", value: { names: sent } });
      await refresh(false);
      return say("library.sent", { count: done?.count ?? 0 });
    });
  }

  /** Puts a use of an entry the document has at the caret (the person kept the document's on a clash). */
  function insertNamed(name: string): void {
    const row = rows.find((one) => one.entry.name === name);
    if (row) insert(row);
  }

  async function accept(items: ImportItem[]): Promise<void> {
    if (await change(() => document.changeNotations({ type: "Import", value: { items } }))) importing = false;
  }

  function move(row: NotationRow, direction: "up" | "down"): void {
    const target = moveTarget(rows, row.entry.name, direction);
    if (target) void change(() => document.changeNotations({ type: "Move", value: { name: row.entry.name, before: target.before } }));
  }

  function insert(row: NotationRow): void {
    if (!inDocument) return onuse?.([row.entry.name], true);
    inDocument.putInline([insertionOf(row.entry)]);
    onwent?.();
  }

  function exportRows(): void {
    const groups = sectionsOf(rows, found?.groups ?? [], language).filter((section) => section.key !== "");
    onexport?.(
      listed.map((row) => row.entry.name),
      names,
      groups.map((section): [string, string[]] => [section.title, section.rows.map((row) => row.entry.name)]),
    );
  }

  function go(use: NotationUse): void {
    inDocument?.goToUse(use.at);
    onwent?.();
  }
</script>

<ManagerFrame
  title={say("notations.title")}
  count={ofLibrary ? "" : say("notations.count", { count: rows.length })}
  hint={say("notations.hint")}
  {windowed}
  {onplace}
  busy={showLanguages || importing || grouping !== null || renaming !== null || editing !== null}
>
  {#snippet head()}
  {#if inDocument}
    <div class="tools tabs">
      <SourceTabs {source} onselect={(next) => ((source = next), next === "library" && void refresh(false))} />
    </div>
  {/if}
  {/snippet}
  {#snippet detail()}
  {#if showLanguages}
    <LanguagesEditor {languages} onchange={setLanguages} />
  {/if}
  {#if importing}
    <ImportPreamble
      onread={(text) => document.readPreamble(text)}
      onaccept={(items) => void accept(items)}
      oncancel={() => (importing = false)}
    />
  {/if}
  {#if grouping}
    <form class="inline" aria-label={say("notations.newGroup")} onsubmit={(event) => (event.preventDefault(), void saveGroup())}>
      <input bind:value={grouping.key} aria-label={say("notations.groupKey")} placeholder={say("notations.groupKey")} spellcheck="false" />
      <PerLanguage label={say("notations.groupTitle")} words={grouping.title} {languages} onchange={(words) => grouping && (grouping.title = words)} />
      <button type="submit" class="main" disabled={grouping.key.trim() === ""}>{say("notations.save")}</button>
      <button type="button" onclick={() => (grouping = null)}>{say("notations.cancel")}</button>
    </form>
  {/if}
  {#if renaming}
    <form class="inline" aria-label={say("notations.rename")} onsubmit={(event) => (event.preventDefault(), void rename())}>
      <input bind:value={renaming.name} aria-label={say("notations.newName")} spellcheck="false" aria-invalid={renameProblem !== null} />
      <button type="submit" class="main" disabled={renameProblem !== null}>{say("notations.rename")}</button>
      <button type="button" onclick={() => (renaming = null)}>{say("notations.cancel")}</button>
    </form>
    <p class="said">{say("notations.renameNote")}</p>
  {/if}
  {#if editing}
    {#if leaving}
      <UnsavedForm name={editing.old ?? ""} onstay={() => (leaving = null)} ondrop={() => {
        const next = leaving;
        leaving = null;
        next?.();
      }} />
    {/if}
    <!-- A form is made for one entry: another entry is another form, never the same one refilled. -->
    {#key editing}
    <EntryForm
      bind:this={form}
      entry={editing.entry}
      old={editing.old}
      draw={(symbols) => document.drawSymbols(symbols)}
      taken={names.filter((one) => one !== editing?.old)}
      groups={found?.groups ?? []}
      libraryGroups={found?.library_groups ?? []}
      {keywordChoices}
      {languages}
      {language}
      styles={found?.styles ?? []}
      onsave={(entry) => void save(entry)}
      oncancel={() => ((leaving = null), (editing = null))}
    />
    {/key}
  {/if}
  {/snippet}
  {#snippet list()}
  <!-- These change the notations of the document: not beside those of the library. -->
  {#if !ofLibrary}
    <div class="tools">
      <button type="button" class="main" onclick={newEntry}>{say("notations.new")}</button>
      <button type="button" onclick={() => leaveForm(() => ((importing = !importing), (editing = null)))}>{say("notations.import")}</button>
      <button type="button" onclick={() => (grouping = { key: "", title: [] })}>{say("notations.newGroup")}</button>
      <button type="button" aria-expanded={showLanguages} onclick={() => (showLanguages = !showLanguages)}>{say("notations.languages")}</button>
      {#if onexport}
        <button type="button" disabled={rows.length === 0} onclick={exportRows}>{say("manager.export")}</button>
      {/if}
    </div>
  {/if}
  {#if source === "document" && inDocument}
    <div class="tools">
      {#if found && found.missing.length > 0}
        <button type="button" onclick={() => void addMissing()}>{say("notations.addMissing", { count: found.missing.length })}</button>
      {/if}
      {#if unsent.length > 0}
        <button type="button" onclick={() => void send(unsent)}>{say("library.sendMissing", { count: unsent.length })}</button>
      {/if}
      {#if found && found.unused.length > 0 && !sure}
        <button type="button" onclick={() => (sure = true)}>{say("notations.keepUsed", { count: found.unused.length })}</button>
      {/if}
    </div>
    {#if sure && found}
      <div class="sure" role="alert">
        <p>{say("notations.keepUsedSure", { count: found.unused.length })}</p>
        <button type="button" onclick={() => void keepUsed()}>{say("notations.keepUsedYes")}</button>
        <button type="button" onclick={() => (sure = false)}>{say("notations.cancel")}</button>
      </div>
    {/if}
  {/if}
  {#if said}<p class="said" class:failed role={failed ? "alert" : "status"}>{told(said)}</p>{/if}
  {#if found && found.undefined.length > 0}
    <p class="said failed">{say("notations.undefined", { names: found.undefined.join(", ") })}</p>
  {/if}
  {#each found?.conflicts ?? [] as group (group.join())}
    <p class="said conflict">{say("manager.conflict", { names: group.join(", ") })}</p>
  {/each}
  {#if source === "library" && inDocument}
    {#if library?.path}<SearchFilter bind:query label={say("notations.search")} />{/if}
    <NotationLibraryList document={inDocument} {library} shown={shownLibrary} {language} run={change} {refresh} {onwent} oninsertexisting={insertNamed} />
  {:else}
    <ManagedList
      bind:this={entryList}
      {sections}
      shape={{ type: "sections" }}
      keyOf={(row) => row.entry.name}
      label={say("notations.title")}
      empty={say(rows.length === 0 && !found?.readable && found ? "notations.noFile" : rows.length === 0 ? "notations.none" : "notations.noMatch")}
      bind:query
      searchLabel={say("notations.search")}
      keywords={known}
      bind:wanted
    >
      {#snippet row(row)}
      <NotationItem
        {row}
        {language}
        draw={(symbols) => document.drawSymbols(symbols)}
        oninsert={inDocument || mayUse ? () => insert(row) : undefined}
        alone={!inDocument}
        usedIn={used?.names.includes(row.entry.name) ? used.name : null}
        onedit={() => openForm(row.entry, row.entry.name)}
        onrename={() => leaveForm(() => ((editing = null), (renaming = { old: row.entry.name, name: row.entry.name })))}
        onduplicate={() => void change(() => document.changeNotations({ type: "Duplicate", value: { name: row.entry.name } }))}
        ondelete={() => void change(() => document.changeNotations({ type: "Remove", value: { name: row.entry.name } }))}
        onmove={(direction) => move(row, direction)}
        ongo={go}
        onupdate={() => void update(row)}
        onsend={library?.path && (row.differs || row.in_library === false) ? () => void send([row.entry.name]) : undefined}
      />
      {/snippet}
    </ManagedList>
    {#if document instanceof DocumentCalls}<Values {document} {onwent} />{/if}
  {/if}
  {/snippet}
</ManagerFrame>

<style>
  .tools,
  .inline {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .said {
    font-size: var(--text-small);
    color: var(--ink-soft);
  }
  .said.failed {
    color: var(--error);
  }
  .conflict {
    padding: 4px 8px;
    border-radius: var(--radius);
    background: var(--warning-soft);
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
