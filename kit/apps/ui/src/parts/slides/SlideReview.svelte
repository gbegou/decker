<!--
  The comments of a presentation and the changes that wait for a decision, in a list beside
  the canvas: the twin of the panel of a document (Review.svelte).

  A change shows the slide as it would be. Accepting makes it, refusing drops it; both are
  steps the person can undo. A click on what a comment is about goes there.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import type { Backend } from "../../backend/backend";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { SlideImages } from "../../slides/pages";
  import { aboutInWords, commentedNow, headline, selectionOn, slideOf } from "../../slides/review";
  import type { Message } from "../../wire/Message";
  import type { Proposal } from "../../wire/Proposal";
  import type { ReviewCommand } from "../../wire/ReviewCommand";
  import type { SlidePage } from "../../wire/SlidePage";
  import { say } from "../../words/words";

  interface Props {
    presentation: OpenPresentation;
    /** Asks for the slides as they would be. */
    backend: Backend;
  }
  let { presentation, backend }: Props = $props();

  const model = $derived(presentation.model);
  const proposals = $derived(model?.review.proposals ?? []);
  const comments = $derived(model?.review.comments ?? []);
  /** What a new comment is about: it follows the selection. */
  const on = $derived(commentedNow(presentation.shown?.selection, presentation.shown?.slide ?? null));

  /** The words of the comment being written. */
  let words = $state("");

  /** The slides as they would be, by proposal; one that cannot be made has none. */
  let previews = $state<Record<number, SlidePage>>({});
  const images = new SlideImages();
  onDestroy(() => images.clear());

  // The pictures are asked again each time the presentation changes: what is proposed for a
  // slide is shown with what the person changed since.
  $effect(() => {
    const [wanted, session] = [proposals, presentation.session];
    let current = true;
    void (async () => {
      const found: Record<number, SlidePage> = {};
      for (const proposal of wanted) {
        if (proposal.what.type === "Remove" || proposal.what.type === "Move") continue;
        const reply = await backend.call({ type: "SlidesProposed", value: { session, slide: slideOf(proposal) } });
        if (!current) return;
        if (reply.type === "SlidesPage" && reply.value) found[proposal.id] = reply.value;
      }
      previews = found;
    })().catch((error: unknown) => console.error(error));
    return () => {
      current = false;
    };
  });

  /** Who and when, as one line: "Ana, 2026-12-07". */
  function signed(by: { author: string; date: string }): string {
    return [by.author, by.date.slice(0, 10)].filter((part) => part !== "").join(", ");
  }

  function run(command: ReviewCommand): void {
    presentation.run({ type: "Review", value: command });
  }

  /** Decides some proposals, or all of them (`null`). */
  function decide(proposals: Proposal[] | null, decision: "Accept" | "Reject"): void {
    run({ type: "Decide", value: { proposals: proposals && proposals.map((one) => one.id), decision } });
  }

  /** Adds the comment being written, if it says something. */
  function add(): void {
    const said = words.trim();
    if (said !== "") run({ type: "Comment", value: { on, words: said } });
    words = "";
  }

  /** Answers a comment with the words of a field, and empties the field. */
  function reply(id: number, input: HTMLInputElement): void {
    const said = input.value.trim();
    if (said !== "") run({ type: "Reply", value: { id, words: said } });
    input.value = "";
  }
</script>

{#snippet message(said: Message)}
  <p class="said">{said.text}</p>
  <p class="by">{signed(said)}</p>
{/snippet}

<section class="review" aria-label={say("review.title")}>
  <h2>{say("review.title")}</h2>

  {#if model}
    {#if proposals.length > 1}
      <div class="row">
        <button type="button" data-decide-all="Accept" onclick={() => decide(null, "Accept")}>{say("review.acceptAll")}</button>
        <button type="button" data-decide-all="Reject" onclick={() => decide(null, "Reject")}>{say("review.rejectAll")}</button>
      </div>
    {/if}
    {#each proposals as proposal (proposal.id)}
      {@const preview = previews[proposal.id]}
      <article class="change" aria-label={say("review.change")} data-proposal={proposal.what.type}>
        <strong>{headline(model, proposal)}</strong>
        <p class="said">{proposal.label}</p>
        <p class="by">{signed(proposal)}</p>
        {#if preview}
          <img src={images.of(preview.slide, preview.page)} alt={say("review.asProposed")} draggable="false" />
        {/if}
        <div class="row">
          <button type="button" data-decide="Accept" onclick={() => decide([proposal], "Accept")}>{say("review.accept")}</button>
          <button type="button" data-decide="Reject" onclick={() => decide([proposal], "Reject")}>{say("review.reject")}</button>
        </div>
      </article>
    {/each}

    {#each comments as one (one.comment.id)}
      {@const place = selectionOn(model, one.on)}
      <article class="comment" class:resolved={one.comment.resolved} aria-label={say("review.comment")}>
        {#if place}
          <button type="button" class="quoted" onclick={() => presentation.select(place)}>{aboutInWords(model, one.on)}</button>
        {:else}
          <p class="by">{aboutInWords(model, one.on)}</p>
        {/if}
        {@render message(one.comment.note)}
        {#each one.comment.replies as answer}
          <div class="reply">{@render message(answer)}</div>
        {/each}
        <input
          aria-label={say("review.reply")}
          placeholder={say("review.reply")}
          onkeydown={(event) => {
            if (event.key === "Enter") reply(one.comment.id, event.currentTarget);
          }}
        />
        <div class="row">
          <button
            type="button"
            onclick={() => run({ type: "SetResolved", value: { id: one.comment.id, resolved: !one.comment.resolved } })}
          >
            {say(one.comment.resolved ? "review.reopen" : "review.resolve")}
          </button>
          <button type="button" onclick={() => run({ type: "RemoveComment", value: { id: one.comment.id } })}>
            {say("review.delete")}
          </button>
        </div>
      </article>
    {/each}

    <form
      class="new"
      onsubmit={(event) => {
        event.preventDefault();
        add();
      }}
    >
      <p class="by">{aboutInWords(model, on)}</p>
      <textarea
        bind:value={words}
        rows="2"
        aria-label={say("review.newSlideComment")}
        placeholder={say("review.newSlideComment")}
        onkeydown={(event) => {
          // Enter adds the comment; Shift+Enter starts a new line in it.
          if (event.key === "Enter" && !event.shiftKey) {
            event.preventDefault();
            add();
          }
        }}
      ></textarea>
      <div class="row"><button type="submit" disabled={words.trim() === ""}>{say("review.add")}</button></div>
    </form>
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
  .by {
    color: var(--ink-soft);
    font-size: 11px;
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
  img {
    width: 100%;
    border: 1px solid var(--line);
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
