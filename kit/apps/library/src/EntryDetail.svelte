<!--
  One entry, to read: how a citation style prints it, the person's summary, the abstract, its
  keywords and fields, and what can be done with it.
-->
<script lang="ts">
  import type { OpenLibrary } from "$ui/library/open.svelte";
  import { fieldLabel, kindLabel } from "$ui/parts/bibliography/bibEntries";
  import SummaryText from "$ui/parts/library/SummaryText.svelte";
  import type { Filing } from "$ui/wire/Filing";
  import type { LibraryProposal } from "$ui/wire/LibraryProposal";
  import type { BibEntryRow } from "$ui/wire/BibEntryRow";
  import type { EntryFiles as Attached } from "$ui/wire/EntryFiles";
  import { say } from "$ui/words/words";
  import type { LibraryBackend } from "./backend";
  import EntryFiles from "./EntryFiles.svelte";
  import OpenLink from "./OpenLink.svelte";
  import SummaryEditor from "./SummaryEditor.svelte";
  import type { Tools } from "./tools";

  interface Props {
    backend: LibraryBackend;
    library: OpenLibrary;
    tools: Tools;
    entry: BibEntryRow;
    /** What is proposed for it. */
    proposals: LibraryProposal[];
    /** Whether the summary is being written. */
    writing: boolean;
    onwriting: (writing: boolean) => void;
    oncite: () => void;
    onadd: () => void;
    onedit: () => void;
    onduplicate: () => void;
    ondelete: () => void;
    onattach: () => void;
    /** Stores its files in the person's folder, or names them by the pattern; not given when there is no such folder. */
    onfile: ((what: Filing) => void) | null;
    /** Whether files are held over the entry: over its files (`list`), or elsewhere on it. */
    over: "list" | "entry" | null;
    oncomplete: () => void;
    onreview: (proposal: LibraryProposal) => void;
    onkeyword: (word: string) => void;
    /** Goes to another entry, cited in the summary. */
    ongo: (key: string) => void;
  }
  let { backend, library, tools, entry, proposals, writing, onwriting, oncite, onadd, onedit, onduplicate, ondelete, onattach, onfile, over, oncomplete, onreview, onkeyword, ongo }: Props = $props();

  /** What the fields list leaves out: it is shown in its own place, or is not for reading. */
  const ELSEWHERE = ["abstract", "keywords", "comment", "annotation", "annote", "review", "file"];

  /** The fields often written as an abbreviation the file defines (`@string`): its words are shown. */
  const ABBREVIATED = ["journal", "booktitle", "publisher"];

  let style = $state(localStorage.getItem("decker.style") ?? "apa");
  let formatted: string | null = $state(null);
  $effect(() => {
    void library.revision;
    const [key, wanted] = [entry.key, style];
    let late = false;
    library.formatted(key, wanted).then(
      (html) => !late && (formatted = html),
      () => !late && (formatted = ""),
    );
    return () => (late = true);
  });

  const abstract = $derived(entry.fields.find((field) => field.name === "abstract")?.value ?? "");
  const fields = $derived(entry.fields.filter((field) => !ELSEWHERE.includes(field.name) && field.value.trim() !== ""));
  const identified = $derived(entry.fields.some((field) => ["doi", "eprint", "url"].includes(field.name)));

  /** Its files and its pages on the web: asked for one entry at a time, as each file is looked for on the disk. */
  let found = $state.raw<{ of: string; files: Attached } | null>(null);
  const attached = $derived(found?.of === entry.key ? found.files : { files: [], links: [] });
  $effect(() => {
    void library.revision;
    const key = entry.key;
    let late = false;
    library.files(key).then(
      (files) => !late && (found = { of: key, files }),
      () => !late && (found = null),
    );
    return () => (late = true);
  });
  const hasPdf = $derived(entry.attached.some((path) => path.toLowerCase().endsWith(".pdf")));

  function chooseStyle(next: string): void {
    style = next;
    localStorage.setItem("decker.style", next);
  }

  let editor: SummaryEditor | undefined = $state();
  /** Whether the summary being written holds something that leaving it would lose. */
  export function changed(): boolean {
    return editor?.changed() ?? false;
  }

  async function saveSummary(text: string): Promise<void> {
    const done = await tools.run(async () => {
      await library.changeBibEntries({ type: "SetSummary", value: { key: entry.key, text } });
    });
    if (done) onwriting(false);
  }
</script>

<article aria-label={entry.key} data-entry={entry.key} class:over={over === "entry"}>
  <header>
    <h2>{entry.title || entry.key}</h2>
    <p class="under"><code>{entry.key}</code> · {kindLabel(entry.kind)}</p>
  </header>
  {#each proposals as proposal (proposal.id)}
    <div class="proposed" role="status">
      <span>{say("manager.proposed", { by: proposal.by })}</span>
      <button type="button" class="main" onclick={() => onreview(proposal)}>{say("manager.review")}</button>
    </div>
  {/each}
  <div class="tools">
    <button type="button" class="main" disabled={!tools.target} onclick={oncite}>{say("manager.cite")}</button>
    <button type="button" disabled={!tools.target} onclick={onadd}>{say("manager.add")}</button>
    <button type="button" onclick={onedit}>{say("manager.edit")}</button>
    {#if hasPdf}<button type="button" onclick={() => void tools.run(() => library.openPaper(entry.key))}>{say("manager.openPdf")}</button>{/if}
    {#if attached.links.length > 0}<OpenLink {library} {tools} links={attached.links} />{/if}
    {#if identified}<button type="button" onclick={oncomplete}>{say("manager.complete")}</button>{/if}
    <button type="button" onclick={onduplicate}>{say("manager.duplicate")}</button>
    <button type="button" onclick={ondelete}>{say("manager.delete")}</button>
  </div>
  {#if entry.missing.length > 0}
    <p class="missing">{say("manager.missing", { fields: entry.missing.map(fieldLabel).join(", ") })}</p>
  {/if}

  <section aria-label={say("manager.summary")}>
    <h3>
      {say("manager.summary")}
      {#if !writing}<button type="button" class="link" onclick={() => onwriting(true)}>{say(entry.summary ? "manager.editSummary" : "manager.writeSummary")}</button>{/if}
    </h3>
    {#if writing}
      {#key entry.key}
        <SummaryEditor bind:this={editor} text={entry.summary} draw={(symbols) => library.drawSymbols(symbols)} onsave={(text) => void saveSummary(text)} oncancel={() => onwriting(false)} />
      {/key}
    {:else if entry.summary}
      <SummaryText text={entry.summary} draw={(symbols) => library.drawSymbols(symbols)} oncite={ongo} />
    {:else}
      <p class="hint">{say("manager.noSummary")}</p>
    {/if}
  </section>

  <EntryFiles {backend} {library} {tools} {entry} files={attached.files} over={over === "list"} {onattach} />
  {#if onfile && attached.files.length > 0}
    <div class="tools">
      <button type="button" onclick={() => onfile("Store")}>{say("manager.storeFiles")}</button>
      <button type="button" onclick={() => onfile("Rename")}>{say("manager.renameFiles")}</button>
    </div>
  {/if}

  <section class="formatted">
    <h3>
      <label for="style">{say("manager.style")}</label>
      <select id="style" value={style} onchange={(event) => chooseStyle(event.currentTarget.value)}>
        {#each tools.options?.styles ?? [] as [name, shown] (name)}<option value={name}>{shown}</option>{/each}
      </select>
    </h3>
    <!-- The words are escaped by the Rust side (`decker_typeset::formatted`), which only puts <em> and the like. -->
    {#if formatted}<p>{@html formatted}</p>{:else if formatted === ""}<p class="hint">{say("manager.unformatted")}</p>{/if}
  </section>

  {#if entry.keywords.length > 0}
    <section>
      <h3>{say("manager.keywords")}</h3>
      <div class="tools">
        {#each entry.keywords as word (word)}<button type="button" class="chip" onclick={() => onkeyword(word)}>{word}</button>{/each}
      </div>
    </section>
  {/if}
  {#if abstract}
    <section>
      <h3>{say("manager.abstract")}</h3>
      <p class="abstract">{abstract}</p>
    </section>
  {/if}
  <section>
    <h3>{say("manager.details")}</h3>
    <dl>
      {#each fields as field (field.name)}
        <dt>{fieldLabel(field.name)}</dt>
        <dd>{field.raw && ABBREVIATED.includes(field.name) ? entry.container : field.value}</dd>
      {/each}
    </dl>
  </section>
</article>

<style>
  article,
  section {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  article {
    gap: var(--space-6);
    user-select: text;
  }
  .over {
    outline: 2px dashed var(--accent);
    outline-offset: 6px;
    border-radius: var(--radius);
  }
  h2 {
    font-size: 17px;
    line-height: 1.3;
  }
  .under {
    color: var(--ink-soft);
    margin-top: var(--space-2);
  }
  h3 {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    min-height: 24px;
    padding-bottom: 2px;
    border-bottom: 1px solid var(--line);
  }
  h3 .link {
    font-weight: 400;
  }
  h3 select {
    max-width: 220px;
    font-weight: 400;
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
  }
  .proposed {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--space-3) var(--space-3) var(--space-3) var(--space-5);
    border-radius: var(--radius);
    background: var(--accent-soft);
  }
  .missing {
    padding: var(--space-3) var(--space-5);
    border-radius: var(--radius);
    background: var(--warning-soft);
  }
  .formatted p,
  .abstract {
    line-height: 1.5;
    overflow-wrap: anywhere;
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--space-2) var(--space-5);
    margin: 0;
  }
  dt {
    color: var(--ink-soft);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
</style>
