<!--
  A bar above the pages for a character format that needs a value: the address of a
  link, the colour of the characters, the name of a character style of one's own.

  It shows the value at the selection (the link the caret is in, the colour of the
  first character) and applies what the person gives to the selected text; for a link,
  a bare caret inside it is enough (the session takes the whole link).
-->
<script lang="ts">
  import { addressOf, type FormatMode, openable, RED } from "../document/format";
  import { colorOf, hexOf } from "../document/fields";
  import type { OpenDocument } from "../document/open.svelte";
  import type { StyleChange } from "../wire/StyleChange";
  import { say } from "../words/words";

  interface Props {
    document: OpenDocument;
    mode: FormatMode;
    /** Called when the bar is closed: the keyboard goes back to the pages. */
    onclose: () => void;
    /** Opens an address in the browser; without it, links have no Open button. */
    onopen?: (address: string) => void;
  }
  let { document, mode, onclose, onopen }: Props = $props();

  const style = $derived(document.shown?.style);
  /** What the field starts with: the value at the selection when the bar opens. */
  function startValue(): string {
    if (mode === "link") return style?.link ?? "";
    if (mode === "color") return hexOf(style?.color ?? RED);
    return style?.named ?? "";
  }
  // The value at the selection when the bar opens; edited by the person from then on.
  // svelte-ignore state_referenced_locally
  let value = $state(startValue());
  let field: HTMLInputElement | undefined = $state();

  // The field takes the keyboard as soon as the bar shows.
  $effect(() => field?.focus());

  /** The change the field asks for; `null` when what is typed is not a value. */
  function change(): StyleChange | null {
    if (mode === "link") return { type: "Link", value: addressOf(value) };
    if (mode === "color") {
      const color = colorOf(value);
      return color ? { type: "Color", value: color } : null;
    }
    return { type: "Named", value: value.trim() || null };
  }

  function apply(): void {
    const asked = change();
    if (asked) document.input({ type: "Style", value: asked });
    onclose();
  }

  /** Takes the format away: the link, the colour, the style of one's own. */
  function remove(): void {
    const removed: StyleChange =
      mode === "link" ? { type: "Link", value: null } : mode === "color" ? { type: "Color", value: null } : { type: "Named", value: null };
    document.input({ type: "Style", value: removed });
    onclose();
  }

  function keyDown(event: KeyboardEvent): void {
    if (event.key === "Enter") {
      event.preventDefault();
      apply();
    } else if (event.key === "Escape") {
      event.preventDefault();
      onclose();
    }
  }

  const titles = { link: "format.link", color: "format.color", named: "format.named" } as const;
  const target = $derived(style?.link ? openable(style.link) : null);
</script>

<div class="bar" role="group" aria-label={say(titles[mode])}>
  <span>{say(titles[mode])}</span>
  {#if mode === "color"}
    <input type="color" bind:this={field} bind:value aria-label={say("format.color")} onkeydown={keyDown} />
  {:else}
    <input
      bind:this={field}
      bind:value
      aria-label={say(titles[mode])}
      placeholder={say(mode === "link" ? "format.linkHint" : "format.namedHint")}
      spellcheck="false"
      onkeydown={keyDown}
    />
  {/if}
  <button type="button" onclick={apply}>{say("format.apply")}</button>
  <button type="button" onclick={remove}>{say(mode === "link" ? "format.removeLink" : "format.remove")}</button>
  {#if mode === "link" && target && onopen}
    <button type="button" onclick={() => onopen(target)}>{say("format.open")}</button>
  {/if}
  <button type="button" class="close" aria-label={say("find.close")} onclick={onclose}>×</button>
</div>

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
  }
  span {
    color: var(--ink-soft);
  }
  input:not([type]) {
    width: 260px;
    height: 24px;
    padding: 0 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--paper-ink);
    font: inherit;
  }
  button {
    height: 24px;
    padding: 0 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--paper-ink);
    cursor: pointer;
  }
  button.close {
    margin-left: auto;
    border: 0;
    background: none;
    color: var(--ink);
  }
</style>
