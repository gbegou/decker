<!--
  The box "Export as PDF" of decker Write and decker Stage: the slides or the pages, the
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
  import type { SlidesPdf } from "../wire/SlidesPdf";
  import { say } from "../words/words";
  import { dialog } from "./dialog";
  import { newEdition } from "../document/editions.svelte";
  import { TAKEN } from "../slides/editions";
  import EditionField from "./EditionField.svelte";

  interface Props {
    subject: PdfSubject;
    /** Asks where and writes the file. `keep` puts the choices in the document: called once the file has a place. */
    onexport: (choices: PdfChoices, slides: SlidesPdf, keep: () => Promise<void>) => void;
    /** Closes the box. */
    onclose: () => void;
  }
  let { subject, onexport, onclose }: Props = $props();

  const SLIDES = [
    { value: "Handout", words: "pdf.handout", hint: "pdf.handoutHint" },
    { value: "Talk", words: "pdf.talk", hint: "pdf.talkHint" },
    { value: "Everything", words: "pdf.everything", hint: "pdf.everythingHint" },
    { value: "Notes", words: "pdf.notes", hint: "pdf.notesHint" },
  ] as const;

  /** The choices of the list; a handout on paper is the handout, with several slides on a page. */
  let of = $state<(typeof SLIDES)[number]["value"]>("Handout");
  /** How many slides of the handout are on a page: 1 is a page of the size of the slide. */
  let perPage = $state(1);
  let lines = $state(false);
  const slides: SlidesPdf = $derived(of === "Handout" && perPage > 1 ? { Sheets: { per_page: perPage, lines } } : of);
  const slidesHint = $derived(SLIDES.find((one) => one.value === of)?.hint ?? "pdf.handoutHint");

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
  /** The edition of this file, `null` for the first. The document does not keep it: the next copy may be another. */
  let edition: string | null = $state(null);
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
    if (said.slides && typeof said.slides === "object") ({ per_page: perPage, lines } = said.slides.Sheets);
    else if (said.slides) of = said.slides;
    kept = said;
    // The fields can be reached from now on: the first one takes the keyboard.
    await tick();
    body?.querySelector<HTMLElement>("select, input")?.focus();
  });

  const chosen = $derived(Pdf.standardOf(standard));
  const some = $derived(alone || pages.trim() !== "");
  const needed = $derived(Pdf.needsTags(standard));
  const readable = $derived(alone || Pdf.readsAsPages(pages));
  const choices: PdfChoices = $derived({
    standard,
    tagged: tagged || needed,
    pages: alone ? "" : pages.trim(),
    chapter: alone ? (subject.chapter ?? null) : null,
    // A Typst project says its metadata itself, unless the file is to have none.
    metadata: kept?.meta || file.anonymous ? $state.snapshot(file) : null,
    hide_authors: hidden,
    edition,
    values,
  });

  /** The file of the values of the edition chosen. */
  const usualValues = $derived.by(() => {
    const chosen = followed?.editions.find((one) => one.id === edition) ?? followed?.editions[0];
    return chosen?.values || (followed?.value_files[0] ?? "");
  });

  /** The editions of a presentation that has some of its own; the talk and the handout are in the list of slides. */
  const slideEditions = $derived.by(() => {
    const editions = subject.hasSlides ? (followed?.editions ?? []) : [];
    const hasOwn = editions.length > TAKEN.length + 1;
    return hasOwn ? [{ ...newEdition(""), name: say("edition.asChosen") }, ...editions] : [];
  });

  // The answers can come out of order: only that to the last question counts.
  let asked = 0;
  $effect(() => {
    if (!kept) return;
    const question = (asked += 1);
    void subject.check(choices).then((answer) => {
      if (question === asked) checked = answer;
    });
  });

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
        if (kept && readable) onexport(choices, slides, keep);
      }}
    >
      <div class="body" inert={!kept} bind:this={body}>
        {#if kept?.changes}<p class="hint" role="note" data-pdf-changes>{say("pdf.changes", { count: kept.changes })}</p>{/if}
        {#if subject.hasSlides}
          <label class="row">
            <span>{say("pdf.slides")}</span>
            <select bind:value={of} data-field="slides" aria-describedby="pdf-slides">
              {#each SLIDES as one}<option value={one.value}>{say(one.words)}</option>{/each}
            </select>
          </label>
          {@render hint("pdf-slides", say(perPage > 1 && of === "Handout" ? "pdf.paperHint" : slidesHint))}
          {#if slideEditions.length > 0}<EditionField editions={slideEditions} slides bind:chosen={() => edition, (id) => ([edition, values] = [id, null])} />{/if}
          {@render valueFiles()}
          {#if of === "Handout"}
            <label class="row">
              <span>{say("pdf.perPage")}</span>
              <select bind:value={perPage} data-field="per-page">
                {#each [1, 2, 4, 6] as count}<option value={count}>{count}</option>{/each}
              </select>
            </label>
            {#if perPage > 1}
              <label class="check">
                <input type="checkbox" bind:checked={lines} />
                <span>{say("pdf.lines")}</span>
              </label>
            {/if}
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
          {#if followed}
            <!-- Another edition has its own values again. -->
            <EditionField editions={followed.editions} bind:chosen={() => edition, (id) => ([edition, values] = [id, null])} />
          {/if}
          {@render valueFiles()}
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
                    <button type="button" class="link" onclick={() => go(problem)}>{problem.message}</button>
                  {:else}
                    {problem.message}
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
        <button type="submit" class="main" disabled={!kept || !readable}>{say("pdf.export")}</button>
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
