<!--
  The text of a text box (or of a shape) being typed, in a plain field laid over the
  box on the canvas.

  The session does not yet say where each letter of a box is on its page, so no caret
  can be drawn in the page itself. The paragraphs are shown here instead, one line a
  paragraph; what the person types is sent after a short pause, and when they leave,
  as `Insert` and `Split` commands on the stretch that changed (see slides/text.ts).
  The words they did not touch keep their styles. Formulas and other atoms show as one
  sign each and are kept where they are.

  Limits: the field is not turned with a turned box, and it shows the words plainly,
  without their styles; the page under it is drawn again once the person leaves.
-->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import type { Element } from "../../wire/Element";
  import type { ElementFrame } from "../../wire/ElementFrame";
  import type { SlidePosition } from "../../wire/SlidePosition";
  import type { TextBody } from "../../wire/TextBody";
  import type { SlideSource } from "../../slides/source";
  import { plainLines, styleAt, styledText, textEdit, type Place } from "../../slides/text";
  import { say } from "../../words/words";

  interface Props {
    source: SlideSource;
    /** The box whose text is typed: a text box or a shape. */
    element: Element;
    /** Where it is on the slide. */
    frame: ElementFrame;
    /** How many pixels a point takes on screen. */
    scale: number;
    /** Called when the person leaves the text (Escape, or a click elsewhere). */
    onleave: () => void;
  }
  let { source, element, frame, scale, onleave }: Props = $props();

  /** How long after the last key what was typed is sent, in milliseconds. */
  const PAUSE = 400;
  /** The size of the letters when the paragraph has none of its own, in points. */
  const USUAL_SIZE = 20;

  /** The body of the box, as it was when the field opened. */
  // The field is made anew for each box (see Canvas.svelte): its first body is its body.
  // svelte-ignore state_referenced_locally
  const body = bodyOf(element);
  /** The lines the session has been sent (or had when the field opened). */
  let sent = plainLines(body);
  let field: HTMLTextAreaElement | undefined = $state();
  let waiting: ReturnType<typeof setTimeout> | undefined;
  /** Whether the person has left: what follows (a blur after Escape) is not sent twice. */
  let left = false;

  /** The text of a text box or a shape (an empty body for other kinds). */
  function bodyOf(of: Element): TextBody {
    if (of.kind.type === "Text" || of.kind.type === "Shape") return of.kind.value.body;
    return { paragraphs: [], align: "Top", shrink: false };
  }

  /** A place in the box as the session names it. */
  function position(place: Place): SlidePosition {
    return { element: element.id, part: { type: "Paragraph", value: place.paragraph }, offset: place.offset };
  }

  /** Sends what changed since the last time, if anything did. */
  function send(): void {
    clearTimeout(waiting);
    waiting = undefined;
    if (!field) return;
    const lines = field.value.split("\n");
    const edit = textEdit(sent, lines);
    if (!edit) return;
    // Letters typed take the style of the letter before them, as the presentation has
    // it now; when what it has is not what was sent yet, plainly.
    const now = source.element(element.id);
    const current = now ? bodyOf(now) : body;
    const fresh = JSON.stringify(plainLines(current)) === JSON.stringify(sent);
    const text = fresh ? (current.paragraphs[edit.from.paragraph]?.text ?? []) : [];
    const style = styleAt(text, edit.from.offset);
    source.select({ type: "Text", value: { from: position(edit.from), to: position(edit.to) } });
    const [first, ...more] = edit.lines;
    const caret = edit.from.paragraph === edit.to.paragraph && edit.from.offset === edit.to.offset;
    // Nothing to type and nothing to take away: only paragraphs to make.
    if (first !== "" || !caret || current.paragraphs.length === 0) source.run({ type: "Insert", value: styledText(first ?? "", style) });
    for (const line of more) {
      source.run({ type: "Split" });
      if (line !== "") source.run({ type: "Insert", value: styledText(line, style) });
    }
    sent = lines;
  }

  /** Sends what is left, and gives the box back to the canvas. */
  function leave(): void {
    if (left) return;
    left = true;
    send();
    onleave();
  }

  function keyDown(event: KeyboardEvent): void {
    // The keys of the text are the field's own; the canvas must not move the box. The
    // shortcuts (with Control or Command) go on to the window: saving works while typing.
    if (!event.ctrlKey && !event.metaKey) event.stopPropagation();
    if (event.key === "Escape") {
      event.preventDefault();
      leave();
    }
  }

  onMount(() => {
    if (!field) return;
    field.value = sent.join("\n");
    field.focus({ preventScroll: true });
    field.setSelectionRange(field.value.length, field.value.length);
    source.holdsUnsent(send);
  });

  onDestroy(() => {
    source.holdsUnsent(null);
    if (!left) send();
  });

  /** The size of the letters on screen, from the first paragraph. */
  const fontSize = $derived((body.paragraphs[0]?.size ?? USUAL_SIZE) * scale);
</script>

<textarea
  class="text"
  bind:this={field}
  data-editing={element.id}
  aria-label={say("canvas.editing")}
  spellcheck="false"
  style:left="{frame.rect.x * scale}px"
  style:top="{frame.rect.y * scale}px"
  style:width="{Math.max(frame.rect.width * scale, 60)}px"
  style:min-height="{Math.max(frame.rect.height * scale, 24)}px"
  style:font-size="{fontSize}px"
  oninput={() => {
    clearTimeout(waiting);
    waiting = setTimeout(send, PAUSE);
  }}
  onkeydown={keyDown}
  onpointerdown={(event) => event.stopPropagation()}
  onblur={leave}
></textarea>

<style>
  .text {
    position: absolute;
    z-index: 3;
    box-sizing: border-box;
    margin: 0;
    padding: 4px 6px;
    border: 1.5px solid var(--accent);
    border-radius: 2px;
    background: var(--paper);
    color: var(--paper-ink);
    font-family: var(--font);
    line-height: 1.25;
    resize: none;
    outline: none;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.18);
  }
</style>
