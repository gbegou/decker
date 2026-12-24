<!--
  The placeholders of a layout or a theme, in its panel: where the title and the texts of its
  slides stand, and how they look. Each opens on its fields; buttons under them add one.
-->
<script lang="ts">
  import { PLACEHOLDER_FIELDS, PLACEHOLDER_RECT } from "../../slides/fields";
  import { PLACEHOLDER_KINDS, placeholderName, withPlaceholder } from "../../slides/placeholders";
  import type { Placeholder } from "../../wire/Placeholder";
  import type { Size } from "../../wire/Size";
  import type { SlideLayout } from "../../wire/SlideLayout";
  import type { Theme } from "../../wire/Theme";
  import { say } from "../../words/words";
  import Fields from "../inspect/Fields.svelte";
  import Icon from "../../icons/Icon.svelte";

  interface Props {
    /** The layout or the theme. */
    design: SlideLayout | Theme;
    /** The size of the slides. */
    size: Size;
    /** Gives the layout or the theme with its placeholders changed. */
    onchange: (after: SlideLayout | Theme) => void;
  }
  let { design, size, onchange }: Props = $props();

  /** Puts another placeholder at a rank, or none. */
  function put(rank: number, placeholder: Placeholder | null): void {
    const placeholders = design.placeholders.flatMap((own, at) => (at !== rank ? [own] : placeholder ? [placeholder] : []));
    onchange({ ...design, placeholders });
  }
</script>

<section aria-label={say("placeholder.heading")}>
  <h3>{say("placeholder.heading")}</h3>
  {#each design.placeholders as placeholder, rank (placeholder.name)}
    <details data-placeholder={placeholder.name}>
      <summary>{placeholderName(placeholder.name)}</summary>
      <Fields of={placeholder} groups={placeholder.rect ? [PLACEHOLDER_RECT, PLACEHOLDER_FIELDS] : [PLACEHOLDER_FIELDS]} onchange={(after) => put(rank, after)} />
      <button type="button" data-placeholder-remove onclick={() => put(rank, null)}>{say("placeholder.remove")}</button>
    </details>
  {/each}
  <div class="add">
    {#each PLACEHOLDER_KINDS as kind}
      <button type="button" data-placeholder-add={kind} onclick={() => onchange(withPlaceholder(design, kind, size))}><Icon name="plus" size={14} />{say(`placeholder.${kind}`)}</button>
    {/each}
  </div>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  details {
    padding: 6px 10px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  details[open] {
    padding-bottom: 8px;
  }
  summary {
    cursor: pointer;
  }
  .add {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  details > button {
    margin-top: 8px;
  }
</style>
