<!--
  How an element comes: whole, or part by part, one part a click (a list by paragraph, a
  table by row or column, a Typst drawing by step), and from which click. Shows nothing
  for an element with no such parts (a picture). Each change is one command, `SetReveal`.
-->
<script lang="ts">
  import { revealWays } from "../../slides/builds";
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

  /** The steps a drawing is given at first. */
  const FIRST_STEPS = 3;

  const ways = $derived(revealWays(element));
  const reveal = $derived(element.attrs.reveal);

  /** Sends how it comes. */
  function set(value: Reveal | null): void {
    run({ type: "SetReveal", value });
  }

  /** Chooses the parts; "" is whole. */
  function choose(type: string): void {
    const way = ways.find((one) => one === type);
    if (!way) return set(null);
    const by: RevealBy = way === "Steps" ? { type: way, value: FIRST_STEPS } : { type: way };
    set({ by, from: reveal?.from ?? clicks + 1 });
  }

  /** A whole number typed, kept between two bounds; `null` when it is none. */
  function whole(field: HTMLInputElement): number | null {
    const value = Math.round(field.valueAsNumber);
    return Number.isNaN(value) ? null : Math.min(Number(field.max), Math.max(Number(field.min), value));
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
      <label title={say("reveal.fromHint")}>
        <span>{say("reveal.from")}</span>
        <input
          type="number"
          min="0"
          max="99"
          data-reveal-from
          value={reveal.from}
          onchange={(event) => {
            const from = whole(event.currentTarget);
            if (from !== null) set({ ...reveal, from });
          }}
        />
      </label>
      {#if reveal.by.type === "Steps"}
        <label>
          <span>{say("reveal.steps")}</span>
          <input
            type="number"
            min="1"
            max="99"
            data-reveal-steps
            value={reveal.by.value}
            onchange={(event) => {
              const steps = whole(event.currentTarget);
              if (steps !== null) set({ ...reveal, by: { type: "Steps", value: steps } });
            }}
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
  }
  select,
  input {
    min-width: 0;
    height: 26px;
    padding: 0 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--paper-ink);
    font: inherit;
  }
  p {
    margin: 0;
    color: var(--ink-soft);
  }
</style>
