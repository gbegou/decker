<!--
  The comments of a presentation and the changes that wait for a decision, in a list beside
  the canvas: the twin of the panel of a document (Review.svelte).

  A change shows the slide as it would be. Accepting makes it, refusing drops it; both are
  steps the person can undo. A click on what a comment is about goes there.
-->
<script lang="ts">
  import { signedOn } from "../../document/dates";
  import { onDestroy, untrack } from "svelte";
  import type { Backend } from "../../backend/backend";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { SlideImages } from "../../slides/pages";
  import { changesInWords, looksOther, slidesUsing, type Shown } from "../../slides/designProposal";
  import { aboutInWords, commentedNow, headline, selectionOn, slideOf } from "../../slides/review";
  import type { CommentId } from "../../wire/CommentId";
  import type { Message } from "../../wire/Message";
  import type { Proposal } from "../../wire/Proposal";
  import type { ReviewCommand } from "../../wire/ReviewCommand";
  import type { SlideId } from "../../wire/SlideId";
  import type { SlidePage } from "../../wire/SlidePage";
  import { say } from "../../words/words";

  interface Props {
    presentation: OpenPresentation;
    /** Asks for the slides as they would be. */
    backend: Backend;
    /** The comment opened from its mark on the slide: its card is shown. */
    opened?: { id: CommentId } | null;
  }
  let { presentation, backend, opened = null }: Props = $props();

  let panel: HTMLElement | undefined = $state();
  $effect(() => {
    if (opened) panel?.querySelector(`[data-comment="${opened.id}"]`)?.scrollIntoView({ block: "nearest" });
  });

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

  /** How many slides are tried for one that a change of the design makes look different. */
  const TRIED = 6;

  /** The slides that may show a proposal: its own, or for a design those that use it, until one looks different. */
  function shownOn(proposal: Proposal): SlideId[] {
    if (proposal.what.type === "Design" && model) {
      return slidesUsing(model, proposal.what.value.name, presentation.shown?.slide ?? null).slice(0, TRIED);
    }
    const slide = slideOf(proposal);
    return slide === null ? [] : [slide];
  }

  // The pictures are asked again each time the presentation changes: what is proposed for a
  // slide is shown with what the person changed since.
  $effect(() => {
    const [wanted, session] = [proposals, presentation.session];
    let current = true;
    void (async () => {
      const found: Record<number, SlidePage> = {};
      for (const proposal of wanted) {
        if (proposal.what.type === "Remove" || proposal.what.type === "Move") continue;
        for (const slide of untrack(() => shownOn(proposal))) {
          const reply = await backend.call({ type: "SlidesProposed", value: { session, slide } });
          if (!current) return;
          if (reply.type !== "SlidesPage" || !reply.value) continue;
          const now = untrack(() => presentation.pages.get(slide));
          const other = now === undefined || looksOther(now.svg, reply.value.page.svg);
          if (other || !(proposal.id in found)) found[proposal.id] = reply.value;
          if (other) break;
        }
      }
      previews = found;
    })().catch((error: unknown) => console.error(error));
    return () => {
      current = false;
    };
  });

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
  <p class="by">{signedOn(said)}</p>
{/snippet}

{#snippet value(shown: Shown)}
  {#if "words" in shown}
    <span>{shown.words}</span>
  {:else}
    {#each shown.colors as color}
      <span class="color" style:background={color} role="img" aria-label={color} data-tip={color}></span>
    {/each}
  {/if}
{/snippet}

<section class="pane review" bind:this={panel} aria-label={say("review.title")}>
  <h2 class="pane-title">{say("review.title")}</h2>

  {#if model}
    {#if proposals.length > 1}
      <div class="row">
        <button type="button" data-decide-all="Accept" onclick={() => decide(null, "Accept")}>{say("review.acceptAll")}</button>
        <button type="button" data-decide-all="Reject" onclick={() => decide(null, "Reject")}>{say("review.rejectAll")}</button>
      </div>
    {/if}
    {#each proposals as proposal (proposal.id)}
      {@const preview = previews[proposal.id]}
      <article class="card change" aria-label={say("review.change")} data-proposal={proposal.what.type}>
        <strong>{headline(model, proposal)}</strong>
        <p class="said">{proposal.label}</p>
        <p class="by">{signedOn(proposal)}</p>
        {#if proposal.what.type === "Design"}
          <ul aria-label={say("review.fieldChanges")} data-design-changes>
            {#each changesInWords(proposal.what.value.changes) as change}
              <li>
                {change.name}: {@render value(change.before)} <span role="img" aria-label={say("review.becomes")}>→</span>
                {@render value(change.to)}
              </li>
            {/each}
          </ul>
        {/if}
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
      <article class="card comment" class:resolved={one.comment.resolved} class:opened={opened?.id === one.comment.id} data-comment={one.comment.id} aria-label={say("review.comment")}>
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
      class="card new"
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
  article.opened {
    border-left-color: var(--accent);
    background: var(--accent-soft);
  }
  .said {
    white-space: pre-wrap;
  }
  ul {
    margin: 0;
    padding-left: 18px;
    overflow-wrap: anywhere;
  }
  .color {
    display: inline-block;
    width: 14px;
    height: 14px;
    border: 1px solid var(--line);
    vertical-align: -2px;
  }
  .by {
    color: var(--ink-soft);
    font-size: var(--text-small);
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
  img {
    width: 100%;
    border: 1px solid var(--line);
  }
  .row {
    display: flex;
    gap: 6px;
  }
  .review > :global(:not(h2)) {
    margin-inline: 12px;
  }
</style>
