<!--
  The builds of the element selected: when it appears (or changes) as the presenter
  clicks. "Appear at the next click" makes it hidden as the slide comes in and shown
  at the click after the last build of the slide.
-->
<script lang="ts">
  import type { Element } from "../../wire/Element";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import { appearSteps } from "../../slides/present";
  import { say } from "../../words/words";

  interface Props {
    element: Element;
    /** How many clicks the slide has now. */
    clicks: number;
    /** Runs a command on the element (it is the one selected). */
    run: (command: SlideCommand) => void;
  }
  let { element, clicks, run }: Props = $props();

  /** Makes the element appear at the click after the last of the slide. */
  function appearNext(): void {
    const [hide, show] = appearSteps(clicks + 1);
    const hidden = element.attrs.steps.some((step) => step.at === 0 && step.changes.opacity === 0);
    if (!hidden) run({ type: "AddStep", value: hide });
    run({ type: "AddStep", value: show });
  }
</script>

<fieldset>
  <legend>{say("inspect.builds")}</legend>
  {#each element.attrs.steps as step, rank}
    <div class="step" data-step={rank}>
      <span>
        {step.changes.opacity === 1
          ? say("inspect.appears", { click: step.at })
          : say("inspect.changes", { click: step.at })}
      </span>
      <button type="button" onclick={() => run({ type: "RemoveStep", value: rank })}>{say("inspect.removeBuild")}</button>
    </div>
  {:else}
    <p>{say("inspect.noBuilds")}</p>
  {/each}
  <button type="button" data-build-next onclick={appearNext}>{say("inspect.appearNext")}</button>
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
    justify-content: space-between;
    gap: 8px;
  }
  p {
    margin: 0;
    color: var(--ink-soft);
  }
  button {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
    padding: 3px 10px;
    cursor: pointer;
  }
</style>
