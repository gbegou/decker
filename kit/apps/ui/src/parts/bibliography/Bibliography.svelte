<!--
  The bibliography manager: the works of the document's `.bib` files, as a list beside the
  pages, with a form to add and edit them.

  The list is asked again from the session whenever the document changes (its `revision`
  grows). Every change of a work goes through `document.changeWorks`: the session writes
  the `.bib` file without touching what it did not change, and the change is one step of
  undo. "Cite" puts a citation of the work at the caret.
-->
<script lang="ts">
  import type { OpenDocument } from "../../document/open.svelte";
  import type { CitationUse } from "../../wire/CitationUse";
  import type { ImportReport } from "../../wire/ImportReport";
  import type { Work } from "../../wire/Work";
  import type { WorkEdit } from "../../wire/WorkEdit";
  import type { Works } from "../../wire/Works";
  import { say } from "../../words/words";
  import PasteImport from "./PasteImport.svelte";
  import WorkForm from "./WorkForm.svelte";
  import WorkRow from "./WorkRow.svelte";
  import { citationOf, editOf, emptyWork, filterWorks, sortWorks, type SortBy } from "./works";

  interface Props {
    document: OpenDocument;
    /** Grows when the person asks for a new work (a command): the form opens. */
    newRequest?: number;
    /** Called after a click that goes to the pages, so that the app gives them the keyboard. */
    onwent?: () => void;
  }
  let { document, newRequest = 0, onwent }: Props = $props();

  const SORTS: SortBy[] = ["author", "year", "title", "key", "uses"];

  let works = $state<Works | null>(null);
  let query = $state("");
  let sort: SortBy = $state("author");
  /** The work in the form, and the key it has in the file (`null` for a new one). */
  let editing: { work: WorkEdit; old: string | null } | null = $state(null);
  let pasting = $state(false);
  /** What the last change said, or why it failed. */
  let said = $state("");
  let failed = $state(false);
  let fileField: HTMLInputElement | undefined = $state();

  $effect(() => {
    void document.revision;
    void document.works().then((found) => (works = found));
  });

  // A request for a new work (the command) opens the form.
  let seen = 0;
  $effect(() => {
    if (newRequest !== seen) {
      seen = newRequest;
      newWork();
    }
  });

  const shown = $derived(sortWorks(filterWorks(works?.works ?? [], query), sort));
  const keys = $derived((works?.works ?? []).map((work) => work.key));

  function newWork(): void {
    pasting = false;
    editing = { work: emptyWork(), old: null };
  }

  /** Runs a change of the works; says what it did, or why it could not. */
  async function change(run: () => Promise<ImportReport | null | undefined>): Promise<boolean> {
    try {
      const report = await run();
      said = report ? reportLine(report) : "";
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
    if (done) editing = null;
  }

  async function importText(text: string): Promise<void> {
    const done = await change(async () => (await document.changeWorks({ type: "Import", value: { text } })).import);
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
    pasting = false;
    editing = { work: editOf(work), old: work.key };
  }

  function act(work: Work, run: () => Promise<unknown>): void {
    void change(async () => {
      await run();
      return null;
    });
  }

  function cite(work: Work): void {
    document.input({ type: "Put", value: [citationOf(work.key)] });
    onwent?.();
  }

  function go(use: CitationUse): void {
    document.input({ type: "Select", value: { type: "Text", value: { anchor: use.at, focus: use.at } } });
    onwent?.();
  }
</script>

<section class="bibliography" aria-label={say("bibliography.title")}>
  <h2>{say("bibliography.title")} <span class="count">{say("bibliography.count", { count: keys.length })}</span></h2>
  <div class="tools">
    <button type="button" onclick={newWork}>{say("bibliography.new")}</button>
    <button type="button" onclick={() => ((pasting = !pasting), (editing = null))}>{say("bibliography.paste")}</button>
    <button type="button" onclick={() => fileField?.click()}>{say("bibliography.import")}</button>
    <input bind:this={fileField} type="file" accept=".bib,.json,.txt" hidden onchange={chosen} />
  </div>
  {#if said}
    <p class="said" class:failed role={failed ? "alert" : "status"}>{said}</p>
  {/if}
  {#if works && works.unknown.length > 0}
    <p class="said failed">{say("bibliography.unknown", { keys: works.unknown.join(", ") })}</p>
  {/if}
  {#if pasting}
    <PasteImport onimport={(text) => void importText(text)} oncancel={() => (pasting = false)} />
  {/if}
  {#if editing}
    <WorkForm work={editing.work} old={editing.old} taken={keys.filter((key) => key !== editing?.old)} onsave={(work) => void save(work)} oncancel={() => (editing = null)} />
  {/if}
  <div class="tools">
    <input type="search" bind:value={query} aria-label={say("bibliography.search")} placeholder={say("bibliography.search")} />
    <select bind:value={sort} aria-label={say("bibliography.sort")}>
      {#each SORTS as by (by)}
        <option value={by}>{say(`bibliography.sort.${by}`)}</option>
      {/each}
    </select>
  </div>
  {#each shown as work (work.file + work.key)}
    <WorkRow
      {work}
      oncite={() => cite(work)}
      onedit={() => edit(work)}
      onduplicate={() => act(work, () => document.changeWorks({ type: "Duplicate", value: { key: work.key } }, work.file))}
      ondelete={() => act(work, () => document.changeWorks({ type: "Remove", value: { key: work.key } }, work.file))}
      ongo={go}
    />
  {:else}
    <p class="empty">{say(keys.length === 0 ? "bibliography.none" : "bibliography.noMatch")}</p>
  {/each}
</section>

<style>
  .bibliography {
    display: flex;
    flex-direction: column;
    gap: 8px;
    height: 100%;
    box-sizing: border-box;
    padding: 10px;
    overflow: auto;
    background: var(--panel);
  }
  h2 {
    margin: 0;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  .count {
    font-weight: 400;
    text-transform: none;
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .tools input[type="search"] {
    flex: 1;
    min-width: 0;
  }
  input,
  select {
    padding: 4px 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--paper-ink);
    font: inherit;
  }
  p {
    margin: 0;
  }
  .said {
    font-size: 11px;
    color: var(--ink-soft);
  }
  .said.failed {
    color: var(--error);
  }
  .empty {
    color: var(--ink-soft);
  }
</style>
