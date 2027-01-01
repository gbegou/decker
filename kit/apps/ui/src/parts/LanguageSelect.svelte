<!--
  The list of languages in a panel: that of the document, or that of a section. "Other…" shows a
  field for a tag typed by hand.
-->
<script lang="ts">
  import { keptFields } from "../document/kept.svelte";
  import { COMMON, isTag, languageName } from "../document/languages";
  import { say } from "../words/words";

  interface Props {
    /** The name of the field. */
    label: string;
    /** The tag it has; `null` for that of the document. */
    value: string | null;
    /** Whether "Same as document" is offered: not for the language of the whole. */
    inherit?: boolean;
    /** The words of that choice, when it is not "Same as document". */
    same?: string;
    /** The name of the field for tests and the search of commands. */
    field?: string;
    /** What the field does, shown over it. */
    help?: string;
    /** Called with the tag chosen; `null` for that of the document. */
    onchoose: (tag: string | null) => void;
  }
  let { label, value, inherit = false, same, field = "language", help, onchoose }: Props = $props();
  const kept = keptFields();

  /** The values of the choices that are not a language. No tag is written so. */
  const OTHER = "*other";
  const SAME = "*same";

  /** Whether the person asked to type a language tag that is not in the list. */
  let otherTag = $state(false);

  /** Whether the list has the language: the field of "Other…" is then empty, for another. */
  const common = $derived(value === null || COMMON.some((entry) => entry.tag === value));
</script>

<label>
  <span>{label}</span>
  <select
    data-field={field}
    data-tip={help}
    value={otherTag ? OTHER : (value ?? SAME)}
    onchange={(event) => {
      const chosen = event.currentTarget.value;
      otherTag = chosen === OTHER;
      if (!otherTag) onchoose(chosen === SAME ? null : chosen);
    }}
  >
    {#if inherit}<option value={SAME}>{same ?? say("language.same")}</option>{/if}
    {#if value !== null && !common}
      <!-- The tag there is already, when it is not one of the usual ones. -->
      <option {value}>{languageName(value)}</option>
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
    {@attach kept(() => (common ? "" : (value ?? "")), (typed) => {
      if (!isTag(typed)) return false;
      onchoose(typed.trim());
    })}
  />
{/if}

<style>
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  label > span {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
</style>
