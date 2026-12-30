<!--
  The panel of the slide shown, when no element of it is selected: its name, its
  layout, its background, its section, the editions it is in, its transition.
-->
<script lang="ts">
  import type { Slide } from "../../wire/Slide";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { placed, slideChanges, slideFields, TRANSITION, type PlacedAttrs } from "../../slides/fields";
  import { ownEditions } from "../../slides/editions";
  import { isOffLayout } from "../../slides/placeholders";
  import { say } from "../../words/words";
  import Fields from "../inspect/Fields.svelte";
  import OnlyInField from "../inspect/OnlyInField.svelte";
  import LayoutChoice from "./LayoutChoice.svelte";

  interface Props {
    slide: Slide;
    /** The presentation, for its layouts and their pictures. */
    presentation: OpenPresentation;
    /** Runs a command on the slide (it is the one shown). */
    run: (command: SlideCommand) => void;
  }
  let { slide, presentation, run }: Props = $props();
  const attrs = $derived(placed(slide.attrs));
  /** The tags to offer. */
  const known = $derived([...new Set(["talk", "handout", ...ownEditions(presentation.model).flatMap((edition) => edition.shows)])]);

  function change(after: PlacedAttrs): void {
    for (const value of slideChanges(attrs, after)) run({ type: "ChangeSlides", value });
  }
</script>

<div class="panel" data-slide-panel={slide.id}>
  <LayoutChoice {presentation} layout={slide.attrs.layout} onchoose={(layout) => run({ type: "UseLayout", value: layout })} />
  {#if isOffLayout(presentation.model, slide)}
    <!-- The layout the slide has, given again: every text goes back to its place. -->
    <button type="button" data-layout-reset onclick={() => run({ type: "UseLayout", value: slide.attrs.layout })}>{say("inspect.resetLayout")}</button>
  {/if}
  <Fields of={attrs} groups={[slideFields(slide.attrs.only)]} onchange={change} />
  <OnlyInField
    only={slide.attrs.only}
    about={`${slide.id}`}
    {known}
    hint={say("only.slideHint")}
    onchange={(value) => run({ type: "ChangeSlides", value: { type: "Only", value } })}
  />
  <Fields of={attrs} groups={TRANSITION} onchange={change} />
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
</style>
