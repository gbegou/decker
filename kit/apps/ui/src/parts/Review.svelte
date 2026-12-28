<!--
  The tracked changes and the comments of the document, in a list beside the pages.

  A click on one goes to its place. A change is accepted or rejected, one proposed for the
  layout too, with a page as it would be; a choice between ours and theirs is made (Differences.svelte); a comment is
  answered, marked as dealt with, or deleted. The list itself is worked out on the Rust side (decker-doc, review.rs) and handed over by the window.
-->
<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import { keepKeyboardInCards } from "../commands/cards";
  import type { Backend } from "../backend/backend";
  import { signedOn } from "../document/dates";
  import type { OpenDocument } from "../document/open.svelte";
  import { commentAt, selectionOf } from "../document/review";
  import { layoutInWords } from "../document/proposedFields";
  import { SlideImages } from "../slides/pages";
  import type { Message } from "../wire/Message";
  import type { PageView } from "../wire/PageView";
  import type { PlacedComment } from "../wire/PlacedComment";
  import type { Review } from "../wire/Review";
  import type { Span } from "../wire/Span";
  import type { TrackedChange } from "../wire/TrackedChange";
  import { say } from "../words/words";
  import Differences from "./Differences.svelte";
  import ProposedFields from "./ProposedFields.svelte";

  interface Props {
    document: OpenDocument;
    /** Asks for the pages as they would be. */
    backend: Backend;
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
  let { document, backend, review, commenting = $bindable(), onwent }: Props = $props();

  let panel: HTMLElement | undefined = $state();
  /** The comment of the passage the caret is in: its card is marked, and brought into view. */
  const here = $derived(commentAt(document.shown?.selection, review?.comments ?? []));
  $effect(() => {
    if (here !== null) panel?.querySelector(`[data-comment="${here}"]`)?.scrollIntoView({ block: "nearest" });
  });

  /** A page as it would be, by the change of the layout proposed; one that no longer applies has none. */
  let previews = $state.raw<Record<number, PageView>>({});
  const images = new SlideImages();
  onDestroy(() => images.clear());
  /** How long the pages of a document being typed in wait, in milliseconds: each takes a little of the time of the keys. */
  const PAUSE = 500;
  // Asked again each time the document changes, once the person pauses: the page has what was typed since.
  $effect(() => {
    const [wanted, session] = [review?.layouts ?? [], untrack(() => document.session)];
    let current = true;
    const ask = async () => {
      const found: Record<number, PageView> = {};
      for (const { proposal, stale } of wanted) {
        if (stale) continue;
        const reply = await backend.call({ type: "LayoutProposed", value: { session, proposal: proposal.id } });
        if (!current) return;
        if (reply.type === "LayoutPage" && reply.value) found[proposal.id] = reply.value;
      }
      previews = found;
    };
    const first = untrack(() => Object.keys(previews).length === 0);
    const timer = setTimeout(() => void ask().catch((error: unknown) => console.error(error)), first ? 0 : PAUSE);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });

  /** The words of the comment being written. */
  let words = $state("");
  /** The field of the comment being written, to give it the keyboard. */
  let field: HTMLTextAreaElement | undefined = $state();
  // The field takes the keyboard as soon as it shows.
  $effect(() => {
    if (commenting) field?.focus();
  });

  /** The words of a change; what it is about when it has none that can be seen. */
  function wordsOf(change: TrackedChange): string {
    if (change.words.trim() !== "") return change.words;
    return say(change.words === "" ? "review.noWords" : "review.space");
  }

  function go(change: TrackedChange): void {
    const selection = selectionOf(change.scope);
    if (selection) document.input({ type: "Select", value: selection });
    onwent?.();
  }

  function decide(change: TrackedChange, decision: "Accept" | "Reject"): void {
    document.run({ type: "Decide", value: { scope: change.scope, decision } });
  }

  function decideLayout(id: number, decision: "Accept" | "Reject"): void {
    document.run({ type: "Decide", value: { scope: { type: "Layout", value: id }, decision } });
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
  <p class="by">{signedOn(said)}</p>
{/snippet}

<section class="pane review" bind:this={panel} use:keepKeyboardInCards={onwent} aria-label={say("review.title")}>
  <h2 class="pane-title">{say("review.title")}</h2>

  {#if commenting}
    <form
      class="card new"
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
        <button type="submit" class="main">{say("review.add")}</button>
        <button type="button" onclick={cancel}>{say("review.cancel")}</button>
      </div>
    </form>
  {/if}

  {#each review?.comments ?? [] as placed (placed.comment.id)}
    <article class="card comment" class:resolved={placed.comment.resolved} class:here={here === placed.comment.id} data-comment={placed.comment.id} aria-label={say("review.comment")}>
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

  <Differences {document} differences={review?.differences ?? []} />

  {#each review?.layouts ?? [] as { proposal, stale } (proposal.id)}
    {@const preview = previews[proposal.id]}
    <article class="card change" aria-label={say("review.pagesChanged")} data-layout-proposal={proposal.id}>
      <strong>{say("review.pagesChanged")}</strong>
      <p class="said">{proposal.label}</p>
      <p class="by">{signedOn(proposal)}</p>
      <ProposedFields changes={layoutInWords(proposal.changes)} />
      {#if stale}
        <p class="by">{say("review.stale")}</p>
      {:else if preview}
        <img src={images.of(`layout ${proposal.id}`, preview)} alt={say("review.pageAsProposed")} draggable="false" />
      {/if}
      <div class="row">
        <button type="button" data-decide="Accept" disabled={stale} onclick={() => decideLayout(proposal.id, "Accept")}>{say("review.accept")}</button>
        <button type="button" data-decide="Reject" onclick={() => decideLayout(proposal.id, "Reject")}>{say("review.reject")}</button>
      </div>
    </article>
  {/each}

  {#each review?.changes ?? [] as change}
    <article class="card change" aria-label={say("review.change")}>
      <button type="button" class="quoted" onclick={() => go(change)}>
        <strong>{say(change.revision.change === "Inserted" ? "review.inserted" : "review.deleted")}</strong>
        <span class={change.revision.change.toLowerCase()}>{wordsOf(change)}</span>
      </button>
      <p class="by">{signedOn({ ...change.revision, author: change.revision.author || say("review.noAuthor") })}</p>
      <div class="row">
        <button type="button" onclick={() => decide(change, "Accept")}>{say("review.accept")}</button>
        <button type="button" onclick={() => decide(change, "Reject")}>{say("review.reject")}</button>
      </div>
    </article>
  {/each}

  {#if !commenting && !review?.comments.length && !review?.changes.length && !review?.layouts.length && !review?.differences.length}
    <p class="empty">{say("review.empty")}</p>
  {/if}
</section>

<style>
  .review {
    gap: 8px;
    padding-bottom: 12px;
    overflow: auto;
  }
  article,
  .new {
    border-left: 3px solid var(--note);
  }
  article.change {
    border-left-color: var(--warning);
  }
  article.resolved {
    border-left-color: var(--line);
    color: var(--ink-soft);
  }
  article.here {
    border-left-color: var(--accent);
    background: var(--accent-soft);
  }
  .said {
    white-space: pre-wrap;
  }
  .by,
  .empty {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .empty {
    font-size: inherit;
  }
  .reply {
    padding-left: 8px;
    border-left: 2px solid var(--line);
  }
  .quoted {
    display: block;
    min-height: 0;
    border: 0;
    padding: 0;
    background: none;
    text-align: left;
    color: var(--ink-soft);
  }
  .quoted:hover {
    color: var(--ink);
  }
  .quoted strong {
    display: block;
    font-size: var(--text-small);
  }
  .inserted {
    text-decoration: underline;
  }
  .deleted {
    text-decoration: line-through;
  }
  img {
    width: 100%;
    border: 1px solid var(--line);
    background: white;
  }
  .row {
    display: flex;
    gap: 6px;
  }
  .review > :global(:not(h2)) {
    margin-inline: 12px;
  }
</style>
