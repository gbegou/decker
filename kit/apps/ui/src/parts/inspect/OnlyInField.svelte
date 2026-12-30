<!--
  The field of the tags something is only in: empty for every edition. The tags the editions show are offered.
-->
<script lang="ts">
  import { tagsOf } from "../../document/editions.svelte";
  import { keptFields } from "../../document/kept.svelte";
  import { say } from "../../words/words";

  interface Props {
    /** The tags; `null` when what is selected has not the same. */
    only: string[] | null;
    /** What they are of: words typed for a thing go to that thing. */
    about: string;
    /** The tags to offer. */
    known: string[];
    /** What the field does, for its tooltip. */
    hint: string;
    /** Gives the tags. */
    onchange: (tags: string[]) => void;
  }
  let { only, about, known, hint, onchange }: Props = $props();
  const kept = keptFields();

  /** Gives the tags of the field; a field about what is no longer selected gives none. */
  function change(typed: string, of: string): boolean | void {
    if (of !== about) return false;
    onchange(tagsOf(typed));
  }
</script>

<label>
  <span>{say("only.label")}</span>
  <input
    data-field="only"
    data-aside
    list="known-tags"
    placeholder={say(only === null ? "only.differs" : "only.every")}
    data-tip={hint}
    spellcheck="false"
    autocapitalize="off"
    autocomplete="off"
    {@attach kept(() => only?.join(" ") ?? "", change, { of: () => about })}
  />
</label>
<datalist id="known-tags">
  {#each known as tag}<option value={tag}></option>{/each}
</datalist>
