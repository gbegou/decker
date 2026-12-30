<!--
  The editions the selected blocks are in, by their tags: empty for all of them. The tags the editions of the
  document show are offered.
-->
<script lang="ts">
  import type { OpenDocument } from "../../document/open.svelte";
  import { say } from "../../words/words";
  import OnlyInField from "./OnlyInField.svelte";

  interface Props {
    document: OpenDocument;
  }
  let { document }: Props = $props();

  /** The tags what is selected needs as well, being inside something that has them. */
  const around = $derived((document.shown?.around ?? []).map((tags) => tags.join(", ")).join(" + "));

  let known: string[] = $state.raw([]);
  $effect(() => {
    void document.revision;
    void document.whole().then((whole) => {
      const shown = whole?.meta.editions.flatMap((edition) => edition.shows) ?? [];
      known = [...new Set(shown)];
    });
  });
</script>

<OnlyInField
  only={document.shown?.only ?? null}
  about={JSON.stringify(document.shown?.selection) ?? ""}
  {known}
  hint={say("only.hint")}
  onchange={(value) => document.input({ type: "SetOnly", value })}
/>
{#if around}<p class="hint" data-around>{say("only.around", { tags: around })}</p>{/if}

<style>
  .hint {
    margin: 0;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
</style>
