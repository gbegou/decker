<!--
  The editions of a document, in its panel: a name, the tags each shows, the file of its values. The first is the one
  an export makes when nothing else is asked.
-->
<script lang="ts">
  import { on } from "svelte/events";
  import { editionHint, editionId, editionName, newEdition, tagsOf } from "../../document/editions.svelte";
  import { keptFields, unsentFields } from "../../document/kept.svelte";
  import { TAKEN } from "../../slides/editions";
  import Icon from "../../icons/Icon.svelte";
  import type { Answers } from "../../wire/Answers";
  import type { Edition } from "../../wire/Edition";
  import { say } from "../../words/words";

  interface Props {
    editions: Edition[];
    /** Whether the document has answer spaces, which an edition does something with. */
    hasAnswers?: boolean;
    /** The points each prints, added up, by its id. */
    points?: Partial<Record<string, number>>;
    /** Whether they are those of a presentation: they choose slides. */
    slides?: boolean;
    /** Changes them: `change` gets a copy to modify. */
    onchange: (change: (copy: Edition[]) => void) => void;
  }
  let { editions, hasAnswers = false, points = {}, slides = false, onchange }: Props = $props();
  const kept = keptFields();
  const unsent = unsentFields();
  const ANSWERS = ["space", "booklet", "none"] as const satisfies readonly Answers[];
  let group: HTMLElement | undefined = $state();

  /** Changes one of them, wherever it is by then. */
  function changeOne(id: string, change: (edition: Edition) => void): void {
    onchange((copy) => {
      const edition = copy.find((one) => one.id === id);
      if (edition) change(edition);
    });
  }

  /** An id for a name, which no other has. */
  function freeId(name: string, others: readonly Edition[]): string {
    return editionId(name, [...others.map((one) => one.id), ...(slides ? TAKEN : [])]);
  }

  /** The id of the edition just added, whose name is to have the keyboard once it shows; `null` for none. */
  let added = $state<string | null>(null);
  // The panel shows it at once, before the session has answered: the field is there once this drawing is done.
  $effect(() => {
    if (added === null || editions.at(-1)?.id !== added) return;
    [...(group?.querySelectorAll<HTMLInputElement>("[data-edition-name]") ?? [])].at(-1)?.focus();
    added = null;
  });

  /** Adds one and gives the keyboard to its name. One of a presentation shows the tag that is its id. */
  function add(): void {
    onchange((copy) => {
      const edition = newEdition(freeId(say("edition.edition"), copy));
      added = edition.id;
      copy.push(slides ? { ...edition, shows: [edition.id] } : edition);
    });
  }

  /** Names one. Until it has a name its id is one decker made: it takes that of the name, which exports ask for. */
  function name(id: string, typed: string): void {
    onchange((copy) => {
      const edition = copy.find((one) => one.id === id);
      if (!edition) return;
      if (edition.name === "" && /^edition(-\d+)?$/.test(id) && typed.trim() !== "") {
        edition.id = freeId(typed, copy.filter((one) => one !== edition));
        if (slides && edition.shows.join() === id) edition.shows = [edition.id];
      }
      edition.name = typed.trim();
    });
  }

  const makeFirst = (rank: number): void => onchange((copy) => copy.unshift(...copy.splice(rank, 1)));

  /**
   * Keeps the buttons in place while they are clicked. A button that takes the keyboard makes the field before send
   * what was typed; the sentence of its edition can then have one more line, and the button is gone from under the
   * pointer before the click ends. So the field keeps the keyboard, and sends what it has just before the click counts.
   */
  function buttonsHoldStill(node: HTMLElement): () => void {
    const isButton = (event: Event): boolean => event.target instanceof Element && event.target.closest("button") !== null;
    const stops = [
      on(node, "mousedown", (event) => isButton(event) && event.preventDefault()),
      on(node, "click", (event) => isButton(event) && unsent.send(), { capture: true }),
    ];
    return () => stops.forEach((stop) => stop());
  }
</script>

{#snippet total(id: string)}
  {@const count = points[id]}
  {#if count !== undefined}<p class="hint" data-edition-points>{say("edition.points", { count })}</p>{/if}
{/snippet}

<fieldset bind:this={group} data-field="editions" {@attach buttonsHoldStill}>
  <legend>{say("edition.title")}</legend>
  {#if editions.length === 0}{@render total("")}{/if}
  {#each editions as edition, rank (rank)}
    <div class="edition" role="group" aria-label={editionName(edition)}>
      <input
        data-edition-name
        aria-label={say("edition.name")}
        placeholder={edition.id || say("edition.nameHint")}
        autocomplete="off"
        {@attach kept(() => edition.name, (typed, of) => name(of, typed), { of: () => edition.id })}
      />
      <label class="field">
        <span>{say("edition.shows")}</span>
        <input
          autocomplete="off"
          spellcheck="false"
          {@attach kept(() => edition.shows.join(" "), (typed, of) => changeOne(of, (one) => (one.shows = tagsOf(typed))), { of: () => edition.id })}
        />
      </label>
      <label class="field">
        <span>{say("edition.values")}</span>
        <input
          autocomplete="off"
          spellcheck="false"
          {@attach kept(() => edition.values, (typed, of) => changeOne(of, (one) => (one.values = typed.trim())), { of: () => edition.id })}
        />
      </label>
      {#if hasAnswers || edition.exam.answers !== "space"}
        <label class="field">
          <span>{say("edition.answers")}</span>
          <select
            data-edition-answers
            value={edition.exam.answers}
            onchange={(event) => {
              const answers = event.currentTarget.value as Answers;
              changeOne(edition.id, (one) => (one.exam.answers = answers));
            }}
          >
            {#each ANSWERS as answers}<option value={answers}>{say(`edition.answers.${answers}`)}</option>{/each}
          </select>
        </label>
        {#if edition.exam.answers === "booklet"}
          <label class="check">
            <input
              type="checkbox"
              checked={edition.exam.question_text}
              onchange={(event) => {
                const shown = event.currentTarget.checked;
                changeOne(edition.id, (one) => (one.exam.question_text = shown));
              }}
            />
            <span>{say("edition.questionText")}</span>
          </label>
        {/if}
      {/if}
      {@render total(edition.id)}
      <p class="hint" data-edition-hint>{editionHint(edition, slides)}</p>
      {#if !slides && rank === 0}
        <p class="hint">{say("edition.default")}</p>
      {:else if !slides}
        <button type="button" class="first" onclick={() => makeFirst(rank)}>{say("edition.makeFirst")}</button>
      {/if}
      <button
        type="button"
        class="quiet icon"
        data-tip={say("edition.remove")}
        aria-label={say("edition.remove")}
        onclick={() => onchange((copy) => copy.splice(rank, 1))}><Icon name="close" size={14} /></button
      >
    </div>
  {/each}
  <button type="button" class="add" onclick={add}>{say("edition.add")}</button>
</fieldset>

<style>
  fieldset {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  legend {
    color: var(--ink-soft);
    font-weight: 400;
  }
  .edition {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 4px;
  }
  .edition + .edition {
    margin-top: 6px;
  }
  .edition > :not([data-edition-name], .icon) {
    grid-column: 1 / -1;
  }
  .field {
    display: grid;
    grid-template-columns: 5.5em minmax(0, 1fr);
    align-items: center;
    gap: 8px;
  }
  .icon {
    grid-area: 1 / 2;
  }
  .first,
  .add {
    justify-self: start;
    align-self: flex-start;
  }
  .hint {
    margin: 0;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
</style>
