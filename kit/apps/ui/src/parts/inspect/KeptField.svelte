<!--
  A field of a panel that loses nothing typed in it. The browser says that a field changed only when the
  person leaves it, and only when its characters are still the ones typed: on a slow machine, the answer to
  a change made a moment before arrives meanwhile, puts the value from before in the field, and what was
  typed is lost without a word. Here what is typed stays until it is sent; it is sent when the person leaves
  the field, and before anything that reads the document (saving, undoing, a version).
-->
<script lang="ts">
  import type { HTMLInputAttributes } from "svelte/elements";
  import type { Unsent } from "../../document/unsent";

  /** How long the value the session gives may still be the one from before what was sent, in milliseconds. */
  const PATIENCE = 2000;

  interface Props extends Omit<HTMLInputAttributes, "value" | "onchange"> {
    /** What the field is about: what is typed goes there, even if the panel shows another by then. */
    of: string;
    /** What the session says it holds. */
    value: string;
    /** The characters in it now, sent or not. */
    text?: string;
    /** The lines it shows, for a text of several lines; a field of one line without it. */
    rows?: number;
    /** The fields of the window that hold something back. */
    unsent: Unsent;
    /** Sends what was typed, with what it is about. */
    onsend: (of: string, text: string) => void;
  }
  let { of, value, text = $bindable(), rows, unsent, onsend, ...rest }: Props = $props();

  // Each answer of the session gives the same name again: only another one is news to what depends on this.
  const about = $derived(of);

  let field: HTMLInputElement | HTMLTextAreaElement | undefined = $state();
  /** What was typed and not sent: the characters, where they go, and what the field had before. */
  let typed: { of: string; text: string; before: string } | null = null;
  /** What was sent, until the session says it back. */
  let sent: string | null = null;
  let patience: ReturnType<typeof setTimeout> | undefined;

  /** Takes note of what was sent, or that nothing is awaited any more. */
  function awaits(words: string | null): void {
    clearTimeout(patience);
    sent = words;
    if (words === null) return;
    // The session may keep other characters (without the spaces around them), or refuse them.
    patience = setTimeout(() => {
      awaits(null);
      show();
    }, PATIENCE);
  }

  /** Sends what was typed, if something was. */
  function send(): void {
    if (typed === null) return;
    const { of: file, text: words, before } = typed;
    typed = null;
    if (words !== before) {
      awaits(words);
      onsend(file, words);
    }
    unsent.noted();
  }

  /**
   * Puts what the session says in the field. A person who has just come in it, with all of it selected, is
   * about to replace it: the new characters are selected too, or what is typed would go after them.
   */
  function fill(into: HTMLInputElement | HTMLTextAreaElement): void {
    const whole = document.activeElement === into && into.selectionStart === 0 && into.selectionEnd === into.value.length;
    into.value = value;
    if (whole) into.select();
  }

  /** Has the field show what the session says, unless it is from before what was typed here. */
  function show(): void {
    if (typed !== null || (sent !== null && sent !== value)) return;
    awaits(null);
    if (field && field.value !== value) fill(field);
    text = value;
  }

  function oninput(event: Event & { currentTarget: HTMLInputElement | HTMLTextAreaElement }): void {
    text = event.currentTarget.value;
    typed = { of: about, text, before: typed?.before ?? sent ?? value };
    unsent.noted();
  }

  // Before the field shows another file, or goes away: what was typed goes where it was typed for.
  $effect(() => {
    void about;
    return () => {
      send();
      awaits(null);
    };
  });
  $effect(() => unsent.hold(send, () => typed !== null));
  $effect(() => {
    void value;
    void about;
    void field;
    show();
  });
</script>

{#if rows === undefined}
  <input bind:this={field} {...rest} {oninput} onchange={send} onblur={send} />
{:else}
  <textarea bind:this={field} {...rest as object} {rows} {oninput} onchange={send} onblur={send}></textarea>
{/if}

<style>
  textarea {
    resize: vertical;
  }
</style>
