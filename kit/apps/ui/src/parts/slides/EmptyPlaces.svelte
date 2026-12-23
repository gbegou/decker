<!--
  What to do in the places of a slide that have no text yet: "Click to add a title".

  Drawn over the slide on the canvas only: neither the slides presented nor the PDF have it.
-->
<script lang="ts">
  import type { SlideSource } from "../../slides/source";
  import { kindOf } from "../../slides/places";
  import { emptyPlace } from "../../slides/typing";
  import type { ElementId } from "../../wire/ElementId";
  import { say } from "../../words/words";

  interface Props {
    source: SlideSource;
    /** The element whose text is typed: it says nothing, the caret is there. */
    editing: ElementId | null;
    /** The pixels of a point of the slide. */
    scale: number;
  }
  let { source, editing, scale }: Props = $props();

  /** The empty places, with what each says. */
  const empty = $derived(
    source.frames.flatMap((frame) => {
      const place = frame.element === editing ? null : emptyPlace(source.element(frame.element));
      if (place === null) return [];
      const kind = kindOf(place);
      const words = kind === "title" ? "place.addTitle" : kind === "subtitle" ? "place.addSubtitle" : "place.addText";
      return [{ frame, says: say(words) }];
    }),
  );
</script>

{#each empty as { frame, says } (frame.element)}
  <div
    class="empty"
    data-empty-place={frame.element}
    style:left="{frame.rect.x * scale}px"
    style:top="{frame.rect.y * scale}px"
    style:width="{frame.rect.width * scale}px"
    style:height="{frame.rect.height * scale}px"
    style:font-size="{Math.min(24, frame.rect.height * 0.4) * scale}px"
    style:transform="rotate({frame.rotation}deg)"
  >
    {says}
  </div>
{/each}

<style>
  /* The mouse goes through it to the slide. The colour is a middle grey, which reads on a
     light slide and on a dark one: this is over the slide, not part of the window. */
  .empty {
    position: absolute;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 1px dashed var(--paper-ink-soft);
    color: var(--paper-ink-soft);
    pointer-events: none;
    user-select: none;
  }
</style>
