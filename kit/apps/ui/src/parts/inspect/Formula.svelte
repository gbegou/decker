<!--
  The field where a formula is written, in Typst's math syntax. Used for a formula in
  a line of text and for an equation on its own.

  What is typed is sent after a short pause, so the page shows the formula as it is
  being written: the page is the preview.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import { unsentFields } from "../../document/kept.svelte";
  import { nameBefore, nextChoice } from "../../document/completion";
  import { hasLatex } from "../../document/latex";
  import type { Offer } from "../../wire/Offer";
  import type { Stretch } from "../../slides/formulaLooks";
  import { say } from "../../words/words";
  import FormulaLooks from "./FormulaLooks.svelte";

  interface Props {
    /** The formula as the document has it. */
    source: string;
    /** Called with the formula as typed, after a pause. */
    onchange: (source: string) => void;
    /** Called when the person is done (Enter or Escape). */
    ondone: () => void;
    /** What can complete a name being typed: the notations. Without it, nothing is offered. */
    names?: (typed: string) => Promise<Offer[]>;
    /** Reads a formula written in LaTeX as Typst math; `null` when it cannot. */
    latex?: (source: string) => Promise<string | null>;
    /** The looks to choose, on a slide: a color, and in a line of text whether it is displayed. */
    looks?: "color" | "all";
  }
  let { source, onchange, ondone, names, latex, looks }: Props = $props();

  /** The fields of the window that hold something back: a save sends the formula first. */
  const unsent = unsentFields();
  $effect(() => unsent.hold(send, () => waiting !== undefined));

  /** How long after the last key the formula is sent, in milliseconds. */
  const PAUSE = 200;

  let field: HTMLTextAreaElement | undefined = $state();
  /** What is in the field. It follows the document unless the person is typing. */
  // The first value is the formula of the document; the effect below keeps it so.
  // svelte-ignore state_referenced_locally
  let typed = $state(source);
  /** What is selected in the field: the part that takes a color. */
  let selected: Stretch = $state.raw({ start: 0, end: 0 });
  const noteSelected = () => field && (selected = { start: field.selectionStart, end: field.selectionEnd });
  let waiting: ReturnType<typeof setTimeout> | undefined;
  /** Whether the field was taken away. */
  let gone = false;

  // The formula changed in the document (an undo, another formula selected): the
  // field shows it, unless this very text is on its way there.
  $effect(() => {
    if (waiting === undefined) typed = source;
  });

  /** Sends what was typed now, if it was not sent yet. */
  function send(): void {
    if (waiting === undefined) return;
    clearTimeout(waiting);
    waiting = undefined;
    // An empty formula cannot be written in the document: it is kept until there
    // is something in it.
    if (typed.trim() !== "") onchange(typed);
    unsent.noted();
  }

  /**
   * Sends what is in the field, as the person leaves it. LaTeX, typed by habit or pasted, is
   * first read as Typst math; while the answer is awaited `waiting` stays set, so that an older
   * formula coming back from the document does not replace what is in the field.
   */
  async function finish(): Promise<void> {
    if (!latex || !hasLatex(typed)) return send();
    clearTimeout(waiting);
    const held = (waiting = setTimeout(() => {}, 0));
    const [asked, now] = [typed, await latex(typed)];
    // More was typed since, or the panel now shows another formula: what is there is sent as it is.
    if (gone || waiting !== held) return;
    if (now !== null && typed === asked) typed = now;
    send();
  }

  /** Puts in a formula whose look was changed. */
  function looked(changed: string): void {
    typed = changed;
    selected = { start: changed.length, end: changed.length };
    clearTimeout(waiting);
    waiting = setTimeout(send, 0);
  }

  function changed(): void {
    noteSelected();
    clearTimeout(waiting);
    waiting = setTimeout(send, PAUSE);
    unsent.noted();
    void offer();
  }

  /** The notations that fit the name before the caret, and the rank of the one Tab takes. */
  let offers: Offer[] = $state([]);
  let chosen = $state(0);
  /** Whether the arrows chose one: only then does Enter take it, as it also ends the formula. */
  let moved = $state(false);

  /** Asks which notations the name before the caret can be the start of. */
  async function offer(): Promise<void> {
    const name = field ? nameBefore(typed, field.selectionStart) : "";
    const found = names && name !== "" ? await names(name) : [];
    // An answer that comes after more was typed is out of date.
    if (!field || nameBefore(typed, field.selectionStart) !== name) return;
    // A name already whole has nothing to complete.
    offers = found.some((one) => one.candidate.insert === name) ? [] : found.slice(0, 8);
    chosen = 0;
    moved = false;
  }

  /** Puts the notation in the place of the start of its name. */
  function accept(one: Offer): void {
    if (!field) return;
    const caret = field.selectionStart;
    const start = caret - nameBefore(typed, caret).length;
    field.setRangeText(one.candidate.insert, start, caret, "end");
    typed = field.value;
    offers = [];
    field.focus();
    clearTimeout(waiting);
    waiting = setTimeout(send, 0);
  }

  function keyDown(event: KeyboardEvent): void {
    if (offers.length > 0) {
      const one = offers[chosen];
      const takes = event.key === "Tab" || (event.key === "Enter" && moved);
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        chosen = moved ? nextChoice(chosen, event.key, offers.length) : event.key === "ArrowUp" ? offers.length - 1 : 0;
        moved = true;
        return;
      }
      if (takes && one) {
        event.preventDefault();
        accept(one);
        return;
      }
      if (event.key === "Escape") {
        event.preventDefault();
        offers = [];
        return;
      }
    }
    // Enter ends the formula; with Shift it is a new line in the field.
    if ((event.key === "Enter" && !event.shiftKey) || event.key === "Escape") {
      event.preventDefault();
      void finish().then(ondone);
    }
  }

  /** Gives the keyboard to the field, with its content selected: typing replaces it. */
  export function focus(): void {
    field?.focus();
    field?.select();
  }

  onDestroy(() => {
    send();
    gone = true;
  });
</script>

<label>
  <span>{say("formula.title")}</span>
  <textarea
    class="code wraps"
    bind:this={field}
    bind:value={typed}
    rows="3"
    spellcheck="false"
    autocapitalize="off"
    oninput={changed}
    onkeydown={keyDown}
    onselect={noteSelected}
    onkeyup={noteSelected}
    onpointerup={noteSelected}
    onpaste={() => setTimeout(() => void finish())}
    onblur={() => {
      void finish();
      offers = [];
    }}
    aria-describedby="formula-hint"
  ></textarea>
  {#if offers.length > 0}
    <ul role="listbox" aria-label={say("formula.names")}>
      {#each offers as one, rank}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          role="option"
          aria-selected={rank === chosen}
          class:chosen={rank === chosen}
          onmousedown={(event) => event.preventDefault()}
          onclick={() => accept(one)}
        >
          <b>{one.candidate.label}</b> <span class="detail">{one.candidate.detail}</span>
        </li>
      {/each}
    </ul>
  {/if}
  <small id="formula-hint">{say(offers.length > 0 ? "formula.takeName" : "formula.hint")}</small>
</label>
{#if looks}
  <FormulaLooks source={typed} {selected} displays={looks === "all"} onchange={looked} />
{/if}

<style>
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  span {
    font-size: var(--text-small);
  }
  ul {
    margin: 0;
    padding: 4px;
    list-style: none;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
  }
  li {
    padding: 2px 6px;
    cursor: default;
    border-radius: var(--radius);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  li.chosen {
    background: var(--accent-soft);
  }
  .detail {
    font-weight: normal;
    color: var(--ink-soft);
  }
  small {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
</style>
