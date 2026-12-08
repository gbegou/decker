<!--
  The tracked changes and the comments of the document, in a list beside the pages.

  A click on one goes to its place. A change is accepted or rejected; a comment is
  answered, marked as dealt with, or deleted. The list itself is worked out on the
  Rust side (decker-doc, review.rs) and handed over by the window.
-->
<script lang="ts">
  import type { OpenDocument } from "../document/open.svelte";
  import { selectionOf } from "../document/review";
  import type { Message } from "../wire/Message";
  import type { PlacedComment } from "../wire/PlacedComment";
  import type { Review } from "../wire/Review";
  import type { Span } from "../wire/Span";
  import type { TrackedChange } from "../wire/TrackedChange";
  import { say } from "../words/words";

  interface Props {
    document: OpenDocument;
    /** What there is to review, as the session last gave it. */
    review: Review | null;
    /**
     * The passage a new comment is being written on; `null` when none is. The window
     * sets it when the person asks for a comment; the panel clears it when done.
     */
    commenting: Span | null;
    /** Called when the person is done here: the keyboard goes back to the pages. */
    onwent?: () => void;
  }
  let { document, review, commenting = $bindable(), onwent }: Props = $props();

  /** The words of the comment being written. */
  let words = $state("");
  /** The field of the comment being written, to give it the keyboard. */
  let field: HTMLTextAreaElement | undefined = $state();
  // The field takes the keyboard as soon as it shows.
  $effect(() => {
    if (commenting) field?.focus();
  });

  /** Who and when, as one line: "Ana, 2026-12-07". */
  function signed(by: { author: string; date: string }): string {
    // A date is written `2026-12-07T14:30:00Z`: its first ten characters are the day.
    return [by.author, by.date.slice(0, 10)].filter((part) => part !== "").join(", ");
  }

  function go(change: TrackedChange): void {
    const selection = selectionOf(change.scope);
    if (selection) document.input({ type: "Select", value: selection });
    onwent?.();
  }

  function decide(change: TrackedChange, decision: "Accept" | "Reject"): void {
    document.run({ type: "Decide", value: { scope: change.scope, decision } });
  }

  function goToComment(placed: PlacedComment): void {
    if (!placed.span) return;
    document.input({ type: "Select", value: selectionOf({ type: "Span", value: placed.span })! });
    onwent?.();
  }

  /** Adds the comment being written, if it says something. */
  function add(): void {
    const said = words.trim();
    if (commenting && said !== "") document.run({ type: "AddComment", value: { span: commenting, words: said } });
    cancel();
  }

  function cancel(): void {
    commenting = null;
    words = "";
    onwent?.();
  }

  /** Answers a comment with the words of a field, and empties the field. */
  function reply(placed: PlacedComment, input: HTMLInputElement): void {
    const said = input.value.trim();
    if (said === "") return;
    document.run({ type: "Reply", value: { id: placed.comment.id, words: said } });
    input.value = "";
  }
</script>

{#snippet message(said: Message)}
  <p class="said">{said.text}</p>
  <p class="by">{signed(said)}</p>
{/snippet}

<section class="review" aria-label={say("review.title")}>
  <h2>{say("review.title")}</h2>

  {#if commenting}
    <form
      class="new"
      onsubmit={(event) => {
        event.preventDefault();
        add();
      }}
    >
      <textarea
        bind:this={field}
        bind:value={words}
        rows="3"
        aria-label={say("review.newComment")}
        placeholder={say("review.newComment")}
        onkeydown={(event) => {
          // Enter adds the comment; Shift+Enter starts a new line in it.
          if (event.key === "Enter" && !event.shiftKey) {
            event.preventDefault();
            add();
          } else if (event.key === "Escape") cancel();
        }}
      ></textarea>
      <div class="row">
        <button type="submit">{say("review.add")}</button>
        <button type="button" onclick={cancel}>{say("review.cancel")}</button>
      </div>
    </form>
  {/if}

  {#each review?.comments ?? [] as placed (placed.comment.id)}
    <article class="comment" class:resolved={placed.comment.resolved} aria-label={say("review.comment")}>
      {#if placed.span}
        <button type="button" class="quoted" onclick={() => goToComment(placed)}>“{placed.quoted}”</button>
      {:else}
        <p class="by">{say("review.passageGone")}</p>
      {/if}
      {@render message(placed.comment.note)}
      {#each placed.comment.replies as answer}
        <div class="reply">{@render message(answer)}</div>
      {/each}
      <input
        aria-label={say("review.reply")}
        placeholder={say("review.reply")}
        onkeydown={(event) => {
          if (event.key === "Enter") reply(placed, event.currentTarget);
        }}
      />
      <div class="row">
        <button
          type="button"
          onclick={() =>
            document.run({
              type: "SetResolved",
              value: { id: placed.comment.id, resolved: !placed.comment.resolved },
            })}
        >
          {say(placed.comment.resolved ? "review.reopen" : "review.resolve")}
        </button>
        <button type="button" onclick={() => document.run({ type: "RemoveComment", value: { id: placed.comment.id } })}>
          {say("review.delete")}
        </button>
      </div>
    </article>
  {/each}

  {#each review?.changes ?? [] as change}
    <article class="change" aria-label={say("review.change")}>
      <button type="button" class="quoted" onclick={() => go(change)}>
        <strong>{say(change.revision.change === "Inserted" ? "review.inserted" : "review.deleted")}</strong>
        <span class={change.revision.change.toLowerCase()}>{change.words}</span>
      </button>
      <p class="by">{signed(change.revision)}</p>
      <div class="row">
        <button type="button" onclick={() => decide(change, "Accept")}>{say("review.accept")}</button>
        <button type="button" onclick={() => decide(change, "Reject")}>{say("review.reject")}</button>
      </div>
    </article>
  {/each}

  {#if !commenting && !review?.comments.length && !review?.changes.length}
    <p class="empty">{say("review.empty")}</p>
  {/if}
</section>

<style>
  .review {
    display: flex;
    flex-direction: column;
    gap: 8px;
    height: 100%;
    box-sizing: border-box;
    padding: 10px;
    overflow: auto;
    background: var(--panel);
  }
  h2 {
    margin: 0;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  article,
  .new {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 6px 8px;
    border: 1px solid var(--line);
    border-left: 3px solid var(--note);
    border-radius: var(--radius);
    flex: none;
  }
  article.change {
    border-left-color: var(--warning);
  }
  article.resolved {
    opacity: 0.6;
  }
  p {
    margin: 0;
  }
  .said {
    white-space: pre-wrap;
  }
  .by,
  .empty {
    color: var(--ink-soft);
    font-size: 11px;
  }
  .empty {
    font-size: inherit;
  }
  .reply {
    padding-left: 8px;
    border-left: 2px solid var(--line);
  }
  .quoted {
    border: 0;
    padding: 0;
    background: none;
    text-align: left;
    cursor: pointer;
    color: var(--ink-soft);
    font: inherit;
  }
  .quoted:hover {
    color: var(--ink);
  }
  .quoted strong {
    display: block;
    font-size: 11px;
  }
  .inserted {
    text-decoration: underline;
  }
  .deleted {
    text-decoration: line-through;
  }
  .row {
    display: flex;
    gap: 6px;
  }
  .row button {
    height: 22px;
    padding: 0 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: #1d2230;
    cursor: pointer;
    font: inherit;
  }
  input,
  textarea {
    padding: 4px 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: #1d2230;
    font: inherit;
    resize: vertical;
  }
</style>
