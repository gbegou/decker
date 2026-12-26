<!--
  The bibliography of a person: filters at the left, the entries in the middle, one of them at
  the right, to read, to edit, or beside what is proposed for it.

  Everything is a call to the library (`library/open.svelte.ts`), which saves the file at each
  change and makes it a step of undo. What this window keeps is only what is looked at.
-->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { FOCUSABLE, nobodyHasKeyboard } from "$ui/commands/panes";
  import { onMac, shownShortcut } from "$ui/commands/shortcut";
  import { identifierIn, isSame, NOTHING, only, reduced, type Chosen, type Comparison, type Filter } from "$ui/library/browse";
  import type { OpenLibrary } from "$ui/library/open.svelte";
  import KeywordsView from "$ui/parts/bibliography/KeywordsView.svelte";
  import PasteImport from "$ui/parts/bibliography/PasteImport.svelte";
  import BibEntryForm from "$ui/parts/bibliography/BibEntryForm.svelte";
  import { editOf, emptyBibEntry, filterBibEntries, importLine, sortBibEntries, type SortBy } from "$ui/parts/bibliography/bibEntries";
  import FieldReview from "$ui/parts/library/FieldReview.svelte";
  import UnsavedForm from "$ui/parts/library/UnsavedForm.svelte";
  import type { LibraryProposal } from "$ui/wire/LibraryProposal";
  import type { BibEntryRow } from "$ui/wire/BibEntryRow";
  import type { BibEntryEdit } from "$ui/wire/BibEntryEdit";
  import type { BibEntries } from "$ui/wire/BibEntries";
  import { say } from "$ui/words/words";
  import type { Dropped, LibraryBackend } from "./backend";
  import EntryDetail from "./EntryDetail.svelte";
  import EntryList from "./EntryList.svelte";
  import ExportBox from "./ExportBox.svelte";
  import Filters from "./Filters.svelte";
  import KeysBox from "./KeysBox.svelte";
  import LookUp from "./LookUp.svelte";
  import { NewKeys } from "./newKeys.svelte";
  import SeveralEntries from "./SeveralEntries.svelte";
  import ToldApart from "./ToldApart.svelte";
  import { mergeOffer, proposalOffer, recordOffer, type Offer } from "./offers";
  import type { Tools } from "./tools";

  interface Props {
    backend: LibraryBackend;
    library: OpenLibrary;
    tools: Tools;
  }
  let { backend, library, tools }: Props = $props();

  const SORTS: SortBy[] = ["author", "year", "title", "key"];
  /** The fields the form leaves to other places of the window. */
  const ELSEWHERE = ["comment", "annotation", "annote", "review", "file"];

  /** What the right side shows in place of the entry chosen. */
  type Side =
    | { type: "entry" }
    | { type: "summary" }
    | { type: "form"; entry: BibEntryEdit; old: string | null; keywords: string[] }
    | { type: "paste" | "keywords" }
    | { type: "lookUp"; text: string; for: string | null }
    | { type: "offer"; offer: Offer };

  let entries = $state.raw<BibEntries | null>(null);
  let query = $state("");
  let sort: SortBy = $state("author");
  let filter: Filter = $state.raw({ type: "all" });
  let chosen: Chosen = $state.raw(NOTHING);
  let side: Side = $state.raw({ type: "entry" });
  /** What to do once the person agreed to drop what the form holds. */
  let leaving: (() => void) | null = $state.raw(null);
  let exporting = $state(false);
  /** The changes of keys. */
  // svelte-ignore state_referenced_locally
  const newKeys = new NewKeys({
    library,
    tools,
    read: async () => (entries = await library.entries())?.entries ?? [],
    onrenamed: (renamed) => {
      const now = (key: string | null): string | null => renamed.find(([from]) => from === key)?.[1] ?? key;
      chosen = { keys: chosen.keys.map((key) => now(key) ?? key), at: now(chosen.at), from: now(chosen.from) };
    },
  });
  /** Whether files are held over the window. */
  let held = $state(false);
  /** What the right side holds that something can be typed in: each says whether something was. */
  let form: BibEntryForm | undefined = $state();
  let paste: PasteImport | undefined = $state();
  let detail: EntryDetail | undefined = $state();
  let list: EntryList | undefined = $state();
  let search: HTMLInputElement | undefined = $state();

  $effect(() => {
    void library.revision;
    void library.entries().then((found) => (entries = found));
  });

  const all = $derived(entries?.entries ?? []);
  const listed = $derived.by(() => {
    if (!entries) return [];
    const found = filterBibEntries(reduced(entries, filter), query);
    // Copies of one entry stay side by side: that is what the filter is for.
    return filter.type === "duplicates" ? found : sortBibEntries(found, sort);
  });
  const picked = $derived(all.filter((entry) => chosen.keys.includes(entry.key)));
  const one = $derived(picked.length === 1 ? (picked[0] ?? null) : null);
  /** The entries proposed that the library does not have. */
  const proposedNew = $derived(library.proposals.filter((proposal) => proposal.what.type === "Entry" && proposal.what.value.key === null));

  /** Whether something was typed at the right that is not saved. */
  function typedIn(): boolean {
    if (side.type === "form") return form?.changed() ?? false;
    if (side.type === "paste") return paste?.changed() ?? false;
    return side.type === "summary" && (detail?.changed() ?? false);
  }

  /** What is typed at the right is about: the key of an entry; empty for something new. */
  const about = $derived.by(() => {
    if (side.type === "form") return side.old ?? "";
    return side.type === "summary" ? (one?.key ?? "") : "";
  });

  /** Does `next`, which takes the place of the right side: asks first when something was typed. */
  function leave(next: () => void): void {
    if (typedIn()) leaving = next;
    else next();
  }

  /** Shows what was chosen in the list, once what is being typed at the right may be left. */
  function choose(next: Chosen): void {
    leave(() => {
      chosen = next;
      side = { type: "entry" };
    });
  }

  /**
   * After something was written from the right side as it was (`from`): shows the entry, unless the
   * person has opened something else there meanwhile.
   */
  async function written(from: typeof side, key: string | null): Promise<void> {
    if (key) entries = await library.entries();
    if (side !== from) return;
    side = { type: "entry" };
    if (key) go(key);
  }

  /** Shows an entry that was just made or is cited: the list must hold it. */
  function go(key: string): void {
    leave(() => {
      if (!listed.some((entry) => entry.key === key)) {
        filter = { type: "all" };
        query = "";
      }
      chosen = only(key);
      side = { type: "entry" };
    });
  }

  /** Opens the form at the right: `old` is the key of the entry changed, `null` for a new one. */
  function openForm(entry: BibEntryEdit, old: string | null, keywords: string[]): void {
    leave(() => (side = { type: "form", entry, old, keywords }));
  }

  function edit(): void {
    if (one) openForm(editOf(one), one.key, one.keywords);
  }

  /** Writes what the form holds. */
  async function save(entry: BibEntryEdit, old: string | null): Promise<void> {
    const from = side;
    await tools.run(async () => {
      // A new entry without a key is given one by the pattern of the person's options.
      const done = await library.changeBibEntries({ type: "Put", value: { old, entry } });
      leaving = null;
      await written(from, done.key);
      await newKeys.told(done.told_apart);
    });
  }

  /** Adds what was pasted: BibTeX, RIS, CSL-JSON; an identifier alone is looked up. */
  async function importText(text: string): Promise<void> {
    const identifier = identifierIn(text);
    if (identifier) {
      side = { type: "lookUp", text: identifier, for: null };
      return;
    }
    const from = side;
    await tools.run(async () => {
      const { import: report, told_apart } = await library.changeBibEntries({ type: "Import", value: { text } });
      await written(from, null);
      await newKeys.told(told_apart);
      if (!report) return null;
      if (report.added.length > 0) chosen = { keys: report.added, at: report.added[0] ?? null, from: report.added[0] ?? null };
      return importLine(report);
    });
  }

  /** Takes files dropped or chosen: a PDF becomes an entry, the others are read. */
  async function takeFiles(files: Dropped[]): Promise<void> {
    for (const file of files) {
      const name = typeof file === "string" ? file : file.name;
      const ending = name.split(".").pop()?.toLowerCase() ?? "";
      if (ending === "pdf") {
        await tools.run(async () => {
          const taken = await library.takePaper(file);
          entries = await library.entries();
          go(taken.key);
          await newKeys.told(taken.taken ? [[taken.taken, taken.key]] : []);
          return say(taken.new ? "manager.paperNew" : "manager.paperJoined", { key: taken.key });
        });
      } else if (["bib", "ris", "json", "txt"].includes(ending)) {
        await importText(typeof file === "string" ? await library.readFile(file) : await file.text());
      } else {
        await tools.run(() => Promise.reject(new Error(say("manager.notTaken", { name }))));
      }
    }
  }

  async function attach(entry: BibEntryRow): Promise<void> {
    const path = await backend.choosePdf();
    if (path) await tools.run(() => library.attach(entry.key, path));
  }

  /** Deletes the entries chosen, in one step of undo. */
  function remove(): void {
    void tools.run(async () => {
      const keys = picked.map((entry) => entry.key);
      if (keys.length === 0) return;
      const done = await library.changeBibEntries({ type: "RemoveMany", value: { keys } });
      chosen = NOTHING;
      return say("manager.deleted", { count: done.count });
    });
  }

  /** Makes the keys of the entries chosen again, by the pattern. */
  function makeKeys(): void {
    newKeys.make(picked.map((entry) => entry.key), filter.type === "cited" ? filter.place : null);
  }

  function duplicate(entry: BibEntryRow): void {
    void tools.run(async () => {
      const key = (await library.changeBibEntries({ type: "Duplicate", value: { key: entry.key } })).key;
      entries = await library.entries();
      if (key) go(key);
    });
  }

  /** Shows a record found for an identifier beside the entry it is for, or as a new entry. */
  function offerRecord(record: BibEntryEdit, old: string | null): void {
    offer(recordOffer(library, all, record, old));
  }

  function review(proposal: LibraryProposal): void {
    offer(proposalOffer(library, all, proposal));
  }

  /** Offers to make one entry of several: the first one chosen stays. */
  function merge(): void {
    offer(mergeOffer(library, chosen.keys.flatMap((key) => all.find((entry) => entry.key === key) ?? [])));
  }

  /** Puts beside an entry what is proposed for it, field by field: a merge, a DOI's record, an assistant's words. */
  function offer(next: Offer | null): void {
    if (next) leave(() => (side = { type: "offer", offer: next }));
  }

  /** Writes the fields the person took from the offer. */
  async function takeOffer(rows: Comparison[], kind: string | null): Promise<void> {
    if (side.type !== "offer") return;
    const from = side;
    const { take } = side.offer;
    await tools.run(async () => {
      const { key, taken } = await take(rows, kind);
      await written(from, key);
      await newKeys.told(taken && key ? [[taken, key]] : []);
    });
  }

  /** Closes the offer; an assistant's proposal is then dismissed. */
  async function leaveOffer(): Promise<void> {
    if (side.type !== "offer") return;
    const { leave: refuse } = side.offer;
    side = { type: "entry" };
    if (refuse) await tools.run(refuse);
  }

  /** Shows only the entries that the document at `place` cites. */
  async function cited(place: string, name: string): Promise<void> {
    await tools.run(async () => {
      const keys = await library.usedIn(place);
      filter = { type: "cited", place, name, keys };
    });
  }

  /** The same, for a document chosen on the disk. */
  async function citedElsewhere(): Promise<void> {
    const path = await backend.chooseCiting();
    if (path) await cited(path, path.split(/[\\/]/).filter(Boolean).pop() ?? path);
  }

  function changeKeyword(change: { type: "RenameKeyword"; value: { from: string; to: string } } | { type: "DeleteKeyword"; value: { keyword: string } }): void {
    void tools.run(async () => say("keywords.changed", { count: (await library.changeBibEntries(change)).count }));
  }

  const mac = onMac();
  function keyDown(event: KeyboardEvent): void {
    if (tools.covered || exporting || newKeys.asked) return;
    const mod = mac ? event.metaKey : event.ctrlKey;
    const typing = event.target instanceof HTMLElement && event.target.closest("input, textarea, select") !== null;
    const key = event.key.toLowerCase();
    if (mod && key === "f") search?.select();
    else if (key === "/" && !typing && !mod) search?.select();
    else if (mod && key === "n") openForm(emptyBibEntry(), null, []);
    else if (mod && key === "enter") void tools.use(chosen.keys, true);
    else if (key === "escape" && side.type !== "entry") leave(() => ((side = { type: "entry" }), list?.focus()));
    else return;
    event.preventDefault();
  }

  /** From the search, the arrow down and Enter go to the entries found. */
  function searchKey(event: KeyboardEvent): void {
    if (event.key !== "ArrowDown" && event.key !== "Enter") return;
    event.preventDefault();
    event.stopPropagation();
    const first = listed[0];
    if (first && !listed.some((entry) => entry.key === chosen.at)) choose(only(first.key));
    list?.focus();
  }

  /** What is pasted outside a field is added. */
  function pasted(event: ClipboardEvent): void {
    const typing = event.target instanceof HTMLElement && event.target.closest("input, textarea") !== null;
    const text = event.clipboardData?.getData("text/plain") ?? "";
    if (typing || tools.covered || exporting || newKeys.asked || text.trim() === "") return;
    event.preventDefault();
    leave(() => void importText(text));
  }

  // The search has the keyboard from the start, as soon as there is something to search.
  let started = false;
  $effect(() => {
    if (search && !started) search.focus();
    started = started || search !== undefined;
  });

  /** The column at the right. */
  let sideBox: HTMLElement | undefined = $state();

  // What had the keyboard may have gone with what was just done: a form saved, an import, a merge,
  // a keyword changed. The list takes it, or the keywords while they are gone through one by one;
  // else the next key would do nothing.
  $effect(() => {
    void [side, entries, chosen, leaving, exporting, newKeys.asked, newKeys.apart];
    if (!started) return;
    void tick().then(() => {
      if (!nobodyHasKeyboard()) return;
      const next = side.type === "keywords" ? sideBox?.querySelector<HTMLElement>(FOCUSABLE) : null;
      if (next) next.focus();
      else list?.focus();
    });
  });

  onMount(() => {
    return backend.onDrop(
      (files) => leave(() => void takeFiles(files)),
      (over) => (held = over),
    );
  });
</script>

<svelte:window onkeydown={keyDown} onpaste={pasted} />

{#if entries}
  <div class="columns">
    <div class="filters">
      {#if proposedNew.length > 0}
        <div class="proposed">
          <h3>{say("manager.proposals")}</h3>
          {#each proposedNew as proposal (proposal.id)}
            <button type="button" class="row-button" onclick={() => review(proposal)}>{proposal.what.type === "Entry" ? (proposal.what.value.fields.find((field) => field.name === "title")?.value ?? proposal.by) : ""}</button>
          {/each}
        </div>
      {/if}
      <Filters
        {entries}
        {filter}
        places={tools.places}
        onfilter={(next) => (filter = isSame(filter, next) ? { type: "all" } : next)}
        oncited={(place, name) => void cited(place, name)}
        onother={() => void citedElsewhere()}
        onkeywords={() => leave(() => (side = { type: "keywords" }))}
      />
    </div>
    <div class="middle">
      <div class="bar">
        <button type="button" class="main" data-tip="{say('manager.new')} ({shownShortcut('Mod+N', mac)})" onclick={() => openForm(emptyBibEntry(), null, [])}>{say("manager.new")}</button>
        <button type="button" onclick={() => leave(() => (side = { type: "paste" }))}>{say("manager.import")}</button>
        <button type="button" onclick={() => leave(() => (side = { type: "lookUp", text: "", for: null }))}>{say("manager.lookUp")}</button>
        <button type="button" disabled={all.length === 0} onclick={() => (exporting = true)}>{say("manager.export")}</button>
      </div>
      <div class="bar">
        <input type="search" bind:this={search} bind:value={query} data-tip={say("manager.searchHelp")} aria-label={say("manager.search")} placeholder={say("manager.search")} onkeydown={searchKey} />
        <select bind:value={sort} aria-label={say("bibliography.sort")}>
          {#each SORTS as by (by)}<option value={by}>{say(`bibliography.sort.${by}`)}</option>{/each}
        </select>
      </div>
      <div class="list">
        <EntryList bind:this={list} entries={listed} {chosen} empty={say(all.length === 0 ? "manager.empty" : "manager.nothing")} onchoose={choose} onedit={edit} ondelete={remove} />
      </div>
      <p class="status hint">
        {say("manager.shown", { shown: listed.length, count: all.length })}{chosen.keys.length > 1 ? ` · ${say("manager.chosen", { count: chosen.keys.length })}` : ""}
        {#if entries.unread.length > 0}<br />{say("manager.unread", { count: entries.unread.length, names: entries.unread.join(", ") })}{/if}
      </p>
    </div>
    <div class="side" bind:this={sideBox}>
      {#if leaving}
        <UnsavedForm
          name={about}
          onstay={() => (leaving = null)}
          ondrop={() => {
            const next = leaving;
            leaving = null;
            next?.();
          }}
        />
      {/if}
      {#if newKeys.apart}
        <ToldApart apart={newKeys.apart} onrename={() => newKeys.renameBoth()} onclose={() => (newKeys.apart = null)} />
      {/if}
      {#if side.type === "form"}
        {@const { entry, old, keywords } = side}
        {#key side}
          <BibEntryForm
            bind:this={form}
            {entry}
            {old}
            {keywords}
            known={entries.keywords}
            separator={entries.separator}
            taken={all.map((one) => one.key).filter((key) => key !== old)}
            keyNote={say("manager.keyNote")}
            makeKey={(written) => library.makeKey(written, old)}
            makesKey={old === null}
            hidden={ELSEWHERE}
            onsave={(done) => void save(done, old)}
            oncancel={() => ((leaving = null), (side = { type: "entry" }))}
          />
        {/key}
      {:else if side.type === "paste"}
        <h2>{say("manager.importTitle")}</h2>
        <div class="files">
          <button type="button" class="main" onclick={() => void backend.choosePapers().then(takeFiles)}>{say("manager.importFiles")}</button>
          <span class="hint">{say("manager.importFilesHint")}</span>
        </div>
        <PasteImport bind:this={paste} onimport={(text) => void importText(text)} oncancel={() => (side = { type: "entry" })} />
      {:else if side.type === "keywords"}
        <KeywordsView
          rows={entries.keywords}
          similar={entries.similar}
          onrename={(from, to) => changeKeyword({ type: "RenameKeyword", value: { from, to } })}
          ondelete={(keyword) => changeKeyword({ type: "DeleteKeyword", value: { keyword } })}
          onshow={(value) => (filter = { type: "keyword", value })}
        />
      {:else if side.type === "lookUp"}
        {@const { text, for: old } = side}
        {#key side}
          <LookUp {backend} {library} {tools} {text} onfound={(record) => offerRecord(record, old)} oncancel={() => (side = { type: "entry" })} />
        {/key}
      {:else if side.type === "offer"}
        {@const made = side.offer}
        {#key made}
          <FieldReview
            title={made.title}
            by={made.by}
            why={made.why}
            rows={made.rows}
            kind={made.kind}
            apply={made.apply}
            leave={say(made.leave ? "manager.compare.dismiss" : "manager.cancel")}
            draw={(symbols) => library.drawSymbols(symbols)}
            onapply={(rows, kind) => void takeOffer(rows, kind)}
            onleave={() => void leaveOffer()}
          />
        {/key}
      {:else if one}
        {@const entry = one}
        <EntryDetail
          bind:this={detail}
          {library}
          {tools}
          {entry}
          proposals={library.proposals.filter((proposal) => proposal.what.type === "Entry" && proposal.what.value.key === entry.key)}
          writing={side.type === "summary"}
          onwriting={(writing) => (side = { type: writing ? "summary" : "entry" })}
          oncite={() => void tools.use([entry.key], true)}
          onadd={() => void tools.use([entry.key], false)}
          onedit={edit}
          onduplicate={() => duplicate(entry)}
          ondelete={remove}
          onattach={() => void attach(entry)}
          oncomplete={() => (side = { type: "lookUp", text: identifierOf(entry), for: entry.key })}
          onreview={review}
          onkeyword={(value) => (filter = { type: "keyword", value })}
          ongo={go}
        />
      {:else if picked.length > 1}
        <SeveralEntries
          {library}
          {tools}
          entries={picked}
          known={entries.keywords}
          onmerge={merge}
          onkeys={makeKeys}
          onexport={() => (exporting = true)}
          ondelete={remove}
        />
      {:else}
        <p class="hint">{say("manager.none")}</p>
      {/if}
    </div>
  </div>
{/if}
{#if held}<div class="drop" role="status">{say("manager.drop")}</div>{/if}
{#if newKeys.asked}
  <KeysBox what={newKeys.asked} onclose={() => (newKeys.asked = null)} onchange={(keys, places) => newKeys.answer(keys, places)} />
{/if}
{#if exporting}
  <ExportBox {backend} {library} {tools} chosen={chosen.keys} shown={listed.map((entry) => entry.key)} all={all.map((entry) => entry.key)} onclose={() => (exporting = false)} />
{/if}

<script lang="ts" module>
  /** What an entry is identified by: its DOI, its arXiv id, or an address that may hold one. */
  function identifierOf(entry: BibEntryRow): string {
    const value = (name: string): string => entry.fields.find((field) => field.name === name)?.value ?? "";
    return value("doi") || (value("eprint") && `arXiv:${value("eprint")}`) || value("url");
  }
</script>

<style>
  .columns {
    display: grid;
    grid-template-columns: 200px minmax(280px, 1fr) minmax(320px, 1.15fr);
    height: 100%;
  }
  .filters,
  .middle {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-right: 1px solid var(--line);
  }
  .proposed {
    margin: var(--space-4) var(--space-3) 0;
    padding: var(--space-3) var(--space-2);
    border-radius: var(--radius);
    background: var(--accent-soft);
  }
  .proposed h3 {
    padding: 0 var(--space-4);
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    padding: var(--space-4) var(--space-5) 0;
  }
  .bar input {
    flex: 1;
  }
  .list {
    flex: 1;
    min-height: 0;
    margin-top: var(--space-4);
    border-top: 1px solid var(--line);
  }
  .status {
    padding: var(--space-3) var(--space-5);
    border-top: 1px solid var(--line);
  }
  .side {
    min-height: 0;
    overflow-y: auto;
    padding: var(--space-6);
  }
  .side h2 {
    margin-bottom: var(--space-5);
    font-size: 17px;
  }
  .files button {
    flex: none;
  }
  .files {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    margin-bottom: var(--space-6);
  }
  .drop {
    position: fixed;
    inset: 12px;
    z-index: 20;
    display: grid;
    place-items: center;
    border: 2px dashed var(--accent);
    border-radius: var(--radius-large);
    background: var(--veil);
    color: var(--accent-ink);
    font-size: var(--text-large);
    pointer-events: none;
  }
  /* A narrow window leaves out the filters, then stacks the entry under the list. */
  @media (max-width: 900px) {
    .columns {
      grid-template-columns: minmax(240px, 1fr) minmax(280px, 1.15fr);
    }
    .filters {
      display: none;
    }
  }
  @media (max-width: 600px) {
    .columns {
      grid-template-columns: 1fr;
      grid-template-rows: 1fr 1fr;
    }
    .middle {
      border-right: 0;
      border-bottom: 1px solid var(--line);
    }
  }
  /* The buttons of a form are at the foot of the panel, under its padding. */
  .side :global(.form-end) {
    bottom: calc(-1 * var(--space-6));
  }
</style>
