<!--
  The panel of the document as a whole: its title block (title, authors, abstract,
  language) and its layout (the page, the text, the numbering).

  The fields of the layout are drawn from a description (document/fields.ts). The
  title and the abstract are texts of the document: they are edited here only while
  they are plain characters; with a formula or italics in them, they are edited in
  the source.
-->
<script lang="ts">
  import { keptFields, provideUnsent } from "../document/kept.svelte";
  import { tick } from "svelte";
  import { LAYOUT, PAPERS, paperOf, withChapterSize } from "../document/fields";
  import { institutionsOf, setInstitutions } from "../document/authors";
  import { COMMON, isTag, languageName } from "../document/languages";
  import type { OpenDocument } from "../document/open.svelte";
  import { plainOf, textOf } from "../document/plain";
  import type { Author } from "../wire/Author";
  import type { Layout } from "../wire/Layout";
  import type { Metadata } from "../wire/Metadata";
  import type { TitlePart } from "../wire/TitlePart";
  import type { Words } from "../words/en";
  import { say } from "../words/words";
  import WrappedField from "./WrappedField.svelte";
  import Fields from "./inspect/Fields.svelte";
  import Icon from "../icons/Icon.svelte";

  interface Props {
    document: OpenDocument;
  }
  let { document }: Props = $props();
  provideUnsent(() => document.unsent);
  const kept = keptFields();

  /** The title block and the layout, as the session last gave them. */
  let meta: Metadata | null = $state(null);
  let layout: Layout | null = $state(null);
  /** The layouts a document can start from. They do not change: asked once. */
  let bases: Layout[] = $state([]);

  /** How many changes were made in this panel. */
  let changes = 0;

  // Asked again after every change of the document, and when one is refused: the fields then show
  // again what there is.
  $effect(() => {
    void document.revision;
    void document.refused;
    const asked = changes;
    void document.whole().then((whole) => {
      // An answer that was asked for before the last change made here shows the
      // document as it was before it: it is dropped, and the answer to the question
      // that follows the change is awaited. Without this, a field being typed in
      // could be taken away for a moment.
      if (asked !== changes) return;
      meta = whole?.meta ?? null;
      layout = whole?.layout ?? null;
    });
  });
  $effect(() => {
    void document.bases().then((found) => (bases = found));
  });

  /** The value of the choice "Other…", which shows a field for a tag typed by hand. */
  const OTHER = "other";

  /** Whether the person asked to type a language tag that is not in the list. */
  let otherTag = $state(false);

  /** Whether the list has a language: its field is then empty, for another. */
  const isCommon = (tag: string | undefined): boolean => COMMON.some((entry) => entry.tag === (tag || "en"));

  /** Sets the language of the document; an empty tag is not taken. */
  function setLanguage(tag: string): void {
    if (tag.trim() === "") return;
    changeMeta((copy) => (copy.language = tag.trim()));
  }

  /** Changes the title block: `change` gets a copy to modify. */
  function changeMeta(change: (copy: Metadata) => void): void {
    if (!meta) return;
    const copy = structuredClone($state.snapshot(meta)) as Metadata;
    change(copy);
    // Shown at once, without waiting for the session to say so: a second change made
    // right after the first must start from it, not from the title block as it was.
    meta = copy;
    changes += 1;
    document.run({ type: "SetMetadata", value: copy });
  }

  function changeAuthor(rank: number, change: (author: Author) => void): void {
    changeMeta((copy) => {
      const author = copy.authors[rank];
      if (author) change(author);
    });
  }

  function setLayout(changed: Layout): void {
    // Shown at once, for the same reason as the title block.
    layout = changed;
    changes += 1;
    document.run({ type: "SetLayout", value: changed });
  }

  /** Takes an author away. When there was something about them, a line says what is gone and how to get it back. */
  function removeAuthor(rank: number): void {
    const author = meta?.authors[rank];
    if (!meta || !author) return;
    const who = author.name || author.email || institutionsOf(meta, rank);
    changeMeta((copy) => {
      // Without their institutions first, so that those only they had go too.
      setInstitutions(copy, rank, "");
      copy.authors.splice(rank, 1);
    });
    if (who) document.told = say("whole.authorRemoved", { who });
  }

  let panel: HTMLElement | undefined = $state();

  /** Adds an author and gives the keyboard to the field of the name: that is what comes next. */
  async function addAuthor(): Promise<void> {
    const names = () => [...(panel?.querySelectorAll<HTMLInputElement>("[data-author-name]") ?? [])];
    // An author without a name yet is the one to fill in: another would print as a lone comma.
    const nameless = meta?.authors.findIndex((author) => author.name === "") ?? -1;
    if (nameless < 0) {
      changeMeta((copy) => copy.authors.push({ name: "", affiliations: [], email: "", orcid: "", corresponding: false }));
      await tick();
    }
    names().at(nameless)?.focus();
  }

  /** The part of the title block whose field is to have the keyboard, until the fields are there. */
  let wanted: TitlePart | null = $state(null);

  /** Gives the keyboard to the field of a part of the title block. */
  export function write(part: TitlePart): void {
    wanted = part;
  }

  $effect(() => {
    if (!wanted || !meta || !panel) return;
    const part = wanted;
    wanted = null;
    // The fields are drawn after this: `tick` waits for them.
    void tick().then(() => {
      const field = panel?.querySelector<HTMLElement>(`[data-title-part=${part}]`);
      field?.focus();
      field?.scrollIntoView({ block: "center" });
    });
  });

  /** A list written in a field, one item after each comma. */
  const listOf = (typed: string): string[] =>
    typed
      .split(",")
      .map((item) => item.trim())
      .filter((item) => item !== "");
</script>

<section bind:this={panel} class="pane whole" aria-label={say("whole.title")}>
  <h2>{say("whole.title")}</h2>
  {#if meta && layout}
    {@const title = plainOf(meta.title)}
    {@const summary = plainOf(meta.summary)}
    <label>
      <span>{say("whole.documentTitle")}</span>
      {#if title === null}
        <em data-title-part="Title" tabindex="-1">{say("whole.inSource")}</em>
      {:else}
        <WrappedField
          long={title}
          data-title-part="Title"
          {@attach kept(() => title, (typed) => changeMeta((copy) => (copy.title = textOf(typed.replace(/\s*\n\s*/g, " ")))))}
        />
      {/if}
    </label>

    <fieldset>
      <legend>{say("whole.authors")}</legend>
      {#each meta.authors as author, rank}
        <div class="author" role="group" aria-label={author.name || say("whole.authorName")}>
          <input
            data-author-name
            data-title-part="Authors"
            aria-label={say("whole.authorName")}
            placeholder={say("whole.authorName")}
            autocomplete="off"
            {@attach kept(() => author.name, (typed) => changeAuthor(rank, (changed) => (changed.name = typed.trim())))}
          />
          <input
            aria-label={say("whole.authorEmail")}
            placeholder={say("whole.authorEmail")}
            autocomplete="off"
            spellcheck="false"
            {@attach kept(() => author.email, (typed) => changeAuthor(rank, (changed) => (changed.email = typed.trim())))}
          />
          <WrappedField
            long={institutionsOf(meta, rank)}
            aria-label={say("whole.institutions")}
            placeholder={say("whole.institutionsHint")}
            autocomplete="off"
            {@attach kept(() => (meta ? institutionsOf(meta, rank) : ""), (typed) => changeMeta((copy) => setInstitutions(copy, rank, typed)))}
          />
          <!-- Beside the name, and after the fields: Tab goes from the name to the address. -->
          <button
            type="button"
            class="quiet icon"
            data-removes
            data-tip={say("whole.removeAuthor")}
            aria-label={say("whole.removeAuthor")}
            onclick={() => removeAuthor(rank)}><Icon name="close" size={14} /></button
          >
        </div>
      {/each}
      <button
        type="button"
        class="add"
        data-title-part="Authors"
        onclick={() => void addAuthor()}
      >
        {say("whole.addAuthor")}
      </button>
    </fieldset>

    <label>
      <span>{say("whole.summary")}</span>
      {#if summary === null}
        <em data-title-part="Summary" tabindex="-1">{say("whole.inSource")}</em>
      {:else}
        <textarea
          rows="5"
          data-title-part="Summary"
          {@attach kept(() => summary, (typed) => changeMeta((copy) => (copy.summary = textOf(typed.trim()))))}
        ></textarea>
      {/if}
    </label>
    <label>
      <span>{say("whole.keywords")}</span>
      <WrappedField
        long={meta.keywords.join(", ")}
        data-title-part="Keywords"
        placeholder={say("whole.keywordsHint")}
        {@attach kept(() => meta?.keywords.join(", "), (typed) => changeMeta((copy) => (copy.keywords = listOf(typed))))}
      />
    </label>
    <label>
      <span>{say("whole.date")}</span>
      <input {@attach kept(() => meta?.date, (typed) => changeMeta((copy) => (copy.date = typed.trim())))} />
    </label>
    <label>
      <span>{say("whole.language")}</span>
      <!-- The language with its region: the dictionary, the hyphenation and the quotes follow it. -->
      <select
        value={otherTag ? OTHER : meta.language || "en"}
        onchange={(event) => {
          const chosen = event.currentTarget.value;
          otherTag = chosen === OTHER;
          if (!otherTag) setLanguage(chosen);
        }}
      >
        {#if !isCommon(meta.language)}
          <!-- The tag the document has already, when it is not one of the usual ones. -->
          <option value={meta.language || "en"}>{languageName(meta.language || "en")}</option>
        {/if}
        {#each COMMON as entry}
          <option value={entry.tag}>{say(entry.words)}</option>
        {/each}
        <option value={OTHER}>{say("language.other")}</option>
      </select>
    </label>
    {#if otherTag}
      <input
        aria-label={say("language.other")}
        placeholder={say("language.otherHint")}
        {@attach kept(() => (isCommon(meta?.language) ? "" : meta?.language), (typed) => {
          if (!isTag(typed)) return false;
          setLanguage(typed);
        })}
      />
    {/if}

    <h2>{say("layout.title")}</h2>
    <label>
      <span>{say("layout.base")}</span>
      <!-- Starting from another layout replaces every option by those of that layout. -->
      <select
        value={layout.base}
        onchange={(event) => {
          const chosen = bases.find((base) => base.base === event.currentTarget.value);
          if (chosen) setLayout(chosen);
        }}
      >
        {#each bases as base}
          <option value={base.base}>{base.base}</option>
        {/each}
      </select>
    </label>
    <label>
      <span>{say("layout.paper")}</span>
      <select
        value={String(paperOf(layout) ?? "other")}
        onchange={(event) => {
          const paper = PAPERS[Number(event.currentTarget.value)];
          if (paper && layout) {
            setLayout({ ...layout, page: { ...layout.page, width: paper.width, height: paper.height } });
          }
        }}
      >
        {#each PAPERS as paper, rank}
          <option value={String(rank)}>{say(paper.words)}</option>
        {/each}
        {#if paperOf(layout) === null}
          <option value="other">{layout.page.width} × {layout.page.height}</option>
        {/if}
      </select>
    </label>
    <Fields of={$state.snapshot(layout) as Layout} groups={LAYOUT} onchange={(changed) => layout && setLayout(withChapterSize(layout, changed))} />
  {/if}
</section>

<style>
  .whole {
    gap: 10px;
    padding: 0 12px 16px;
    overflow: auto;
  }
  h2:first-child {
    position: sticky;
    top: 0;
    z-index: 1;
    background: var(--panel);
  }
  h2:not(:first-child) {
    margin-top: 8px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  label > span {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  em {
    color: var(--ink-soft);
  }
  fieldset {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .author {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 4px;
  }
  .author > :global(:not([data-author-name], button)) {
    grid-column: 1 / -1;
  }
  .author button {
    grid-area: 1 / 2;
  }
  .author + .author {
    margin-top: 6px;
  }
  button.add {
    align-self: flex-start;
  }
  h2 {
    padding: 9px 0 1px;
  }
  legend {
    color: var(--ink-soft);
    font-weight: 400;
  }
</style>
