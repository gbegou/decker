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
  import BibEntryForm from "$ui/parts/bibliography/BibEntryForm.svelte";
  import { editOf, emptyBibEntry, filterBibEntries, importLine, sortBibEntries, type SortBy } from "$ui/parts/bibliography/bibEntries";
  import FieldReview from "$ui/parts/library/FieldReview.svelte";
  import ManagedList from "$ui/parts/library/ManagedList.svelte";
  import UnsavedForm from "$ui/parts/library/UnsavedForm.svelte";
  import type { LibraryProposal } from "$ui/wire/LibraryProposal";
  import type { BibEntryRow } from "$ui/wire/BibEntryRow";
  import type { BibEntryEdit } from "$ui/wire/BibEntryEdit";
  import type { BibEntries } from "$ui/wire/BibEntries";
  import type { Filing } from "$ui/wire/Filing";
  import { say } from "$ui/words/words";
  import type { LibraryBackend } from "./backend";
  import { identifierOf } from "./batch.svelte";
  import BatchBox from "./BatchBox.svelte";
  import EntryDetail from "./EntryDetail.svelte";
  import EntryRow from "./EntryRow.svelte";
  import { Files, targetAt } from "./files.svelte";
  import FilingBox from "./FilingBox.svelte";
  import ExportBox from "./ExportBox.svelte";
  import FilterButton from "./FilterButton.svelte";
  import Filters from "./Filters.svelte";
  import ImportSide from "./ImportSide.svelte";
  import KeysBox from "./KeysBox.svelte";
  import LookUp from "./LookUp.svelte";
  import { NewKeys } from "./newKeys.svelte";
  import ProposedEntries from "./ProposedEntries.svelte";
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
  /** Where the filters hang, when a narrow window shows them: how far from the top. `null` while they are closed. */
  let filtersAt: number | null = $state(null);
  let filterButton: FilterButton | undefined = $state();
  let filtersBox: HTMLElement | undefined = $state();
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
  /** What the right side holds that something can be typed in: each says whether something was. */
  let form: BibEntryForm | undefined = $state();
  let paste: ImportSide | undefined = $state();
  let detail: EntryDetail | undefined = $state();
  let list: { focus: () => void; find: () => void } | undefined = $state();

  const all = $derived(entries?.entries ?? []);
  const listed = $derived.by(() => {
    if (!entries) return [];
    const found = filterBibEntries(reduced(entries, filter), query);
    // Copies of one entry stay side by side: that is what the filter is for.
    return filter.type === "duplicates" ? found : sortBibEntries(found, sort);
  });
  const picked = $derived(all.filter((entry) => chosen.keys.includes(entry.key)));
  const one = $derived(picked.length === 1 ? (picked[0] ?? null) : null);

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
    const write = async (): Promise<void> => {
      // A new entry without a key is given one by the pattern of the person's options.
      const done = await library.changeBibEntries({ type: "Put", value: { old, entry } });
      leaving = null;
      await written(from, done.key);
      await newKeys.told(done.told_apart);
    };
    await tools.run(() => newKeys.before(old && entry.key !== old ? [[old, entry.key]] : [], say("manager.changeKey"), write));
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

  /** The files given to the window. */
  // svelte-ignore state_referenced_locally
  const files = new Files({
    backend,
    library,
    tools,
    importText,
    show: async (key) => {
      entries = await library.entries();
      go(key);
    },
    ontaken: async (taken) => {
      entries = await library.entries();
      // The new entries are chosen, ready to be completed; not over something the person does meanwhile.
      if (side.type === "entry" && taken.added.length > 0) select(taken.added);
      if (taken.apart.length > 0) await newKeys.told(taken.apart);
    },
    told: (pairs) => newKeys.told(pairs),
  });
  const batch = files.batch;

  /** Chooses entries in the list, which then holds them all. */
  function select(keys: string[]): void {
    leave(() => {
      filter = { type: "all" };
      query = "";
      chosen = { keys, at: keys[0] ?? null, from: keys[0] ?? null };
      side = { type: "entry" };
    });
  }

  /** Stores or renames the files of the entries chosen, when they are kept in a folder. */
  const onfile = $derived(files.kept ? (what: Filing) => files.file(chosen.keys, what) : null);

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
  async function takeOffer(rows: Comparison[], kind: string | null, chosen: string | null): Promise<void> {
    if (side.type !== "offer") return;
    const from = side;
    const { take, changes, leave: refuse } = side.offer;
    const write = async (): Promise<void> => {
      const { key, taken } = await take(rows, kind, chosen);
      await written(from, key);
      await newKeys.told(taken && key ? [[taken, key]] : []);
    };
    // A proposal that changes a key changes one; the other offer that does is a merge.
    await tools.run(() => newKeys.before(changes?.(chosen) ?? [], say(refuse ? "manager.changeKey" : "manager.mergeTitle"), write));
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

  /** Opens the filters in a narrow window, with the keyboard on the one that is on, or closes them. */
  function toggleFilters(top: number): void {
    filtersAt = filtersAt === null ? top : null;
    void tick().then(() => filtersBox?.querySelector<HTMLElement>("[aria-pressed=true], button")?.focus());
  }

  /** Does what a filter is pressed for; one that hangs over the list then goes away. */
  function filtered(work: () => void): void {
    work();
    if (filtersAt === null) return;
    filtersAt = null;
    list?.focus();
  }

  /** When the entries were last read, while many are added. */
  let readAt = 0;
  $effect(() => {
    void library.revision;
    // Reading them after each of two hundred papers would take longer than the papers. The last time
    // is when nothing is being done any more.
    if (batch.progress && Date.now() - readAt < 1000) return;
    readAt = Date.now();
    void library.entries().then((found) => (entries = found));
  });

  /** Whether a box is open over the window: its keys are not for the list. */
  const covered = $derived(tools.covered || exporting || newKeys.asked !== null || files.asked !== null);

  const mac = onMac();
  function keyDown(event: KeyboardEvent): void {
    if (covered) return;
    const mod = mac ? event.metaKey : event.ctrlKey;
    const typing = event.target instanceof HTMLElement && event.target.closest("input, textarea, select") !== null;
    const key = event.key.toLowerCase();
    if (key === "escape" && filtersAt !== null) ((filtersAt = null), filterButton?.focus());
    else if (mod && key === "f") list?.find();
    else if (key === "/" && !typing && !mod) list?.find();
    else if (mod && key === "n") openForm(emptyBibEntry(), null, []);
    else if (mod && key === "enter") void tools.use(chosen.keys, true);
    else if (key === "escape" && side.type !== "entry") leave(() => ((side = { type: "entry" }), list?.focus()));
    else return;
    event.preventDefault();
  }

  /** What is pasted outside a field is added. */
  function pasted(event: ClipboardEvent): void {
    const typing = event.target instanceof HTMLElement && event.target.closest("input, textarea") !== null;
    const text = event.clipboardData?.getData("text/plain") ?? "";
    if (typing || covered || text.trim() === "") return;
    event.preventDefault();
    leave(() => void importText(text));
  }

  // The search has the keyboard from the start, as soon as there is something to search.
  let started = false;
  $effect(() => {
    if (list && !started) list.find();
    started = started || list !== undefined;
  });

  /** The column at the right. */
  let sideBox: HTMLElement | undefined = $state();

  // What had the keyboard may have gone with what was just done: a form saved, an import, a merge,
  // a keyword changed. The list takes it, or the keywords while they are gone through one by one;
  // else the next key would do nothing.
  $effect(() => {
    void [side, entries, chosen, leaving, exporting, newKeys.asked, newKeys.apart, files.asked, batch.progress, batch.result];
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
      (given, at) => {
        const target = targetAt(at);
        // What is typed for the entry shown stays when a file is only attached.
        if (files.onlyAttached(given, target)) void files.take(given, target);
        else leave(() => void files.take(given, target));
      },
      (at) => (files.held = at && targetAt(at)),
    );
  });
</script>

<!-- A click elsewhere closes the filters that hang over the list, and so does another width, which may have them at the side. -->
<svelte:window
  onkeydown={keyDown}
  onpaste={pasted}
  onresize={() => (filtersAt = null)}
  onpointerdown={({ target }) => {
    if (target instanceof Element && !target.closest(".filters, [data-filters-button]")) filtersAt = null;
  }}
/>

{#if entries}
  <div class="columns">
    <div class="filters" class:open={filtersAt !== null} style:top="{filtersAt ?? 0}px" style:max-height={filtersAt === null ? undefined : `calc(100% - ${filtersAt + 8}px)`} bind:this={filtersBox}>
      <ProposedEntries proposals={library.proposals} onreview={(proposal) => filtered(() => review(proposal))} />
      <Filters
        {entries}
        {filter}
        places={tools.places}
        onfilter={(next) => filtered(() => (filter = isSame(filter, next) ? { type: "all" } : next))}
        oncited={(place, name) => filtered(() => void cited(place, name))}
        onother={() => filtered(() => void citedElsewhere())}
        onkeywords={() => filtered(() => leave(() => (side = { type: "keywords" })))}
      />
    </div>
    <div class="middle">
      <div class="bar">
        <button type="button" class="main" data-tip="{say('manager.new')} ({shownShortcut('Mod+N', mac)})" onclick={() => openForm(emptyBibEntry(), null, [])}>{say("manager.new")}</button>
        <button type="button" onclick={() => leave(() => (side = { type: "paste" }))}>{say("manager.import")}</button>
        <button type="button" onclick={() => leave(() => (side = { type: "lookUp", text: "", for: null }))}>{say("manager.lookUp")}</button>
        <button type="button" disabled={all.length === 0} onclick={() => (exporting = true)}>{say("manager.export")}</button>
      </div>
      <FilterButton bind:this={filterButton} {filter} proposals={library.proposals} open={filtersAt !== null} ontoggle={toggleFilters} />
      <div class="list">
        <ManagedList
          bind:this={list}
          items={listed}
          shape={{ type: "rows", height: 56 }}
          keyOf={(entry) => entry.key}
          label={say("manager.list")}
          empty={say(all.length === 0 ? "manager.empty" : "manager.nothing")}
          choice={{ chosen, many: true, onchoose: choose, onopen: edit, ondelete: remove }}
          over={files.held?.key ?? null}
          bind:query
          searchLabel={say("manager.search")}
          searchHelp={say("manager.searchHelp")}
        >
          {#snippet beside()}
            <select bind:value={sort} aria-label={say("bibliography.sort")}>
              {#each SORTS as by (by)}<option value={by}>{say(`bibliography.sort.${by}`)}</option>{/each}
            </select>
          {/snippet}
          {#snippet row(entry)}<EntryRow {entry} />{/snippet}
        </ManagedList>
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
      <BatchBox {batch} onselect={batch.result && batch.result.added.every((key) => chosen.keys.includes(key)) ? null : select} />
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
        <ImportSide
          bind:this={paste}
          onfiles={() => void backend.choosePapers().then((chosen) => files.take(chosen))}
          onimport={(text) => void importText(text)}
          oncancel={() => (side = { type: "entry" })}
        />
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
            key={made.key}
            apply={made.apply}
            leave={say(made.leave ? "manager.compare.dismiss" : "manager.cancel")}
            draw={(symbols) => library.drawSymbols(symbols)}
            onapply={(rows, kind, key) => void takeOffer(rows, kind, key)}
            onleave={() => void leaveOffer()}
          />
        {/key}
      {:else if one}
        {@const entry = one}
        <EntryDetail
          bind:this={detail}
          {backend}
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
          onattach={() => void files.attach(entry)}
          {onfile}
          over={files.held?.key === entry.key ? (files.held.files ? "list" : "entry") : null}
          oncomplete={() => (side = { type: "lookUp", text: identifierOf(entry), for: entry.key })}
          onreview={review}
          onkeyword={(value) => (filter = { type: "keyword", value })}
          ongo={go}
        />
      {:else if picked.length > 1}
        <SeveralEntries
          {backend}
          {library}
          {tools}
          entries={picked}
          known={entries.keywords}
          onmerge={merge}
          onkeys={makeKeys}
          oncomplete={() => void files.complete(picked)}
          {onfile}
          onexport={() => (exporting = true)}
          ondelete={remove}
        />
      {:else}
        <p class="hint">{say("manager.none")}</p>
      {/if}
    </div>
  </div>
{/if}
{#if files.held}<div class="drop" role="status"><p>{say("manager.drop")}</p></div>{/if}
{#if newKeys.asked}
  <KeysBox what={newKeys.asked} onclose={() => (newKeys.asked = null)} onchange={(keys, places) => newKeys.answer(keys, places)} />
{/if}
{#if files.asked}
  <FilingBox what={files.asked.what} plan={files.asked.plan} moves={tools.options?.file_rule.moves ?? false} onfile={() => files.fileAsked()} onclose={() => (files.asked = null)} />
{/if}
{#if exporting}
  <ExportBox {backend} {library} {tools} chosen={chosen.keys} shown={listed.map((entry) => entry.key)} all={all.map((entry) => entry.key)} onclose={() => (exporting = false)} />
{/if}

<style>
  .columns {
    position: relative;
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
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    padding: var(--space-4) var(--space-5) 0;
  }
  .bar button {
    padding-inline: var(--space-4);
    white-space: nowrap;
  }
  .list {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .list > :global(.search) {
    padding: var(--space-4) var(--space-5);
    border-bottom: 1px solid var(--line);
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
  .drop {
    position: fixed;
    inset: 0;
    z-index: 20;
    display: grid;
    place-items: end center;
    border: 2px dashed var(--accent);
    background: var(--veil);
    pointer-events: none;
  }
  /* The entries stay readable: one of them may be where the file goes. */
  .drop p {
    margin: var(--space-6);
    padding: var(--space-4) var(--space-6);
    border-radius: var(--radius);
    background: var(--surface);
    font-size: var(--text-large);
  }
  /* In the smallest window, the four buttons over the list stay on one line. */
  @media (max-width: 1040px) {
    .columns {
      grid-template-columns: 180px minmax(280px, 1fr) minmax(320px, 1.1fr);
    }
    .bar {
      gap: var(--space-2);
    }
  }
  /* A narrow window has the filters behind a button (FilterButton.svelte), then stacks the entry under the list. */
  @media (max-width: 900px) {
    .columns {
      grid-template-columns: minmax(240px, 1fr) minmax(280px, 1.15fr);
    }
    .filters {
      display: none;
    }
    .filters.open {
      display: flex;
      position: absolute;
      z-index: 10;
      left: var(--space-5);
      width: 240px;
      overflow: auto;
      border: 1px solid var(--line);
      border-radius: var(--radius);
      background: var(--surface);
      box-shadow: var(--shadow-menu);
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
