<!--
  The bibliography of a person: filters at the left, the entries in the middle, one of them at
  the right, to read, to edit, or beside what is proposed for it.

  Everything is a call to the library (`library/open.svelte.ts`), which saves the file at each
  change and makes it a step of undo. What this window keeps is only what is looked at.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { onMac, shownShortcut } from "$ui/commands/shortcut";
  import { compared, identifierIn, isSame, mergedFields, NOTHING, only, reduced, takenOf, type Chosen, type Comparison, type Filter } from "$ui/library/browse";
  import type { OpenLibrary } from "$ui/library/open.svelte";
  import KeywordsView from "$ui/parts/bibliography/KeywordsView.svelte";
  import PasteImport from "$ui/parts/bibliography/PasteImport.svelte";
  import WorkForm from "$ui/parts/bibliography/WorkForm.svelte";
  import { editOf, emptyWork, filterWorks, sortWorks, type SortBy } from "$ui/parts/bibliography/works";
  import FieldReview from "$ui/parts/library/FieldReview.svelte";
  import UnsavedForm from "$ui/parts/library/UnsavedForm.svelte";
  import type { LibraryProposal } from "$ui/wire/LibraryProposal";
  import type { Work } from "$ui/wire/Work";
  import type { WorkEdit } from "$ui/wire/WorkEdit";
  import type { Works } from "$ui/wire/Works";
  import { say } from "$ui/words/words";
  import type { Dropped, LibraryBackend } from "./backend";
  import EntryDetail from "./EntryDetail.svelte";
  import EntryList from "./EntryList.svelte";
  import ExportBox from "./ExportBox.svelte";
  import Filters from "./Filters.svelte";
  import LookUp from "./LookUp.svelte";
  import SeveralEntries from "./SeveralEntries.svelte";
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

  /** Values offered for an entry, to be taken one by one. */
  interface Offer {
    title: string;
    /** Who offers, when it is an assistant. */
    by?: string;
    why: string;
    /** The entry there is; `null` for a new one. */
    old: string | null;
    rows: Comparison[];
    kind: { now: string; value: string } | null;
    apply: string;
    /** Takes what was chosen; gives the key of the entry written. */
    take: (rows: Comparison[], kind: string | null) => Promise<string | null>;
    /** What leaving it means, for a proposal: it is answered with a no. */
    leave?: () => Promise<void>;
  }

  /** What the right side shows in place of the entry chosen. */
  type Side =
    | { type: "entry" }
    | { type: "summary" }
    | { type: "form"; work: WorkEdit; old: string | null; keywords: string[] }
    | { type: "paste" | "keywords" }
    | { type: "lookUp"; text: string; for: string | null }
    | { type: "offer"; offer: Offer };

  let works = $state.raw<Works | null>(null);
  let query = $state("");
  let sort: SortBy = $state("author");
  let filter: Filter = $state.raw({ type: "all" });
  let chosen: Chosen = $state.raw(NOTHING);
  let side: Side = $state.raw({ type: "entry" });
  /** What to do once the person agreed to drop what the form holds. */
  let leaving: (() => void) | null = $state.raw(null);
  let exporting = $state(false);
  /** Whether files are held over the window. */
  let held = $state(false);
  let form: WorkForm | undefined = $state();
  let list: EntryList | undefined = $state();
  let search: HTMLInputElement | undefined = $state();

  $effect(() => {
    void library.revision;
    void library.works().then((found) => (works = found));
  });

  const all = $derived(works?.works ?? []);
  const listed = $derived.by(() => {
    if (!works) return [];
    const found = filterWorks(reduced(works, filter), query);
    // Copies of one work stay side by side: that is what the filter is for.
    return filter.type === "duplicates" ? found : sortWorks(found, sort);
  });
  const picked = $derived(all.filter((work) => chosen.keys.includes(work.key)));
  const one = $derived(picked.length === 1 ? (picked[0] ?? null) : null);
  /** The entries proposed that the library does not have. */
  const proposedNew = $derived(library.proposals.filter((proposal) => proposal.what.type === "Entry" && proposal.what.value.key === null));

  /** Does `next`, which takes the place of the right side: asks first when something was typed. */
  function leave(next: () => void): void {
    if (side.type === "form" && form?.changed()) leaving = next;
    else next();
  }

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
    if (key) works = await library.works();
    if (side !== from) return;
    side = { type: "entry" };
    if (key) go(key);
  }

  /** Shows an entry that was just made or is cited: the list must hold it. */
  function go(key: string): void {
    leave(() => {
      if (!listed.some((work) => work.key === key)) {
        filter = { type: "all" };
        query = "";
      }
      chosen = only(key);
      side = { type: "entry" };
    });
  }

  function openForm(work: WorkEdit, old: string | null, keywords: string[]): void {
    leave(() => (side = { type: "form", work, old, keywords }));
  }

  function edit(): void {
    if (one) openForm(editOf(one), one.key, one.keywords);
  }

  async function save(work: WorkEdit, old: string | null): Promise<void> {
    const from = side;
    await tools.run(async () => {
      // A new entry without a key is given one by the pattern of the person's options.
      const key =
        old === null && work.key === ""
          ? await library.takeFields(null, work.kind, null, work.fields)
          : (await library.changeWorks({ type: "Put", value: { old, work } })).key;
      leaving = null;
      await written(from, key);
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
      const report = (await library.changeWorks({ type: "Import", value: { text } })).import;
      await written(from, null);
      if (!report) return null;
      if (report.added.length > 0) chosen = { keys: report.added, at: report.added[0] ?? null, from: report.added[0] ?? null };
      return say("bibliography.report", { added: report.added.length, skipped: report.duplicates.length, renamed: report.renamed.length });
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
          works = await library.works();
          go(taken.key);
          return say(taken.new ? "manager.paperNew" : "manager.paperJoined", { key: taken.key });
        });
      } else if (["bib", "ris", "json", "txt"].includes(ending)) {
        await importText(typeof file === "string" ? await library.readFile(file) : await file.text());
      } else {
        await tools.run(() => Promise.reject(new Error(say("manager.notTaken", { name }))));
      }
    }
  }

  async function attach(work: Work): Promise<void> {
    const path = await backend.choosePdf();
    if (path) await tools.run(() => library.attach(work.key, path));
  }

  function remove(): void {
    void tools.run(async () => {
      const keys = picked.map((work) => work.key);
      if (keys.length === 0) return;
      const done = await library.changeWorks({ type: "RemoveMany", value: { keys } });
      chosen = NOTHING;
      return say("manager.deleted", { count: done.count });
    });
  }

  /** Makes the keys of the entries chosen again, by the pattern; they stay chosen. */
  function makeKeys(): void {
    void tools.run(async () => {
      const [keys, places] = [picked.map((work) => work.key), picked.map((work) => all.indexOf(work))];
      const done = await library.changeWorks({ type: "MakeKeys", value: { keys, pattern: tools.options?.key_pattern ?? "" } });
      works = await library.works();
      // An entry keeps its place in the file: that is how it is known under another key.
      const now = places.flatMap((place) => all[place]?.key ?? []);
      chosen = { keys: now, at: now[0] ?? null, from: now[0] ?? null };
      return say("manager.keysMade", { count: done.count });
    });
  }

  function duplicate(work: Work): void {
    void tools.run(async () => {
      const key = (await library.changeWorks({ type: "Duplicate", value: { key: work.key } })).key;
      works = await library.works();
      if (key) go(key);
    });
  }

  /** Shows a record found for an identifier beside the entry it is for, or as a new entry. */
  function offerRecord(record: WorkEdit, old: string | null): void {
    const now = all.find((work) => work.key === old) ?? null;
    offer({
      title: say("manager.compare.lookUp"),
      why: "",
      old,
      rows: compared(now?.fields ?? [], record.fields),
      kind: now && now.kind === record.kind ? null : { now: now?.kind ?? "", value: record.kind },
      apply: say(old === null ? "manager.compare.create" : "manager.compare.apply"),
      take: (rows, kind) => library.takeFields(old, kind, null, takenOf(rows)),
    });
  }

  function review(proposal: LibraryProposal): void {
    if (proposal.what.type !== "Entry") return;
    const { key, new_key, kind, fields } = proposal.what.value;
    const now = all.find((work) => work.key === key) ?? null;
    offer({
      title: key === null ? say("manager.compare.new") : say("manager.compare.change", { key }),
      by: proposal.by,
      why: proposal.why,
      old: key,
      rows: fields.map((field) => ({ ...field, take: field.now.trim() === "" })),
      kind: kind && kind !== now?.kind ? { now: now?.kind ?? "", value: kind } : null,
      apply: say(key === null ? "manager.compare.create" : "manager.compare.apply"),
      take: (rows, taken) => library.answer(proposal.id, { type: "Fields", value: { key: key === null ? new_key : null, kind: taken, fields: takenOf(rows) } }),
      leave: async () => void (await library.answer(proposal.id, { type: "Dismiss" })),
    });
  }

  /** Offers to make one entry of several: the first one chosen stays. */
  function merge(): void {
    const [into, ...others] = chosen.keys.flatMap((key) => all.find((work) => work.key === key) ?? []);
    if (!into || others.length === 0) return;
    offer({
      title: say("manager.compare.merge", { key: into.key }),
      why: "",
      old: into.key,
      rows: compared(into.fields, mergedFields(into, others)).map((row) => (row.name === "file" ? { ...row, take: true } : row)),
      kind: null,
      apply: say("manager.mergeTitle"),
      take: async (rows) => {
        const taken = takenOf(rows);
        const names = new Set(taken.map((field) => field.name));
        const fields = [...into.fields.filter((field) => !names.has(field.name)), ...taken];
        const work = { kind: into.kind, key: into.key, fields };
        await library.changeWorks({ type: "Merge", value: { into: into.key, from: others.map((other) => other.key), work } });
        return into.key;
      },
    });
  }

  function offer(next: Offer): void {
    leave(() => (side = { type: "offer", offer: next }));
  }

  async function takeOffer(rows: Comparison[], kind: string | null): Promise<void> {
    if (side.type !== "offer") return;
    const from = side;
    const { take } = side.offer;
    await tools.run(async () => {
      await written(from, await take(rows, kind));
    });
  }

  async function leaveOffer(): Promise<void> {
    if (side.type !== "offer") return;
    const { leave: refuse } = side.offer;
    side = { type: "entry" };
    if (refuse) await tools.run(refuse);
  }

  async function cited(place: string, name: string): Promise<void> {
    await tools.run(async () => {
      const keys = await library.usedIn(place);
      filter = { type: "cited", place, name, keys };
    });
  }

  async function citedElsewhere(): Promise<void> {
    const path = await backend.chooseCiting();
    if (path) await cited(path, path.split(/[\\/]/).filter(Boolean).pop() ?? path);
  }

  function changeKeyword(change: { type: "RenameKeyword"; value: { from: string; to: string } } | { type: "DeleteKeyword"; value: { keyword: string } }): void {
    void tools.run(async () => say("keywords.changed", { count: (await library.changeWorks(change)).count }));
  }

  const mac = onMac();
  function keyDown(event: KeyboardEvent): void {
    if (tools.covered || exporting) return;
    const mod = mac ? event.metaKey : event.ctrlKey;
    const typing = event.target instanceof HTMLElement && event.target.closest("input, textarea, select") !== null;
    const key = event.key.toLowerCase();
    if (mod && key === "f") search?.select();
    else if (key === "/" && !typing && !mod) search?.select();
    else if (mod && key === "n") openForm(emptyWork(), null, []);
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
    if (first && !listed.some((work) => work.key === chosen.at)) choose(only(first.key));
    list?.focus();
  }

  /** What is pasted outside a field is added. */
  function pasted(event: ClipboardEvent): void {
    const typing = event.target instanceof HTMLElement && event.target.closest("input, textarea") !== null;
    const text = event.clipboardData?.getData("text/plain") ?? "";
    if (typing || tools.covered || exporting || text.trim() === "") return;
    event.preventDefault();
    leave(() => void importText(text));
  }

  // The search has the keyboard from the start, as soon as there is something to search.
  let started = false;
  $effect(() => {
    if (search && !started) search.focus();
    started = started || search !== undefined;
  });

  onMount(() => {
    return backend.onDrop(
      (files) => leave(() => void takeFiles(files)),
      (over) => (held = over),
    );
  });
</script>

<svelte:window onkeydown={keyDown} onpaste={pasted} />

{#if works}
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
        {works}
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
        <button type="button" class="main" data-tip="{say('manager.new')} ({shownShortcut('Mod+N', mac)})" onclick={() => openForm(emptyWork(), null, [])}>{say("manager.new")}</button>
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
        <EntryList bind:this={list} works={listed} {chosen} empty={say(all.length === 0 ? "manager.empty" : "manager.nothing")} onchoose={choose} onedit={edit} ondelete={remove} />
      </div>
      <p class="status hint">
        {say("manager.shown", { shown: listed.length, count: all.length })}{chosen.keys.length > 1 ? ` · ${say("manager.chosen", { count: chosen.keys.length })}` : ""}
        {#if works.unread.length > 0}<br />{say("manager.unread", { count: works.unread.length, names: works.unread.join(", ") })}{/if}
      </p>
    </div>
    <div class="side">
      {#if leaving}
        <UnsavedForm
          name={side.type === "form" ? (side.old ?? "") : ""}
          onstay={() => (leaving = null)}
          ondrop={() => {
            const next = leaving;
            leaving = null;
            next?.();
          }}
        />
      {/if}
      {#if side.type === "form"}
        {@const { work, old, keywords } = side}
        {#key side}
          <WorkForm
            bind:this={form}
            {work}
            {old}
            {keywords}
            known={works.keywords}
            separator={works.separator}
            taken={all.map((one) => one.key).filter((key) => key !== old)}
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
        <PasteImport onimport={(text) => void importText(text)} oncancel={() => (side = { type: "entry" })} />
      {:else if side.type === "keywords"}
        <KeywordsView
          rows={works.keywords}
          similar={works.similar}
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
        {@const work = one}
        <EntryDetail
          {library}
          {tools}
          {work}
          proposals={library.proposals.filter((proposal) => proposal.what.type === "Entry" && proposal.what.value.key === work.key)}
          writing={side.type === "summary"}
          onwriting={(writing) => (side = { type: writing ? "summary" : "entry" })}
          oncite={() => void tools.use([work.key], true)}
          onadd={() => void tools.use([work.key], false)}
          onedit={edit}
          onduplicate={() => duplicate(work)}
          ondelete={remove}
          onattach={() => void attach(work)}
          oncomplete={() => (side = { type: "lookUp", text: identifierOf(work), for: work.key })}
          onreview={review}
          onkeyword={(value) => (filter = { type: "keyword", value })}
          ongo={go}
        />
      {:else if picked.length > 1}
        <SeveralEntries
          {library}
          {tools}
          works={picked}
          known={works.keywords}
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
{#if exporting}
  <ExportBox {backend} {library} {tools} chosen={chosen.keys} shown={listed.map((work) => work.key)} all={all.map((work) => work.key)} onclose={() => (exporting = false)} />
{/if}

<script lang="ts" module>
  /** What an entry is identified by: its DOI, its arXiv id, or an address that may hold one. */
  function identifierOf(work: Work): string {
    const value = (name: string): string => work.fields.find((field) => field.name === name)?.value ?? "";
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
</style>
