<!--
  A drawing of the document, edited in place of the pages: the tools to insert text
  boxes, shapes, arrows, pictures and formulas, the canvas of decker Stage, and the
  panel of the element selected. "Done" saves the drawing and goes back to the text.

  The drawing is a presentation of one slide with a session of its own
  (`OpenPresentation`, a `SlideSource`): the canvas draws it as Stage draws a slide,
  and typing in a box happens on the canvas, as in Stage. While it is open, the keys
  and undo are the drawing's (`drawingCommands.ts`).
-->
<script lang="ts">
  import { onMount } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import { onMac } from "$ui/commands/shortcut";
  import Toolbar from "$ui/parts/Toolbar.svelte";
  import Canvas from "$ui/parts/slides/Canvas.svelte";
  import type { OpenPresentation } from "$ui/slides/open.svelte";
  import { say, told } from "$ui/words/words";
  import DrawingPanel from "./DrawingPanel.svelte";
  import { drawingCommandsOf } from "./drawingCommands";

  interface Props {
    backend: Backend;
    drawing: OpenPresentation;
    /** The person is done: the drawing is to be saved and closed. */
    onclose: () => void;
    /** A key the drawing has no use for. */
    onkey: (event: KeyboardEvent) => void;
  }
  let { backend, drawing, onclose, onkey }: Props = $props();

  /** The canvas, to give it the keyboard. */
  let canvas: Canvas | undefined = $state();

  // The drawing is opened anew for each editing, so the first one is the one for good.
  // svelte-ignore state_referenced_locally
  const commands = drawingCommandsOf(drawing, { insertPicture: () => void insertPicture(), close: () => onclose() });

  /** Asks for a picture, makes it part of the drawing, and puts it in. */
  async function insertPicture(): Promise<void> {
    const path = await backend.choosePicture();
    if (!path) return;
    try {
      const source = await drawing.addPicture(path);
      drawing.run({ type: "InsertElement", value: { what: { type: "Picture", value: { source } }, rect: null } });
    } catch (error) {
      drawing.refused = String(error instanceof Error ? error.message : error);
    }
    canvas?.focus();
  }

  /** Saves over what someone else made of the drawing meanwhile: the person chose so. */
  async function replaceTheirs(): Promise<void> {
    try {
      await drawing.saveOver();
    } catch (error) {
      drawing.refused = String(error instanceof Error ? error.message : error);
    }
  }

  /** The shortcuts of the drawing work in the whole window while it is open. */
  function keyDown(event: KeyboardEvent): void {
    const target = event.target as HTMLElement;
    // The hidden field of the canvas takes the keys of a text: shortcuts work there.
    const inField = target.matches("input, textarea:not(.field), select, [contenteditable=true]");
    if (commands.press(event, onMac(), inField)) event.preventDefault();
    else onkey(event);
  }

  onMount(() => canvas?.focus());
</script>

<svelte:window onkeydown={keyDown} />

<div class="drawing" data-testid="drawing">
  <div class="bar">
    <strong>{say("drawing.title")}</strong>
    <Toolbar {commands} items={["undo", "redo", "|", "bold", "italic", "|"]} />
    <Toolbar
      {commands}
      items={["insertTextBox", "insertRectangle", "insertEllipse", "insertLine", "insertArrow", "insertPicture", "insertFormulaBox", "insertChart", "|", "deleteSelection"]}
    />
    <span class="gap"></span>
    <button type="button" class="main" data-command="closeDrawing" data-tip={commands.explanation("closeDrawing")} onclick={onclose}>
      {say("closeDrawing")}
    </button>
  </div>
  {#if drawing.recovery}
    <div class="question" role="alert">
      {say("recovery.question")}
      <button type="button" onclick={() => drawing.recover(true)}>{say("recovery.take")}</button>
      <button type="button" onclick={() => drawing.recover(false)}>{say("recovery.drop")}</button>
    </div>
  {/if}
  {#if drawing.fileChanged}
    <div class="question" role="alert" data-question="drawing-changed">
      {say("fileChanged.question")}
      <button type="button" data-answer="replace" onclick={() => void replaceTheirs()}>{say("fileChanged.replace")}</button>
      <button type="button" data-answer="reload" onclick={() => drawing.reload()}>{say("outside.reload")}</button>
    </div>
  {/if}
  {#if drawing.refused}
    <div class="question" role="alert">{told(drawing.refused)}</div>
  {/if}
  <div class="middle">
    <main><Canvas bind:this={canvas} source={drawing} zoom={1} /></main>
    <aside><DrawingPanel {drawing} /></aside>
  </div>
</div>

<style>
  .drawing {
    /* Takes all the width of the row it sits in (the pages' place in the editor). */
    flex: 1;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
  }
  .bar {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    padding: 4px var(--space-5);
    background: var(--accent-soft);
    border-bottom: 1px solid var(--line);
  }
  .gap {
    flex: 1;
  }
  .middle {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  main {
    flex: 1;
    min-width: 0;
  }
  aside {
    width: 296px;
    flex: none;
    border-left: 1px solid var(--line);
  }
</style>
