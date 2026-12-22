<!--
  The panel of a layout or a theme being edited, when none of its elements is
  selected: the fonts and colours of its text and its background. A change sends the
  whole layout or theme back (`ChangeLayout`, `ChangeTheme`); its elements are changed
  on the canvas, as those of a slide.
-->
<script lang="ts">
  import type { Container } from "../../wire/Container";
  import type { SlideLayout } from "../../wire/SlideLayout";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import type { Theme } from "../../wire/Theme";
  import { DESIGN } from "../../slides/fields";
  import { say } from "../../words/words";
  import Fields from "../inspect/Fields.svelte";
  import Variables from "./Variables.svelte";

  interface Props {
    /** Which one: a layout or a theme, by name. */
    container: Container;
    /** The layout or the theme, as the presentation has it. */
    design: SlideLayout | Theme;
    /** Runs a command. */
    run: (command: SlideCommand) => void;
  }
  let { container, design, run }: Props = $props();

  /** Sends the changed layout or theme back. */
  function changed(after: SlideLayout | Theme): void {
    if (container.type === "Layout") run({ type: "ChangeLayout", value: { name: design.name, layout: after as SlideLayout } });
    else run({ type: "ChangeTheme", value: { name: design.name, theme: after as Theme } });
  }
</script>

<div class="panel" data-design-panel={design.name}>
  <p class="what">
    {container.type === "Layout" ? say("design.layout") : say("design.theme")}: <strong>{design.name}</strong>
  </p>
  <p class="hint">{say("design.shown", { name: design.name })}</p>
  <Fields of={design} groups={DESIGN} onchange={changed} />
  <Variables {run} />
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  p {
    margin: 0;
  }
  .hint {
    color: var(--ink-soft);
  }
</style>
