<!--
  The builds of the element selected: its steps, one line each ("Click 2 · moves"),
  opened to change when it happens, how, and what it changes; and buttons that add one
  at the click after the last of the slide: appear, disappear, a colour of its text,
  a move, a quarter turn. Each change is one command (`AddStep`, `ChangeStep`,
  `RemoveStep`), so one step of undo.
-->
<script lang="ts">
  import type { Rgb } from "../../document/fields";
  import { isStartHide, made, stepWord } from "../../slides/builds";
  import { STEP, stepChanges } from "../../slides/fields";
  import { appearSteps } from "../../slides/present";
  import type { Element } from "../../wire/Element";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import type { Step } from "../../wire/Step";
  import { say } from "../../words/words";
  import Fields from "../inspect/Fields.svelte";

  interface Props {
    element: Element;
    /** How many clicks the slide has now. */
    clicks: number;
    /** Runs a command on the element (it is the one selected). */
    run: (command: SlideCommand) => void;
    /** Shows the slide at a click on the canvas, when the window can. */
    onview?: (click: number) => void;
  }
  let { element, clicks, run, onview }: Props = $props();

  /** The rank of the step opened, if one is. */
  let open = $state<number | null>(null);
  /** The colour the emphasis button gives. */
  let emphasis = $state<Rgb>({ red: 0xd0, green: 0x30, blue: 0x30 });

  /** Makes the element appear at the click after the last of the slide. */
  function appearNext(): void {
    const [hide, show] = appearSteps(clicks + 1);
    const hidden = element.attrs.steps.some(isStartHide);
    if (!hidden) run({ type: "AddStep", value: hide });
    run({ type: "AddStep", value: show });
  }

  /** Adds a step at the click after the last of the slide. */
  function addNext(step: Step): void {
    run({ type: "AddStep", value: step });
  }

  /** The hex of a colour, for the colour field. */
  const hex = (color: Rgb) => `#${[color.red, color.green, color.blue].map((part) => part.toString(16).padStart(2, "0")).join("")}`;
</script>

<fieldset data-builds>
  <legend>{say("inspect.builds")}</legend>
  {#each element.attrs.steps as step, rank}
    {#if !isStartHide(step)}
      <div class="step" data-step={rank}>
        <button type="button" class="line" aria-expanded={open === rank} onclick={() => (open = open === rank ? null : rank)}>
          {say("builds.line", { click: step.at, what: say(stepWord(step)), seconds: step.duration })}
        </button>
        {#if onview}
          <button type="button" title={say("builds.view")} aria-label={say("builds.view")} onclick={() => onview(step.at)}>◉</button>
        {/if}
        <button type="button" onclick={() => run({ type: "RemoveStep", value: rank })}>{say("inspect.removeBuild")}</button>
      </div>
      {#if open === rank}
        <div class="details" data-step-details={rank}>
          <Fields of={step} groups={STEP} onchange={(changed) => run({ type: "ChangeStep", value: { index: rank, step: changed } })} />
          <Fields of={step} groups={stepChanges(step.changes.rect !== null)} onchange={(changed) => run({ type: "ChangeStep", value: { index: rank, step: changed } })} />
        </div>
      {/if}
    {/if}
  {:else}
    <p>{say("inspect.noBuilds")}</p>
  {/each}
  <div class="add">
    <button type="button" data-build-next onclick={appearNext}>{say("inspect.appearNext")}</button>
    <button type="button" data-build="disappear" onclick={() => addNext(made.disappear(clicks + 1))}>{say("builds.disappearNext")}</button>
    <button type="button" data-build="move" onclick={() => addNext(made.move(clicks + 1, element.attrs.rect))}>{say("builds.moveNext")}</button>
    <button type="button" data-build="spin" onclick={() => addNext(made.spin(clicks + 1, element.attrs.rotation))}>{say("builds.spinNext")}</button>
    <span class="emphasis">
      <button type="button" data-build="emphasis" onclick={() => addNext(made.emphasis(clicks + 1, emphasis))}>{say("builds.emphasisNext")}</button>
      <input
        type="color"
        aria-label={say("builds.emphasisColor")}
        value={hex(emphasis)}
        onchange={(event) => {
          const value = event.currentTarget.value;
          emphasis = { red: parseInt(value.slice(1, 3), 16), green: parseInt(value.slice(3, 5), 16), blue: parseInt(value.slice(5, 7), 16) };
        }}
      />
    </span>
  </div>
</fieldset>

<style>
  fieldset {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 0;
    border: 0;
    min-width: 0;
  }
  legend {
    padding: 0;
    margin-bottom: 4px;
    font-weight: 600;
  }
  .step {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .line {
    flex: 1;
    text-align: left;
  }
  .details {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  .add {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .emphasis {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  input[type="color"] {
    width: 28px;
    height: 24px;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  p {
    margin: 0;
    color: var(--ink-soft);
  }
  button {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
    padding: 3px 8px;
    cursor: pointer;
  }
</style>
