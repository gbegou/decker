<!--
  The places of a layout or a theme, in its panel: where the title and the texts of its
  slides stand, and how they look. Each opens on its fields; buttons under them add one.
-->
<script lang="ts">
  import { PLACE_FIELDS, PLACE_RECT } from "../../slides/fields";
  import { PLACE_KINDS, placeName, withPlace } from "../../slides/places";
  import type { Placeholder } from "../../wire/Placeholder";
  import type { Size } from "../../wire/Size";
  import type { SlideLayout } from "../../wire/SlideLayout";
  import type { Theme } from "../../wire/Theme";
  import { say } from "../../words/words";
  import Fields from "../inspect/Fields.svelte";

  interface Props {
    /** The layout or the theme. */
    design: SlideLayout | Theme;
    /** The size of the slides. */
    size: Size;
    /** Gives the layout or the theme with its places changed. */
    onchange: (after: SlideLayout | Theme) => void;
  }
  let { design, size, onchange }: Props = $props();

  /** Puts another place at a rank, or none. */
  function put(rank: number, place: Placeholder | null): void {
    const placeholders = design.placeholders.flatMap((own, at) => (at !== rank ? [own] : place ? [place] : []));
    onchange({ ...design, placeholders });
  }
</script>

<section aria-label={say("place.heading")}>
  <h3>{say("place.heading")}</h3>
  {#each design.placeholders as place, rank (place.name)}
    <details data-place={place.name}>
      <summary>{placeName(place.name)}</summary>
      <Fields of={place} groups={place.rect ? [PLACE_RECT, PLACE_FIELDS] : [PLACE_FIELDS]} onchange={(after) => put(rank, after)} />
      <button type="button" data-place-remove onclick={() => put(rank, null)}>{say("place.remove")}</button>
    </details>
  {/each}
  <div class="add">
    {#each PLACE_KINDS as kind}
      <button type="button" data-place-add={kind} onclick={() => onchange(withPlace(design, kind, size))}>+ {say(`place.${kind}`)}</button>
    {/each}
  </div>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  h3 {
    margin: 0;
    font-size: inherit;
    font-weight: 600;
  }
  details {
    padding: 4px 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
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
  button {
    margin-top: 6px;
    padding: 3px 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: none;
    color: var(--ink);
    cursor: pointer;
  }
  button:hover {
    background: var(--hover);
  }
  .add button {
    margin: 0;
  }
</style>
