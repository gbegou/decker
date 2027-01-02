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
  import { onDestroy, tick } from "svelte";
  import { captionGroups, changedKinds, withKind, withoutKind } from "../document/captionFields";
  import { LAYOUT, PAPERS, paperOf, withChapterSize } from "../document/fields";
  import { openGroups, setGroup } from "../document/folds";
  import { KINDS, OWN_FIELDS, whereIs } from "../document/settings";
  import { institutionsOf, setInstitutions } from "../document/authors";
  import { tagsAmong } from "../document/editions.svelte";
  import type { OpenDocument } from "../document/open.svelte";
  import { plainOf, textOf } from "../document/plain";
  import type { Author } from "../wire/Author";
  import type { KindSample } from "../wire/KindSample";
  import type { Layout } from "../wire/Layout";
  import type { Metadata } from "../wire/Metadata";
  import type { TagSettings } from "../wire/TagSettings";
  import type { TitlePart } from "../wire/TitlePart";
  import type { Words } from "../words/en";
  import { known, say } from "../words/words";
  import LanguageSelect from "./LanguageSelect.svelte";
  import WrappedField from "./WrappedField.svelte";
  import Editions from "./inspect/Editions.svelte";
  import Tags from "./inspect/Tags.svelte";
  import Fields from "./inspect/Fields.svelte";
  import KindExamples from "./inspect/KindExamples.svelte";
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
  /** Whether the document has answer spaces. */
  let hasAnswers = $state(false);
  /** The points each edition prints, added up, by its id. */
  /** The tags there are, on the blocks and in the editions. */
  let tags = $state.raw<string[]>([]);
  let points = $state.raw<Partial<Record<string, number>>>({});
  /** The layouts a document can start from. They do not change: asked once. */
  let bases: Layout[] = $state([]);

  /** What the captions and the references of each kind look like. */
  let samples = $state.raw<KindSample[]>([]);
  /** Whether the session has given them: they come after the layout, and the fields of a kind are drawn from them. */
  let hasSamples = $state(false);
  /** The kind whose captions and references have fields; `null` for those of the whole document. */
  let kind: string | null = $state(null);
  /** Its example; `null` when an undone change took the last block of a kind of the author's own. */
  const sample = $derived(samples.find((one) => one.key === kind) ?? null);
  const groups = $derived.by(() => {
    const own = captionGroups(sample?.key ?? null, sample?.has);
    return LAYOUT.map((group) => own.find((one) => one.title === group.title) ?? group);
  });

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
    void document.kindSamples().then((found) => {
      samples = found;
      hasSamples = true;
    });
    // An answer booklet is offered for a document with answer spaces.
    void document.editionsAndPoints().then((offered) => {
      hasAnswers = offered.editions.some((edition) => edition.exam.answers !== "space");
      points = offered.points;
      tags = tagsAmong(offered.editions);
    });
  });
  $effect(() => {
    void document.bases().then((found) => (bases = found));
  });
  $effect(() => document.offerComputerFonts());

  /** Sets the language of the document; an empty tag is not taken. */
  function setLanguage(tag: string): void {
    if (tag.trim() === "") return;
    changeMeta((copy) => (copy.language = tag.trim()));
  }

  /** Says how a tag is numbered. Settings that say nothing are taken away. */
  function setTag(settings: TagSettings): void {
    changeMeta((copy) => {
      const said = settings.letter !== "" || settings.with_the_rest || settings.unread !== undefined;
      const others = copy.tags.filter((one) => one.tag !== settings.tag);
      copy.tags = said ? [...others, settings] : others;
    });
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

  /** The field that is to have the keyboard, until the fields are there, and what to do when it has it. */
  let wanted: { name: string; done: () => void } | null = $state.raw(null);

  /**
   * Gives the keyboard to a field: that of a part of the title block, or of the layout by its path, whose group
   * unfolds. Settles when it has it, however late the field shows, or when there is no such field.
   */
  export function write(name: TitlePart | string): Promise<void> {
    wanted?.done();
    return new Promise((done) => (wanted = { name, done }));
  }

  // What is typed meanwhile waits for it: a panel that closes before lets it go.
  onDestroy(() => wanted?.done());

  $effect(() => {
    if (!wanted || !meta || !layout || !panel) return;
    const { name, done } = wanted;
    // What is about one kind shows with the examples: this runs again when they come.
    if (kindOnly(name) && !hasSamples) return;
    wanted = null;
    const group = LAYOUT.find((group) => group.fields.some((field) => field.path === name));
    const place = whereIs(name);
    if (place.group) fold(place.group, true);
    // The fields found by their names are those of the whole document, but for what only a kind has.
    if (place.group) kind = place.kind;
    // The fields are drawn after this: `tick` waits for them.
    void tick().then(() => {
      // One that does nothing now is not there ("Left" on one side of the sheet): what it needs is.
      const needed = group?.fields.find((field) => field.path === name)?.needs;
      const field = [name, needed].map((one) => panel?.querySelector<HTMLElement>(`[data-title-part="${one}"], [data-field="${one}"] button.add, [data-field="${one}"]`)).find(Boolean);
      field?.focus();
      field?.scrollIntoView({ block: "center" });
      done();
    });
  });

  /** Whether a field shows only when there are examples: the list of kinds, and what one of them has. */
  const kindOnly = (name: string): boolean => name === KINDS || whereIs(name).kind !== null;

  /** The groups of the layout that are open. */
  let open = $state.raw(openGroups(localStorage));

  /** Opens or folds a group. */
  function fold(title: string, unfolded: boolean): void {
    open = setGroup(localStorage, title, unfolded);
  }

  /** A list written in a field, one item after each comma. */
  const listOf = (typed: string): string[] =>
    typed
      .split(",")
      .map((item) => item.trim())
      .filter((item) => item !== "");

  /** The name of a template in the language of the person; those of journals are names. */
  const templateName = (base: string): string => {
    const name = `template.${base}`;
    return known(name) ? say(name) : base;
  };
</script>

{#snippet aboutKind(title: string)}
  {#if layout && samples.length > 0 && (title === "layout.captions" || title === "layout.references")}
    <KindExamples
      {samples}
      kind={sample?.key ?? null}
      changed={changedKinds(layout)}
      of={title === "layout.captions" ? "captions" : "references"}
      onchoose={(chosen) => (kind = chosen)}
    />
  {/if}
{/snippet}

<section bind:this={panel} class="pane whole" aria-label={say("whole.title")}>
  <h2>{say("whole.title")}</h2>
  {#if meta && layout}
    {@const title = plainOf(meta.title)}
    {@const summary = plainOf(meta.summary)}
    <label>
      <span>{say(OWN_FIELDS.Title)}</span>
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
      <legend>{say(OWN_FIELDS.Authors)}</legend>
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
      <span>{say(OWN_FIELDS.Summary)}</span>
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
      <span>{say(OWN_FIELDS.Keywords)}</span>
      <WrappedField
        long={meta.keywords.join(", ")}
        data-title-part="Keywords"
        placeholder={say("whole.keywordsHint")}
        {@attach kept(() => meta?.keywords.join(", "), (typed) => changeMeta((copy) => (copy.keywords = listOf(typed))))}
      />
    </label>
    <label>
      <span>{say(OWN_FIELDS.date)}</span>
      <input data-field="date" {@attach kept(() => meta?.date, (typed) => changeMeta((copy) => (copy.date = typed.trim())))} />
    </label>
    <!-- The language with its region: the dictionary, the hyphenation and the quotes follow it. -->
    <LanguageSelect label={say(OWN_FIELDS.language)} value={meta.language || "en"} onchoose={(tag) => setLanguage(tag ?? "en")} />

    <Editions editions={meta.editions} {hasAnswers} {points} onchange={(change) => changeMeta((copy) => change(copy.editions))} />
    <Tags {tags} settings={meta.tags} onchange={setTag} onrename={(from, to) => document.run({ type: "RenameTag", value: { from, to } })} />

    <h2>{say("layout.title")}</h2>
    <label>
      <span>{say(OWN_FIELDS.base)}</span>
      <!-- Starting from another layout replaces every option by those of that layout. -->
      <select
        data-field="base"
        value={layout.base}
        onchange={(event) => {
          const chosen = bases.find((base) => base.base === event.currentTarget.value);
          if (chosen) setLayout(chosen);
        }}
      >
        {#each bases as base}
          <option value={base.base}>{templateName(base.base)}</option>
        {/each}
      </select>
    </label>
    <label>
      <span>{say(OWN_FIELDS.paper)}</span>
      <select
        data-field="paper"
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
    <Fields
      of={withKind($state.snapshot(layout) as Layout, sample?.key ?? null)}
      {groups}
      over={aboutKind}
      folds={{ open, usual: bases.find((base) => base.base === layout?.base) ?? null, onfold: fold }}
      ontake={(family, chosen) => document.takeFont(family, chosen)}
      onchange={(changed) => layout && setLayout(withChapterSize(layout, withoutKind(changed, layout, sample?.key ?? null)))}
    />
  {/if}
</section>

<style>
  .whole {
    gap: 10px;
    padding: 0 12px 16px;
    overflow: auto;
  }
  h2:first-child {
    /* As wide as the panel, so that nothing shows beside it. */
    margin-inline: -12px;
    padding-inline: 12px;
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
