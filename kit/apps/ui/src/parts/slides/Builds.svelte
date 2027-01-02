<!--
  The builds of the element selected: its steps, one line each ("Click 2 · moves"),
  opened to change when it happens, how, and what it changes; and buttons that add one
  at the click after the last of the slide: appear, disappear, a color of its text,
  a move, a quarter turn. A list, a table or a Typst drawing can come part by part
  (Reveal.svelte). Each change is one command (`AppearNext`, `AddStep`, `ChangeStep`, `RemoveStep`,
  `SetReveal`), so one step of undo.
-->
<script lang="ts">
  import { isStartHide, made, stepWord } from "../../slides/builds";
  import { STEP, stepChanges } from "../../slides/fields";
  import type { Element } from "../../wire/Element";
  import type { Paint } from "../../wire/Paint";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import type { Step } from "../../wire/Step";
  import { say } from "../../words/words";
  import ColorField from "../ColorField.svelte";
  import Fields from "../inspect/Fields.svelte";
  import Reveal from "./Reveal.svelte";

  interface Props {
    element: Element;
    /** How many clicks the slide has now. */
    clicks: number;
    /** Runs a command on the element (it is the one selected). */
    run: (command: SlideCommand) => void;
  }
  let { element, clicks, run }: Props = $props();

  /**
   * The steps with the changes made here, until the session gives them back: a step is sent whole, and a second
   * field typed right after the first would undo it.
   */
  let steps = $derived(element.attrs.steps);
  function changeStep(index: number, step: Step): void {
    steps = steps.with(index, step);
    run({ type: "ChangeStep", value: { index, step } });
  }

  /** The rank of the step opened, if one is. */
  let open = $state<number | null>(null);
  /** The color the emphasis button gives. */
  let emphasis = $state<Paint>({ red: 0xd0, green: 0x30, blue: 0x30 });

  /** Adds a step at the click after the last of the slide. */
  function addNext(step: Step): void {
    run({ type: "AddStep", value: step });
  }
</script>

<fieldset data-builds>
  <legend>{say("inspect.builds")}</legend>
  {#each steps as step, rank}
    {#if !isStartHide(step)}
      <div class="step" data-step={rank}>
        <button type="button" class="line" aria-expanded={open === rank} onclick={() => (open = open === rank ? null : rank)}>
          {say("builds.line", { click: step.at, what: say(stepWord(step)), seconds: step.duration })}
        </button>
        <button type="button" onclick={() => run({ type: "RemoveStep", value: rank })}>{say("inspect.removeBuild")}</button>
      </div>
      {#if open === rank}
        <div class="details" data-step-details={rank}>
          <Fields of={step} groups={STEP} onchange={(changed) => changeStep(rank, changed)} />
          <Fields of={step} groups={stepChanges(step.changes.rect !== null)} onchange={(changed) => changeStep(rank, changed)} />
        </div>
      {/if}
    {/if}
  {:else}
    {#if !element.attrs.reveal}<p>{say("inspect.noBuilds")}</p>{/if}
  {/each}
  <Reveal {element} {clicks} {run} />
  <div class="add">
    <button type="button" class="first" data-build-next onclick={() => run({ type: "AppearNext" })}>{say("appearNext")}</button>
    <button type="button" data-build="disappear" onclick={() => addNext(made.disappear(clicks + 1))}>{say("builds.disappearNext")}</button>
    <button type="button" data-build="move" onclick={() => addNext(made.move(clicks + 1, element.attrs.rect))}>{say("builds.moveNext")}</button>
    <button type="button" data-build="spin" onclick={() => addNext(made.spin(clicks + 1, element.attrs.rotation))}>{say("builds.spinNext")}</button>
    <div class="emphasis">
      <button type="button" data-build="emphasis" onclick={() => addNext(made.emphasis(clicks + 1, emphasis))}>{say("builds.emphasisNext")}</button>
      <ColorField value={emphasis} label={say("builds.emphasisColor")} onchange={(chosen) => (emphasis = chosen)} />
    </div>
  </div>
</fieldset>

<style>
  fieldset {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .step {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .line {
    flex: 1;
    justify-content: flex-start;
    min-width: 0;
    text-align: left;
  }
  .details {
    /* Not a flex column, for its fieldsets: see controls.css. */
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
    padding: 10px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .add {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  /* The buttons fill their lines, so that no edge is ragged. */
  .add button {
    flex: 1 1 auto;
  }
  .add .first,
  .emphasis {
    flex-basis: 100%;
  }
  .emphasis {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  p {
    color: var(--ink-soft);
  }
</style>
