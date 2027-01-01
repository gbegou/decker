<!--
  The box "Export as PDF" of decker Write and decker Stage: the edition, the pages, the
  standard, the tags, and the metadata, each with what it does.

  Nothing changes while the choices are made: the session is only asked what the file would be
  (its metadata, what the standard finds wrong). They go into the document when the person
  exports, as one edit for each thing changed. Escape leaves everything as it was.
-->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { languageName } from "../document/languages";
  import * as Pdf from "../document/pdf";
  import type { PdfChecked, PdfKept, PdfSubject } from "../document/pdf";
  import Icon from "../icons/Icon.svelte";
  import type { Diagnostic } from "../wire/Diagnostic";
  import type { FileMetadata } from "../wire/FileMetadata";
  import type { PdfChoices } from "../wire/PdfChoices";
  import type { SlidesPages } from "../wire/SlidesPages";
  import { say, told } from "../words/words";
  import { dialog } from "./dialog";
  import { copyNames, type EditionCopy } from "../document/editions.svelte";
  import { usualEdition } from "../slides/editions";
  import EditionField from "./EditionField.svelte";

  interface Props {
    subject: PdfSubject;
    /** Asks where and writes the file. `keep` puts the choices in the document: called once the file has a place. */
    onexport: (choices: PdfChoices, pages: SlidesPages, keep: () => Promise<void>) => void;
    /** The same, with a file for each of these editions under the name asked for. */
    oneach: (copies: EditionCopy[], choices: PdfChoices, pages: SlidesPages, keep: () => Promise<void>) => void;
    /** Closes the box. */
    onclose: () => void;
  }
  let { subject, onexport, oneach, onclose }: Props = $props();

  const PAGES = ["Slides", "Clicks", "Sheets", "Notes"] as const;

  /** What a page of the slides is. */
  let kind = $state<(typeof PAGES)[number]>("Slides");
  let perPage = $state(2);
  let lines = $state(false);
  const slides: SlidesPages = $derived(kind === "Sheets" ? { Sheets: { per_page: perPage, lines } } : kind);

  /** The part with the fields. */
  let body: HTMLElement | undefined = $state();
  /** What the document says; `null` until it has answered. */
  let kept = $state.raw<PdfKept | null>(null);
  let standard = $state("");
  let tagged = $state(true);
  let pages = $state("");
  /** Whether only the pages of the chapter that is open are written. */
  // svelte-ignore state_referenced_locally
  let alone = $state(Boolean(subject.chapter));
  let file = $state<FileMetadata>({ ...Pdf.FOLLOWING });
  let hidden = $state(false);
  /** The edition of this file, `null` for the one used by itself. The document does not keep it: the next copy may be another. */
  let edition: string | null = $state(null);
  /** The ids of the editions to write a file each of, `null` when one is chosen. */
  let several = $state<string[] | null>(null);
  /** The file of values it prints, `null` for that of the edition; not kept either. */
  let values: string | null = $state(null);
  /** What the title block gives when no field has words of its own. */
  let followed = $state.raw<PdfChecked | null>(null);
  let checked = $state.raw<PdfChecked | null>(null);

  onMount(async () => {
    const said = await subject.kept();
    followed = await subject.check({ ...Pdf.AS_THE_DOCUMENT_SAYS, metadata: Pdf.FOLLOWING, hide_authors: false });
    standard = Pdf.standardOf(said.standard).value;
    if (said.meta) {
      file = structuredClone(said.meta.file);
      hidden = said.meta.hide_authors;
    }
    if (said.slides && typeof said.slides === "object") [kind, perPage, lines] = ["Sheets", said.slides.Sheets.per_page, said.slides.Sheets.lines];
    else if (said.slides) kind = said.slides;
    kept = said;
    // The fields can be reached from now on: the first one takes the keyboard.
    await tick();
    body?.querySelector<HTMLElement>("select, input")?.focus();
  });

  const chosen = $derived(Pdf.standardOf(standard));
  const some = $derived(alone || pages.trim() !== "");
  const needed = $derived(Pdf.needsTags(standard));
  const readable = $derived(alone || Pdf.readsAsPages(pages));
  const ready = $derived(readable && several?.length !== 0);
  const choices: PdfChoices = $derived({
    standard,
    tagged: tagged || needed,
    pages: alone ? "" : pages.trim(),
    chapter: alone ? (subject.chapter ?? null) : null,
    // A Typst project says its metadata itself, unless the file is to have none.
    metadata: kept?.meta || file.anonymous ? $state.snapshot(file) : null,
    hide_authors: hidden,
    // The check looks at this edition too.
    edition: subject.hasSlides ? (edition ?? usualEdition(slides)) : edition,
    values,
  });

  /** The file of the values of the edition chosen. */
  const usualValues = $derived.by(() => {
    const chosen = followed?.editions.find((one) => one.id === choices.edition) ?? followed?.editions[0];
    return chosen?.values || (followed?.value_files[0] ?? "");
  });

  // The answers can come out of order: only that to the last question counts.
  let asked = 0;
  $effect(() => {
    if (!kept) return;
    const question = (asked += 1);
    void checkAll().then((answer) => {
      if (question === asked) checked = answer;
    });
  });

  /** The choices for one of the editions chosen: each has the values that are its own. */
  const choicesFor = (id: string): PdfChoices => ({ ...choices, edition: id || null, values: null });

  /** What is wrong with the file, or with any of them when there are several, each problem once. */
  async function checkAll(): Promise<PdfChecked | null> {
    if (!several?.length) return subject.check(choices);
    const [first, ...others] = await Promise.all(several.map((id) => subject.check(choicesFor(id))));
    if (!first) return null;
    const problems = [first, ...others].flatMap((one) => one?.problems ?? []);
    return { ...first, problems: problems.filter((one, rank) => problems.findIndex((other) => other.message === one.message) === rank) };
  }

  /** What tells the files of the editions apart. */
  const copies = $derived(followed ? copyNames(followed.editions, followed.edition_names) : []);

  /** Has the file written, or the files. */
  function send(): void {
    if (!kept || !ready) return;
    const all = followed?.editions.map(({ id }, rank) => ({ id, name: copies[rank] ?? id })) ?? [];
    if (several) oneach(all.filter(({ id }) => several?.includes(id)), choices, slides, keep);
    else onexport(choices, slides, keep);
  }

  /** What the authors are when none are given: nobody, when the pages hide them. */
  const authors = $derived(hidden ? [] : (followed?.written.authors ?? []));
  const written = $derived(checked?.written);

  /** Has a field follow the title block again. Its button goes away: the field takes the keyboard. */
  function goBack(button: HTMLElement, back: () => void): void {
    button.parentElement?.querySelector("input")?.focus();
    back();
  }

  /** Shows the place of a problem in the document, without the box in front of it. */
  function go(problem: Diagnostic): void {
    const show = subject.reach(problem);
    onclose();
    show?.();
  }

  /** Puts the choices in the document. */
  async function keep(): Promise<void> {
    if (!kept) return;
    const meta = kept.meta && { ...kept.meta, file: $state.snapshot(file), hide_authors: hidden };
    await subject.keep({ standard, meta, slides: kept.slides && slides }, { ...kept, standard: Pdf.standardOf(kept.standard).value });
  }

  /** Today, for the field of the date when a date of one's own is first chosen. */
  const today = () => new Date().toLocaleDateString("sv");
</script>

{#snippet follow(own: boolean, back: () => void)}
  {#if own && !file.anonymous}
    <button type="button" class="quiet icon" data-tip={say("pdf.follow")} aria-label={say("pdf.follow")} onclick={(event) => goBack(event.currentTarget, back)}>
      <Icon name="undo" size={14} />
    </button>
  {/if}
{/snippet}

{#snippet valueFiles()}
  {#if followed && followed.value_files.length > 1}
    <label class="row">
      <span>{say("pdf.values")}</span>
      <select value={values ?? usualValues} onchange={(event) => (values = event.currentTarget.value)} data-field="values" aria-describedby="pdf-values">
        {#each followed.value_files as name}<option value={name}>{name}</option>{/each}
      </select>
    </label>
    {@render hint("pdf-values", say("pdf.valuesHint"))}
  {/if}
{/snippet}

<!-- Another edition has its own values again. -->
{#snippet editionField()}
  {#if followed}
    <EditionField
      editions={followed.editions}
      {copies}
      slides={subject.hasSlides}
      bind:several
      bind:chosen={() => choices.edition, (id) => ([edition, values] = [id, null])}
    />
  {/if}
  {#if !several}{@render valueFiles()}{/if}
{/snippet}

{#snippet hint(id: string, words: string)}
  <p class="hint" {id}>{words}</p>
{/snippet}

<!-- A click beside the box closes it, as Escape does: nothing was changed yet. -->
<div class="veil" role="presentation" onclick={(event) => event.target === event.currentTarget && onclose()}>
  <div class="dialog box" role="dialog" tabindex="-1" aria-label={say("pdf.title")} data-pdf-dialog use:dialog={onclose}>
    <h2>{say("pdf.title")}</h2>
    <form
      onsubmit={(event) => {
        event.preventDefault();
        send();
      }}
    >
      <div class="body" inert={!kept} bind:this={body}>
        {#if kept?.changes}<p class="hint" role="note" data-pdf-changes>{say("pdf.changes", { count: kept.changes })}</p>{/if}
        {#if subject.hasSlides}
          {@render editionField()}
          <label class="row">
            <span>{say("pdf.pagesOfSlides")}</span>
            <select bind:value={kind} data-field="slide-pages" aria-describedby="pdf-slides">
              {#each PAGES as one}<option value={one}>{say(`pdf.${one}`)}</option>{/each}
            </select>
          </label>
          {@render hint("pdf-slides", say(`pdf.${kind}Hint`))}
          {#if kind === "Sheets"}
            <label class="row">
              <span>{say("pdf.perPage")}</span>
              <select bind:value={perPage} data-field="per-page">
                {#each [2, 4, 6] as count}<option value={count}>{count}</option>{/each}
              </select>
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={lines} />
              <span>{say("pdf.lines")}</span>
            </label>
          {/if}
        {:else}
          {#if subject.chapter}
            <label class="row">
              <span>{say("pdf.part")}</span>
              <select data-field="part" value={alone ? "chapter" : "whole"} onchange={(event) => (alone = event.currentTarget.value === "chapter")} aria-describedby="pdf-part">
                <option value="chapter">{say("pdf.chapter")}</option>
                <option value="whole">{say("pdf.whole")}</option>
              </select>
            </label>
            {@render hint("pdf-part", say(alone ? "pdf.chapterHint" : "pdf.wholeHint"))}
          {/if}
          {@render editionField()}
          {#if !alone}
            <label class="row">
              <span>{say("pdf.pages")}</span>
              <input bind:value={pages} placeholder={say("pdf.pagesHint")} aria-invalid={!readable} aria-describedby="pdf-pages" autocomplete="off" />
            </label>
          {/if}
        {/if}
        {#if !readable}<p class="failure" id="pdf-pages" role="alert">{say("pdf.pagesWrong")}</p>{/if}

        <label class="row">
          <span>{say("pdf.standard")}</span>
          <select bind:value={standard} aria-describedby="pdf-standard">
            {#each Pdf.STANDARDS as one}<option value={one.value}>{one.words && say(one.words)}</option>{/each}
            <optgroup label={say("pdf.otherLevels")}>
              {#each Pdf.LEVELS as level}<option value={level}>{Pdf.levelName(level)}</option>{/each}
              <!-- One written by hand in the file. -->
              {#if chosen.words === null && !Pdf.LEVELS.includes(standard)}<option value={standard}>{standard}</option>{/if}
            </optgroup>
          </select>
        </label>
        {@render hint("pdf-standard", say(chosen.hint))}
        {#if checked && checked.problems.length > 0}
          <div class="problems" role="status">
            <p>{say("pdf.problems")}</p>
            <ul>
              {#each checked.problems as problem}
                <li>
                  {#if subject.reach(problem)}
                    <button type="button" class="link" onclick={() => go(problem)}>{told(problem.message)}</button>
                  {:else}
                    {told(problem.message)}
                  {/if}
                </li>
              {/each}
            </ul>
          </div>
        {/if}

        <label class="check">
          <input
            type="checkbox"
            checked={!some && (tagged || needed)}
            disabled={some || needed}
            onchange={(event) => (tagged = event.currentTarget.checked)}
            aria-describedby="pdf-tags"
          />
          <span>{say("pdf.tags")}</span>
        </label>
        {@render hint("pdf-tags", say(some ? "pdf.tagsPages" : needed ? "pdf.tagsNeeded" : "pdf.tagsHint"))}
        {@render hint("pdf-always", say("pdf.always"))}

        <fieldset>
          <legend>{say("pdf.metadata")}</legend>
          {@render hint("pdf-metadata", say(kept && !kept.meta ? "pdf.projectHint" : subject.chapter ? "pdf.metadataChapterHint" : "pdf.metadataHint"))}
          <label class="check">
            <input type="checkbox" bind:checked={file.anonymous} aria-describedby="pdf-anonymous" />
            <span>{say("pdf.anonymous")}</span>
          </label>
          {@render hint("pdf-anonymous", say("pdf.anonymousHint"))}
          {#if kept?.meta}
            {#if !subject.hasSlides}
              <label class="check">
                <input type="checkbox" bind:checked={hidden} aria-describedby="pdf-hide" />
                <span>{say("pdf.hideAuthors")}</span>
              </label>
              {@render hint("pdf-hide", say("pdf.hideAuthorsHint"))}
            {/if}
            <!-- What will be written: words of its own, or those of the title block. -->
            <label class="row">
              <span>{say("pdf.documentTitle")}</span>
              <input
                class:followed={file.title === null}
                value={written?.title ?? ""}
                placeholder={say("pdf.none")}
                disabled={file.anonymous}
                autocomplete="off"
                onchange={(event) => (file.title = Pdf.asked(event.currentTarget.value.trim(), followed?.written.title ?? ""))}
              />
              {@render follow(file.title !== null, () => (file.title = null))}
            </label>
            <label class="row">
              <span>{say("pdf.authors")}</span>
              <input
                class:followed={file.authors === null}
                value={(written?.authors ?? []).join(", ")}
                placeholder={say("pdf.noneList")}
                disabled={file.anonymous}
                autocomplete="off"
                onchange={(event) => (file.authors = Pdf.asked(Pdf.listOf(event.currentTarget.value), authors))}
              />
              {@render follow(file.authors !== null, () => (file.authors = null))}
            </label>
            <label class="row">
              <span>{say("pdf.subject")}</span>
              <input
                value={written?.subject ?? ""}
                placeholder={say("pdf.none")}
                disabled={file.anonymous}
                autocomplete="off"
                onchange={(event) => (file.subject = event.currentTarget.value.trim())}
              />
            </label>
            <label class="row">
              <span>{say("pdf.keywords")}</span>
              <input
                class:followed={file.keywords === null}
                value={(written?.keywords ?? []).join(", ")}
                placeholder={say("pdf.noneList")}
                disabled={file.anonymous}
                autocomplete="off"
                onchange={(event) => (file.keywords = Pdf.asked(Pdf.listOf(event.currentTarget.value), followed?.written.keywords ?? []))}
              />
              {@render follow(file.keywords !== null, () => (file.keywords = null))}
            </label>
            <div class="row">
              <label for="pdf-date">{say("pdf.date")}</label>
              <select
                id="pdf-date"
                disabled={file.anonymous}
                value={file.anonymous ? "none" : /^\d/.test(file.date) ? "other" : file.date}
                onchange={(event) => {
                  const value = event.currentTarget.value;
                  file.date = value === "other" ? today() : value;
                }}
              >
                <option value="automatic">{say("pdf.dateAutomatic")}</option>
                <option value="none">{say("pdf.dateNone")}</option>
                <option value="other">{say("pdf.dateOther")}</option>
              </select>
              {#if /^\d/.test(file.date) && !file.anonymous}
                <input
                  type="date"
                  aria-label={say("pdf.dateOther")}
                  value={file.date}
                  onchange={(event) => {
                    if (event.currentTarget.value) file.date = event.currentTarget.value;
                  }}
                />
              {/if}
            </div>
            {#if file.anonymous && standard.startsWith("a-")}{@render hint("pdf-neutral", say("pdf.dateNeutral"))}{/if}
            <div class="row">
              <span>{say("pdf.language")}</span>
              <span>{languageName(kept.meta.language || "en")}</span>
            </div>
            {@render hint("pdf-language", say("pdf.languageHint"))}
          {/if}
        </fieldset>
      </div>
      <div class="actions">
        <button type="button" onclick={onclose}>{say("pdf.cancel")}</button>
        <button type="submit" class="main" disabled={!kept || !ready}>{say("pdf.export")}</button>
      </div>
    </form>
  </div>
</div>

<style>
  .veil {
    padding-top: 6vh;
  }
  .box {
    display: flex;
    flex-direction: column;
    width: 520px;
    max-height: 86vh;
    outline: none;
  }
  h2 {
    padding: var(--space-6) var(--space-6) var(--space-3);
  }
  form {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    /* The room at the top is for the ring around the field that has the keyboard. */
    padding: var(--space-2) var(--space-6) var(--space-6);
    overflow: auto;
  }
  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding-top: var(--space-5);
    border-top: 1px solid var(--line);
  }
  legend {
    float: left;
    margin: 0;
  }
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }
  .row > :first-child {
    flex: none;
    width: 104px;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .row > :global(input:not([type="date"])),
  .row > select {
    flex: 1;
  }
  .check {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  /* Words that come from the title block, and change with it. */
  .followed {
    color: var(--ink-soft);
  }
  /* A hint belongs to what is above it. */
  .hint {
    margin: calc(-1 * var(--space-2)) 0 var(--space-2);
  }
  .problems {
    padding: var(--space-4) var(--space-5);
    border-left: 3px solid var(--warning);
    background: var(--warning-soft);
    font-size: var(--text-small);
  }
  ul {
    margin: var(--space-2) 0 0;
    padding-left: var(--space-6);
    max-height: 120px;
    overflow: auto;
  }
  .problems button {
    text-align: left;
    white-space: normal;
    font-size: inherit;
  }
  .actions {
    padding: var(--space-5) var(--space-6);
    border-top: 1px solid var(--line);
  }
</style>
