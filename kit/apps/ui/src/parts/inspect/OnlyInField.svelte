<!--
  The tags something is only in: none for every edition. Those there are stand as buttons under the label, on for
  each it has, and any other is typed in the field under them.
-->
<script lang="ts">
  import { tagsOf, toggled } from "../../document/editions.svelte";
  import { keptFields } from "../../document/kept.svelte";
  import { say } from "../../words/words";

  interface Props {
    /** The tags; `null` when what is selected has not the same. */
    only: string[] | null;
    /** What they are of: words typed for a thing go to that thing. */
    about: string;
    /** The tags to offer. */
    known: string[];
    /** What a tag is called on its button. */
    name?: (tag: string) => string;
    /** What the field does, for its tooltip. */
    hint: string;
    /** Gives the tags. */
    onchange: (tags: string[]) => void;
  }
  let { only, about, known, name = (tag) => tag, hint, onchange }: Props = $props();
  const kept = keptFields();

  /** Gives the tags of the field; a field about what is no longer selected gives none. */
  function change(typed: string, of: string): boolean | void {
    if (of !== about) return false;
    onchange(tagsOf(typed));
  }
</script>

<div class="only">
  <span class="label" aria-hidden="true">{say("only.label")}</span>
  {#if known.length > 0}
    <div class="tags" role="group" aria-label={say("only.label")}>
      {#each known as tag (tag)}
        <button type="button" data-only-tag={tag} aria-pressed={only?.includes(tag) ?? false} onclick={() => onchange(toggled(only ?? [], tag))}>{name(tag)}</button>
      {/each}
    </div>
  {/if}
  <input
    data-field="only"
    aria-label={say("only.label")}
    data-aside
    list="known-tags"
    placeholder={say(only === null ? "only.differs" : "only.every")}
    data-tip={hint}
    spellcheck="false"
    autocapitalize="off"
    autocomplete="off"
    {@attach kept(() => only?.join(" ") ?? "", change, { of: () => about })}
  />
</div>
<datalist id="known-tags">
  {#each known as tag}<option value={tag}></option>{/each}
</datalist>

<style>
  .only {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .label {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .tags button {
    padding: 2px 8px;
    font-size: var(--text-small);
  }
  .tags button[aria-pressed="true"] {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
</style>
