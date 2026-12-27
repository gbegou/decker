<!--
  The label of what is selected: the name a cross-reference uses. While it is empty, it
  shows in gray the label decker would give. Nothing is written in the document for that:
  the label is there once it is typed, or once something refers to the block.

  Changing it changes every cross-reference to it. A label that cannot be used is refused
  by the session, with the reason; the field then shows again the label there is.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import { say } from "../../words/words";

  interface Props {
    /** The label there is; `null` for none. */
    label: string | null;
    /** The label decker would give; empty for what prints no number, `undefined` until it is known. */
    hint: string | undefined;
    /** The name of the field, "Label" without it. */
    name?: string;
    onchange: (label: string | null) => void;
  }
  let { label, hint, name = say("block.label"), onchange }: Props = $props();
  const kept = keptFields();
</script>

<!-- What prints no number (a remark, a proof) cannot be referred to, and needs no label. -->
{#if label !== null || hint !== ""}
  <label>
    <span>{name}</span>
    <input
      data-field="label"
      placeholder={hint}
      data-tip={say("block.labelTitle")}
      spellcheck="false"
      autocapitalize="off"
      {@attach kept(() => label, (typed) => onchange(typed.trim() || null))}
    />
  </label>
{/if}

<style>
  /* A suggestion is not a label that is there: gray alone is too close to the text. */
  input::placeholder {
    font-style: italic;
  }
</style>
