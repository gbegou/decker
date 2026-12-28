<!--
  What to do in the placeholders of a slide that have no text yet: "Click to add a title". And in
  a box of the outline, while the presentation has no section to list, or of the picture credits, while there is none.

  Drawn over the slide on the canvas only: neither the slides presented nor the PDF have it.
-->
<script lang="ts">
  import type { SlideSource } from "../../slides/source";
  import { kindOf } from "../../slides/placeholders";
  import { chosenElements } from "../../slides/selection";
  import { emptyPlaceholder } from "../../slides/typing";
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

  const chosen = $derived(chosenElements(source.selection));

  /** The empty placeholders, with what each says. */
  const empty = $derived(
    source.frames.flatMap((frame) => {
      const element = source.element(frame.element);
      // Its page is on its way: a chart takes seconds the first time.
      if (element === null && chosen.includes(frame.element)) return [{ frame, says: say("canvas.drawing"), waits: true }];
      if (element?.kind.type === "Outline" && source.hasSections === false) return [{ frame, says: say("placeholder.noSections"), waits: false }];
      if (element?.kind.type === "Credits" && source.hasCredits === false) return [{ frame, says: say("placeholder.noCredits"), waits: false }];
      const placeholder = frame.element === editing ? null : emptyPlaceholder(element);
      if (placeholder === null) return [];
      const kind = kindOf(placeholder);
      const words = kind === "title" ? "placeholder.addTitle" : kind === "subtitle" ? "placeholder.addSubtitle" : "placeholder.addText";
      return [{ frame, says: say(words), waits: false }];
    }),
  );
</script>

{#each empty as { frame, says, waits } (frame.element)}
  <div
    class="empty"
    class:waits
    data-empty-placeholder={frame.element}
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
  /* The mouse goes through it to the slide. The color is a middle gray, which reads on a
     light slide and on a dark one: this is over the slide, not part of the window. */
  .empty {
    position: absolute;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    justify-content: center;
    text-align: center;
    border: 1px dashed var(--paper-ink-soft);
    color: var(--paper-ink-soft);
    pointer-events: none;
    user-select: none;
  }
  /* Most pages come at once: the word is only for those that take a while. It covers what the page of before
     has there. */
  .waits {
    background: var(--paper);
    animation: come 0.1s 0.3s backwards;
  }
  @keyframes come {
    from {
      opacity: 0;
    }
  }
</style>
