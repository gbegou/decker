<!--
  The tags of a document or a presentation, under its editions: a new name for one, everywhere at once, and in a
  document how what has it is numbered. There is nothing to make here: a tag is there when something has it, or when an
  edition shows it.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import { tagsOf } from "../../document/editions.svelte";
  import type { TagSettings } from "../../wire/TagSettings";
  import { say } from "../../words/words";

  interface Props {
    /** The tags there are. */
    tags: string[];
    /** How they are numbered; left out in a presentation, where a tag numbers nothing. */
    settings?: TagSettings[];
    /** Gives the settings of a tag. */
    onchange?: (settings: TagSettings) => void;
    /** Gives a tag another name. */
    onrename: (from: string, to: string) => void;
  }
  let { tags, settings, onchange, onrename }: Props = $props();
  const kept = keptFields();

  /** The tag of the solutions, which is what they are: it keeps its name. */
  const SOLUTION = "solution";

  const of = (tag: string): TagSettings => settings?.find((one) => one.tag === tag) ?? { tag, letter: "", with_the_rest: false };
  /** The letter a tag has when none is chosen, as `decker-doc` has it: its first. */
  const usual = (tag: string): string => /\p{L}/u.exec(tag)?.[0].toUpperCase() ?? "X";

  function rename(from: string, typed: string): boolean | void {
    const to = tagsOf(typed)[0];
    // An empty name, or that of the solutions, is not one: the field has the old name again.
    if (to === undefined || to === SOLUTION) return false;
    if (to !== from) onrename(from, to);
  }
</script>

{#if tags.length > 0}
  <fieldset data-field="tags">
    <legend>{say("tags.title")}</legend>
    {#each tags as tag (tag)}
      <div class="tag" role="group" aria-label={tag} data-tag={tag}>
        <input
          aria-label={say("tags.name")}
          data-tip={say("tags.rename")}
          readonly={tag === SOLUTION}
          autocomplete="off"
          autocapitalize="off"
          spellcheck="false"
          {@attach kept(() => tag, (typed, from) => rename(from, typed), { of: () => tag })}
        />
        {#if settings}
          <input
            class="letter"
            aria-label={say("tags.letter")}
            data-tip={say("tags.letterHint")}
            placeholder={usual(tag)}
            disabled={of(tag).with_the_rest}
            autocomplete="off"
            spellcheck="false"
            {@attach kept(() => of(tag).letter, (typed, about) => onchange?.({ ...of(about), letter: typed.trim() }), { of: () => tag })}
          />
          <label class="check" data-tip={say("tags.withTheRestHint")}>
            <input type="checkbox" checked={of(tag).with_the_rest} onchange={(event) => onchange?.({ ...of(tag), with_the_rest: event.currentTarget.checked })} />
            <span>{say("tags.withTheRest")}</span>
          </label>
        {/if}
      </div>
    {/each}
  </fieldset>
{/if}

<style>
  fieldset {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  legend {
    color: var(--ink-soft);
    font-weight: 400;
  }
  .tag {
    display: grid;
    grid-template-columns: 1fr 48px;
    gap: 4px;
  }
  .tag > :only-child,
  .check {
    grid-column: 1 / -1;
  }
</style>
