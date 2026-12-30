<!--
  The editions of a document, in its panel: a name, the tags each shows, the file of its values. The first is the one
  an export makes when nothing else is asked.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { editionHint, editionId, editionName, newEdition, tagsOf } from "../../document/editions.svelte";
  import { keptFields } from "../../document/kept.svelte";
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
    /** Whether they are those of a presentation: they choose slides, and nothing else. */
    slides?: boolean;
    /** Changes them: `change` gets a copy to modify. */
    onchange: (change: (copy: Edition[]) => void) => void;
  }
  let { editions, hasAnswers = false, points = {}, slides = false, onchange }: Props = $props();
  const kept = keptFields();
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

  /** Adds one and gives the keyboard to its name. One of a presentation shows the tag that is its id. */
  async function add(): Promise<void> {
    onchange((copy) => {
      const edition = newEdition(freeId(say("edition.edition"), copy));
      copy.push(slides ? { ...edition, shows: [edition.id] } : edition);
    });
    await tick();
    [...(group?.querySelectorAll<HTMLInputElement>("[data-edition-name]") ?? [])].at(-1)?.focus();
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

  function makeFirst(id: string): void {
    onchange((copy) => copy.sort((one, other) => Number(other.id === id) - Number(one.id === id)));
  }
</script>

{#snippet total(id: string)}
  {@const count = points[id]}
  {#if count !== undefined}<p class="hint" data-edition-points>{say("edition.points", { count })}</p>{/if}
{/snippet}

<fieldset bind:this={group} data-field="editions">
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
      <input
        aria-label={say("edition.shows")}
        placeholder={say("edition.shows")}
        data-tip={say("edition.shows")}
        autocomplete="off"
        spellcheck="false"
        {@attach kept(() => edition.shows.join(" "), (typed, of) => changeOne(of, (one) => (one.shows = tagsOf(typed))), { of: () => edition.id })}
      />
      {#if !slides}<input
        aria-label={say("edition.values")}
        placeholder={say("edition.values")}
        data-tip={say("edition.values")}
        autocomplete="off"
        spellcheck="false"
        {@attach kept(() => edition.values, (typed, of) => changeOne(of, (one) => (one.values = typed.trim())), { of: () => edition.id })}
      />{/if}
      {#if !slides && (hasAnswers || edition.answers !== "space")}
        <label class="answers">
          <span>{say("edition.answers")}</span>
          <select
            data-edition-answers
            value={edition.answers}
            onchange={(event) => {
              const answers = event.currentTarget.value as Answers;
              changeOne(edition.id, (one) => (one.answers = answers));
            }}
          >
            {#each ANSWERS as answers}<option value={answers}>{say(`edition.answers.${answers}`)}</option>{/each}
          </select>
        </label>
        {#if edition.answers === "booklet"}
          <label class="check">
            <input
              type="checkbox"
              checked={edition.question_text}
              onchange={(event) => {
                const shown = event.currentTarget.checked;
                changeOne(edition.id, (one) => (one.question_text = shown));
              }}
            />
            <span>{say("edition.questionText")}</span>
          </label>
        {/if}
      {/if}
      {@render total(edition.id)}
      {#if slides}
        <p class="hint">{editionHint(edition, true)}</p>
      {:else if rank === 0}
        <p class="hint">{say("edition.default")}</p>
      {:else}
        <button type="button" class="quiet first" onclick={() => makeFirst(edition.id)}>{say("edition.makeFirst")}</button>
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
  <button type="button" class="add" onclick={() => void add()}>{say("edition.add")}</button>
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
  .answers {
    display: grid;
    grid-template-columns: auto 1fr;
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
