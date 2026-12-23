<!--
  One entry, to read: how a citation style prints it, the person's summary, the abstract, its
  keywords and fields, and what can be done with it.
-->
<script lang="ts">
  import type { OpenLibrary } from "$ui/library/open.svelte";
  import { fieldLabel, kindLabel } from "$ui/parts/bibliography/works";
  import SummaryText from "$ui/parts/library/SummaryText.svelte";
  import type { LibraryProposal } from "$ui/wire/LibraryProposal";
  import type { Work } from "$ui/wire/Work";
  import { say } from "$ui/words/words";
  import SummaryEditor from "./SummaryEditor.svelte";
  import type { Tools } from "./tools";

  interface Props {
    library: OpenLibrary;
    tools: Tools;
    work: Work;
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
    oncomplete: () => void;
    onreview: (proposal: LibraryProposal) => void;
    onkeyword: (word: string) => void;
    /** Goes to another entry, cited in the summary. */
    ongo: (key: string) => void;
  }
  let { library, tools, work, proposals, writing, onwriting, oncite, onadd, onedit, onduplicate, ondelete, onattach, oncomplete, onreview, onkeyword, ongo }: Props = $props();

  /** What the fields list leaves out: it is shown in its own place, or is not for reading. */
  const ELSEWHERE = ["abstract", "keywords", "comment", "annotation", "annote", "review", "file"];

  /** The fields often written as an abbreviation the file defines (`@string`): its words are shown. */
  const ABBREVIATED = ["journal", "booktitle", "publisher"];

  let style = $state(localStorage.getItem("decker.style") ?? "apa");
  let formatted: string | null = $state(null);
  $effect(() => {
    void library.revision;
    const [key, wanted] = [work.key, style];
    let late = false;
    library.formatted(key, wanted).then(
      (html) => !late && (formatted = html),
      () => !late && (formatted = ""),
    );
    return () => (late = true);
  });

  const abstract = $derived(work.fields.find((field) => field.name === "abstract")?.value ?? "");
  const fields = $derived(work.fields.filter((field) => !ELSEWHERE.includes(field.name) && field.value.trim() !== ""));
  const identified = $derived(work.fields.some((field) => ["doi", "eprint", "url"].includes(field.name)));

  function chooseStyle(next: string): void {
    style = next;
    localStorage.setItem("decker.style", next);
  }

  async function saveSummary(text: string): Promise<void> {
    const done = await tools.run(async () => {
      await library.changeWorks({ type: "SetSummary", value: { key: work.key, text } });
    });
    if (done) onwriting(false);
  }
</script>

<article aria-label={work.key}>
  <header>
    <h2>{work.title || work.key}</h2>
    <p class="under"><code>{work.key}</code> · {kindLabel(work.kind)}</p>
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
    {#if work.attached.length > 0}
      <button type="button" onclick={() => void tools.run(() => library.openPaper(work.key))}>{say("manager.openPdf")}</button>
    {:else}
      <button type="button" onclick={onattach}>{say("manager.attachPdf")}</button>
    {/if}
    {#if identified}<button type="button" onclick={oncomplete}>{say("manager.complete")}</button>{/if}
    <button type="button" onclick={onduplicate}>{say("manager.duplicate")}</button>
    <button type="button" onclick={ondelete}>{say("manager.delete")}</button>
  </div>
  {#if work.missing.length > 0}
    <p class="missing">{say("manager.missing", { fields: work.missing.map(fieldLabel).join(", ") })}</p>
  {/if}

  <section aria-label={say("manager.summary")}>
    <h3>
      {say("manager.summary")}
      {#if !writing}<button type="button" class="link" onclick={() => onwriting(true)}>{say(work.summary ? "manager.editSummary" : "manager.writeSummary")}</button>{/if}
    </h3>
    {#if writing}
      {#key work.key}
        <SummaryEditor text={work.summary} draw={(symbols) => library.drawSymbols(symbols)} onsave={(text) => void saveSummary(text)} oncancel={() => onwriting(false)} />
      {/key}
    {:else if work.summary}
      <SummaryText text={work.summary} draw={(symbols) => library.drawSymbols(symbols)} oncite={ongo} />
    {:else}
      <p class="hint">{say("manager.noSummary")}</p>
    {/if}
  </section>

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

  {#if work.keywords.length > 0}
    <section>
      <h3>{say("manager.keywords")}</h3>
      <div class="tools">
        {#each work.keywords as word (word)}<button type="button" class="chip" onclick={() => onkeyword(word)}>{word}</button>{/each}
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
        <dd>{field.raw && ABBREVIATED.includes(field.name) ? work.container : field.value}</dd>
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
