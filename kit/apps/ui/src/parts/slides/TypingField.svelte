<!--
  The hidden field of the canvas that receives the keys and the letters while the text of
  an element is typed. It sends each to the session (`source.input`), which moves the caret
  and types; what is typed in the field itself is thrown away.

  It follows the caret on the slide, so that the window of an input method (accents,
  Chinese…) opens next to it. The key that leaves the text (Escape) and those that open the
  menu of the word are told to the canvas.
-->
<script lang="ts">
  import { pressOf } from "../../commands/keyboard";
  import { onMac } from "../../commands/shortcut";
  import { Naming } from "../../document/naming.svelte";
  import type { Line } from "../../document/place";
  import { centerOf, rotated } from "../../slides/geometry";
  import type { SlideSource } from "../../slides/source";
  import { leavesText, typingInputOf } from "../../slides/typing";
  import type { ElementFrame } from "../../wire/ElementFrame";
  import type { ElementId } from "../../wire/ElementId";
  import { say } from "../../words/words";
  import Offers from "../Offers.svelte";

  interface Props {
    source: SlideSource;
    /** The element whose text is typed; `null` when none is: the field waits. */
    editing: ElementId | null;
    /** Its frame. */
    frame: ElementFrame | null;
    /** The pixels of a point of the slide. */
    scale: number;
    /** Whether the field has the keyboard: the caret blinks only then. */
    focused: boolean;
    /** Called for the key that leaves the text. */
    onleave: () => void;
    /** Called for the keys that open the menu of a word (the menu key, Shift+F10). */
    onmenu: () => void;
  }
  let { source, editing, frame, scale, focused = $bindable(), onleave, onmenu }: Props = $props();

  const mac = onMac();
  let field: HTMLTextAreaElement | undefined = $state();
  /** Whether an input method is composing a character (an accent, Chinese…). */
  let composing = false;

  /** What is being named after an `@`, as on the pages of a document. */
  const naming = new Naming(
    async (typed) => (await source.complete?.(typed)) ?? [],
    (back, offer) => source.input({ type: "Complete", value: { back, offer } }),
    (back) => {
      for (let gone = 0; gone < back; gone++) source.input({ type: "Key", value: { key: "Backspace", extend: false, word: false } });
    },
  );
  /** The line of the caret in the window, for the list of offers. */
  let line: Line | null = $state(null);

  /** Starts naming something, as if `@` had been typed: what the Insert menu does. */
  export function name(): void {
    if (editing === null) return;
    focus();
    source.input({ type: "Type", value: "@" });
    naming.begin();
  }

  /** Does what a key asks, after the commands asked before it (see `document/order.ts`). */
  function inOrder(go: () => void, letters = ""): void {
    if (source.order) source.order.send(go, letters);
    else go();
  }

  /** Gives the keyboard to the field. */
  export function focus(): void {
    field?.focus({ preventScroll: true });
  }

  // Typing starts (a new text box, a double click): the keyboard follows.
  $effect(() => {
    // Not from the find bar, which selects one find after the other and keeps the keyboard.
    if (editing !== null && !document.activeElement?.closest("[role=search]")) focus();
  });

  // The field follows the caret.
  $effect(() => {
    const caret = source.text?.element === editing ? source.text?.caret : null;
    if (!field || !caret || !frame) return;
    const at = rotated({ x: caret.x, y: caret.top }, centerOf(frame.rect), frame.rotation);
    field.style.left = `${at.x * scale}px`;
    field.style.top = `${at.y * scale}px`;
    const box = field.getBoundingClientRect();
    line = { left: box.left, top: box.top, bottom: box.top + (caret.bottom - caret.top) * scale };
  });

  // The caret went somewhere else (a click in the text): what was being named is let go.
  $effect(() => {
    if (editing === null) naming.forget();
  });

  /** A key in the text being typed: sent to the session, or Escape, which leaves. */
  function keyInText(event: KeyboardEvent): void {
    if (composing) return;
    if (source.order && naming.answering && naming.waits(event.key)) {
      event.preventDefault();
      event.stopPropagation();
      source.order.after(naming.answering, pressOf(event));
      return;
    }
    if (naming.key(event.key)) {
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
      event.preventDefault();
      event.stopPropagation();
      onmenu();
      return;
    }
    const input = leavesText(event) ? null : typingInputOf(event, mac);
    // The key is the text's: neither the canvas (an arrow would move the box) nor the
    // app (Control with Enter would present) takes it too. Other shortcuts (Mod+B…)
    // go on to the app, which hears them on the whole window.
    // A function key (F7: the next misspelled word) is not the text's: the app takes it.
    const functionKey = /^F\d{1,2}$/.test(event.key);
    if (!functionKey && (input || leavesText(event) || !(event.ctrlKey || event.metaKey))) event.stopPropagation();
    if (leavesText(event)) {
      event.preventDefault();
      onleave();
    } else if (input) {
      event.preventDefault();
      inOrder(() => {
        naming.pressed(event.key);
        source.input(input);
      });
    }
  }

  /** Sends what was typed into the field, and empties it. */
  function typed(): void {
    if (composing || !field || field.value === "") return;
    const letters = field.value;
    inOrder(() => {
      naming.typed(letters);
      source.input({ type: "Type", value: letters });
    }, letters);
    field.value = "";
  }
</script>

<textarea
  class="field"
  bind:this={field}
  data-editing={editing}
  autocomplete="off"
  autocapitalize="off"
  spellcheck="false"
  tabindex={editing === null ? -1 : 0}
  aria-label={say("canvas.editing")}
  onkeydown={keyInText}
  oninput={typed}
  oncompositionstart={() => (composing = true)}
  oncompositionend={() => {
    composing = false;
    typed();
  }}
  onfocus={() => (focused = true)}
  onblur={() => (focused = false)}
></textarea>
{#if line && focused && naming.pending}
  <Offers {naming} {line} citable={source.citable} />
{/if}

<style>
  /* The field is there for the keyboard, not to be seen. */
  .field {
    position: absolute;
    left: 0;
    top: 0;
    width: 1px;
    height: 1em;
    padding: 0;
    border: 0;
    outline: none;
    resize: none;
    overflow: hidden;
    opacity: 0;
    pointer-events: none;
  }
</style>
