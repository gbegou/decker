<!--
  The editions the selected blocks are in, by their tags: empty for all of them. The tags the editions of the
  document show are offered.
-->
<script lang="ts">
  import { tagsOf } from "../../document/editions.svelte";
  import { keptFields } from "../../document/kept.svelte";
  import type { OpenDocument } from "../../document/open.svelte";
  import { say } from "../../words/words";

  interface Props {
    document: OpenDocument;
  }
  let { document }: Props = $props();
  const kept = keptFields();
  /** The tags of what is selected; `null` when its blocks have not the same. */
  const only = $derived(document.shown?.only ?? null);
  /** What is selected: words typed for a block go to that block. */
  const about = $derived(JSON.stringify(document.shown?.selection));

  let known: string[] = $state.raw([]);
  $effect(() => {
    void document.revision;
    void document.whole().then((whole) => {
      const shown = whole?.meta.editions.flatMap((edition) => edition.shows) ?? [];
      known = [...new Set(shown)];
    });
  });

  /** Gives the selected blocks the tags of a field; a field about blocks no longer selected gives none. */
  function change(typed: string, of: string): boolean | void {
    if (of !== about) return false;
    document.input({ type: "SetOnly", value: tagsOf(typed) });
  }
</script>

<label>
  <span>{say("only.label")}</span>
  <input
    data-field="only"
    data-aside
    list="known-tags"
    placeholder={say(only === null ? "only.differs" : "only.every")}
    data-tip={say("only.hint")}
    spellcheck="false"
    autocapitalize="off"
    autocomplete="off"
    {@attach kept(() => only?.join(" ") ?? "", change, { of: () => about ?? "" })}
  />
</label>
<datalist id="known-tags">
  {#each known as tag}<option value={tag}></option>{/each}
</datalist>
