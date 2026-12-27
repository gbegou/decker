<!--
  A bar above the pages for a character format that needs a value: the address of a
  link, the color of the characters, the name of a character style of one's own.

  It shows the value at the selection (the link the caret is in, the color of the
  first character) and applies what the person gives to the selected text; for a link,
  a bare caret inside it is enough (the session takes the whole link).
-->
<script lang="ts">
  import { addressOf, type FormatMode, openable, RED } from "../document/format";
    import type { CharStyle } from "../wire/CharStyle";
  import type { Paint } from "../wire/Paint";
  import type { StyleChange } from "../wire/StyleChange";
  import { say } from "../words/words";
  import Icon from "../icons/Icon.svelte";
  import ColorField from "./ColorField.svelte";

  interface Props {
    /** The style at the selection, as the session last told. */
    style: CharStyle | undefined;
    /** Gives the selected text a style. */
    onchange: (change: StyleChange) => void;
    mode: FormatMode;
    /** Called when the bar is closed: the keyboard goes back to the pages. */
    onclose: () => void;
    /** Opens an address in the browser; without it, links have no Open button. */
    onopen?: (address: string) => void;
  }
  let { style, onchange, mode, onclose, onopen }: Props = $props();

  /** What the field starts with: the value at the selection when the bar opens. */
  function startValue(): string {
    if (mode === "link") return style?.link ?? "";
    return style?.named ?? "";
  }
  // The value at the selection when the bar opens; edited by the person from then on.
  // svelte-ignore state_referenced_locally
  let value = $state(startValue());
  // The color, one of its own or of the theme's.
  // svelte-ignore state_referenced_locally
  let color = $state<Paint>(style?.color ?? RED);
  let field: HTMLInputElement | undefined = $state();

  // The field takes the keyboard as soon as the bar shows.
  $effect(() => field?.focus());

  /** The change the field asks for. */
  function change(): StyleChange {
    if (mode === "link") return { type: "Link", value: addressOf(value) };
    if (mode === "color") return { type: "Color", value: color };
    return { type: "Named", value: value.trim() || null };
  }

  function apply(): void {
    onchange(change());
    onclose();
  }

  /** Takes a color. One of the theme's is meant as it is: it is given at once. */
  function choose(chosen: Paint): void {
    color = chosen;
    if (typeof chosen === "string") apply();
  }

  /** Takes the format away: the link, the color, the style of one's own. */
  function remove(): void {
    const removed: StyleChange =
      mode === "link" ? { type: "Link", value: null } : mode === "color" ? { type: "Color", value: null } : { type: "Named", value: null };
    onchange(removed);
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
    <ColorField bind:field value={color} label={say("format.color")} onchange={choose} onkeydown={keyDown} />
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
  <button type="button" class="quiet icon close" aria-label={say("find.close")} onclick={onclose}><Icon name="close" /></button>
</div>

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px var(--space-5);
    background: var(--panel);
    border-bottom: 1px solid var(--line);
  }
  span {
    color: var(--ink-soft);
  }
  input:not([type]) {
    width: 260px;
  }
  button.close {
    margin-left: auto;
  }
</style>
