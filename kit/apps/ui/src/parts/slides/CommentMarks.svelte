<!--
  Where the comments of the slide shown are: a mark at the top right corner of the element each is
  about, or beside the slide for a comment on the slide itself. Resting the mouse on one reads the
  comment; a click opens it in the panel of comments.

  Drawn over the slide on the canvas only. The keyboard has the panel, which lists them all.
-->
<script lang="ts">
  import Icon from "../../icons/Icon.svelte";
  import { commentMarks, type CommentMark } from "../../slides/review";
  import type { CommentId } from "../../wire/CommentId";
  import type { ElementFrame } from "../../wire/ElementFrame";
  import type { Size } from "../../wire/Size";
  import type { Slide } from "../../wire/Slide";
  import type { SlideComment } from "../../wire/SlideComment";

  interface Props {
    comments: SlideComment[];
    slide: Slide;
    frames: ElementFrame[];
    size: Size;
    /** The pixels of a point of the slide. */
    scale: number;
    /** Opens a comment in the panel. */
    onopen: (id: CommentId) => void;
  }
  let { comments, slide, frames, size, scale, onopen }: Props = $props();

  const marks = $derived(commentMarks(comments, slide, frames, size, scale));

  /** What the comments of a mark say: "Ana: Too dense". */
  const read = (mark: CommentMark) =>
    mark.comments.map(({ comment: { note } }) => [note.author, note.text].filter((part) => part !== "").join(": ")).join("\n");
</script>

{#each marks as mark (mark.element)}
  <!-- The mouse pressed on a mark does not reach the slide under it. -->
  <button
    type="button"
    tabindex="-1"
    data-comment-mark={mark.element ?? "slide"}
    data-tip={read(mark)}
    aria-label={read(mark)}
    style:left="{mark.x}px"
    style:top="{mark.y}px"
    onpointerdown={(event) => event.stopPropagation()}
    ondblclick={(event) => event.stopPropagation()}
    onclick={() => onopen(mark.comments[0]!.comment.id)}
  >
    <Icon name="comment" />{#if mark.comments.length > 1}<span>{mark.comments.length}</span>{/if}
  </button>
{/each}

<style>
  button {
    position: absolute;
    display: flex;
    align-items: center;
    gap: 2px;
    min-width: 0;
    min-height: 0;
    height: 22px;
    padding: 0 3px;
    border: 1px solid var(--note);
    border-radius: 4px;
    background: var(--panel);
    color: var(--ink);
    cursor: pointer;
  }
  button:hover {
    border-color: var(--accent);
    color: var(--accent);
  }
  span {
    font-size: var(--text-small);
  }
</style>
