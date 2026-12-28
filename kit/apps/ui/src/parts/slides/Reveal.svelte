<!--
  How an element comes: whole, or part by part, one part a click (a list by paragraph, a
  table by row or column, a Typst drawing by step), and from which click. Shows nothing
  for an element with no such parts (a picture). Each change is one command, `SetReveal`.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import { decimalOf } from "../../document/fields";
  import { revealWays } from "../../slides/builds";
  import { revealClicks } from "../../slides/timeline";
  import type { Element } from "../../wire/Element";
  import type { Reveal } from "../../wire/Reveal";
  import type { RevealBy } from "../../wire/RevealBy";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import { say } from "../../words/words";

  interface Props {
    element: Element;
    /** How many clicks the slide has now: the parts come after them at first. */
    clicks: number;
    /** Runs a command on the element (it is the one selected). */
    run: (command: SlideCommand) => void;
  }
  let { element, clicks, run }: Props = $props();
  const kept = keptFields();

  /** The steps a drawing is given at first. */
  const FIRST_STEPS = 3;

  const ways = $derived(revealWays(element));
  /** How it comes, with the changes made here until the session gives it back: the next one starts from them. */
  let reveal = $derived(element.attrs.reveal);

  /** Sends how it comes. */
  function set(value: Reveal | null): void {
    reveal = value;
    run({ type: "SetReveal", value });
  }

  /** Chooses the parts; "" is whole. */
  function choose(type: string): void {
    const way = ways.find((one) => one === type);
    if (!way) return set(null);
    const by: RevealBy = way === "Steps" ? { type: way, value: FIRST_STEPS } : { type: way };
    set({ by, from: reveal?.from ?? clicks + 1 });
  }

  /** Sends a whole number typed, kept between a least one and 99. */
  function whole(typed: string, least: number, changed: (value: number) => Reveal): boolean {
    const value = decimalOf(typed, { min: least, max: 99 });
    if (typeof value !== "number") return false;
    set(changed(Math.round(value)));
    return true;
  }

  /** Sends the click of each paragraph, typed as "1, 2, 2, 4"; nothing typed is one a click. */
  function eachClick(typed: string): boolean {
    const clicks = typed.split(/[\s,;]+/).filter(Boolean).map(Number);
    if (clicks.some((click) => !Number.isInteger(click) || click < 0 || click > 99)) return false;
    run({ type: "SetRevealClicks", value: clicks });
    return true;
  }
</script>

{#if ways.length > 0}
  <div class="reveal" data-reveal={reveal?.by.type ?? ""}>
    <label>
      <span>{say("reveal.title")}</span>
      <select value={reveal?.by.type ?? ""} data-reveal-by onchange={(event) => choose(event.currentTarget.value)}>
        <option value="">{say("reveal.whole")}</option>
        {#each ways as way}<option value={way}>{say(`reveal.${way}`)}</option>{/each}
      </select>
    </label>
    {#if reveal}
      <label data-tip={say("reveal.fromHint")}>
        <span>{say("reveal.from")}</span>
        <input
          type="number"
          min="0"
          max="99"
          data-reveal-from
          {@attach kept(() => reveal?.from, (typed) => whole(typed, 0, (from) => ({ ...reveal!, from })))}
        />
      </label>
      {#if reveal.by.type === "Paragraphs"}
        <label data-tip={say("reveal.clicksHint")}>
          <span>{say("reveal.clicks")}</span>
          <input type="text" data-reveal-clicks {@attach kept(() => revealClicks(element).join(", "), eachClick)} />
        </label>
      {/if}
      {#if reveal.by.type === "Steps"}
        <label>
          <span>{say("reveal.steps")}</span>
          <input
            type="number"
            min="1"
            max="99"
            data-reveal-steps
            {@attach kept(
              () => (reveal?.by.type === "Steps" ? reveal.by.value : ""),
              (typed) => whole(typed, 1, (value) => ({ ...reveal!, by: { type: "Steps", value } })),
            )}
          />
        </label>
        <p>{say("reveal.stepsHint")}</p>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .reveal {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  span {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  p {
    color: var(--ink-soft);
  }
</style>
