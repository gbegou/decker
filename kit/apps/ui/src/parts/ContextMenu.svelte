<!--
  A small menu that opens at a point of the window: the one of the right button, of the
  menu key, and of the language shown in the status bar.

  It only draws the lines it is given and tells which one was chosen; what a line does is
  the caller's. The arrow keys move, Enter chooses, Escape and a click elsewhere close it.
-->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { nobodyHasKeyboard } from "../commands/panes";
  import Icon from "../icons/Icon.svelte";
  /** One line of the menu. */
  export interface Line {
    /** What the person reads. */
    label: string;
    /** Said in small beside the label. */
    note?: string;
    /** Does it. The menu closes first. */
    run?: () => void;
    /** Whether the line can be chosen (default: yes). */
    enabled?: boolean;
    /** Whether a thin rule is drawn above the line; the first line has none, as there is nothing to part it from. */
    rule?: boolean;
    /** Whether the line shows as ticked (the language now in force). */
    ticked?: boolean;
    /** A name for tests and for styles. */
    name?: string;
  }

  interface Props {
    /** The lines, in order. */
    lines: Line[];
    /** Where the menu opens: pixels from the top left of the window. */
    x: number;
    y: number;
    /** What the menu is for, for those who cannot see it. */
    label: string;
    /** Called when the menu closes, whether a line was chosen or not. */
    onclose: () => void;
  }
  let { lines, x, y, label, onclose }: Props = $props();

  let box: HTMLUListElement | undefined = $state();
  /** The rank of the line the keys are on. */
  let current = $state(0);
  /** Where the menu really is: moved so that it does not run out of the window. */
  let left = $state(0);
  let top = $state(0);

  // The menu takes the keyboard. What had it gets it back when the menu goes, unless what was chosen
  // gave it to something else.
  onMount(() => {
    const before = document.activeElement;
    return () => void tick().then(() => before instanceof HTMLElement && nobodyHasKeyboard() && before.focus());
  });

  /** The ranks of the lines that can be chosen. */
  const choosable = $derived(lines.flatMap((line, rank) => (line.enabled === false ? [] : [rank])));

  // The menu is put where it was asked, then moved back inside the window if it does not fit.
  $effect(() => {
    if (!box) return;
    const size = box.getBoundingClientRect();
    left = Math.max(4, Math.min(x, window.innerWidth - size.width - 4));
    top = Math.max(4, Math.min(y, window.innerHeight - size.height - 4));
    current = choosable[0] ?? 0;
    box.focus({ preventScroll: true });
  });

  function choose(line: Line): void {
    if (line.enabled === false) return;
    onclose();
    line.run?.();
  }

  function keyDown(event: KeyboardEvent): void {
    const at = choosable.indexOf(current);
    if (event.key === "Escape") onclose();
    else if (event.key === "ArrowDown") current = choosable[(at + 1) % choosable.length] ?? current;
    else if (event.key === "ArrowUp") current = choosable[(at - 1 + choosable.length) % choosable.length] ?? current;
    else if (event.key === "Home") current = choosable[0] ?? current;
    else if (event.key === "End") current = choosable[choosable.length - 1] ?? current;
    else if (event.key === "Enter" || event.key === " ") choose(lines[current]!);
    else if (event.key === "Tab") onclose();
    else return;
    event.preventDefault();
    event.stopPropagation();
  }
</script>

<!-- The veil catches the click that closes the menu, and the right click that would open the
     browser's own. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div
  class="veil"
  onmousedown={onclose}
  oncontextmenu={(event) => {
    event.preventDefault();
    onclose();
  }}
>
  <ul
    bind:this={box}
    class="menu menu-box"
    role="menu"
    tabindex="-1"
    aria-label={label}
    style:left="{left}px"
    style:top="{top}px"
    onkeydown={keyDown}
    onmousedown={(event) => event.stopPropagation()}
  >
    {#each lines as line, rank (rank)}
      {#if line.rule && rank > 0}<li class="rule" role="separator"></li>{/if}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li
        role={line.ticked === undefined ? "menuitem" : "menuitemcheckbox"}
        aria-checked={line.ticked}
        data-line={line.name}
        class:current={rank === current}
        class:ticked={line.ticked}
        aria-disabled={line.enabled === false}
        onmousemove={() => line.enabled !== false && (current = rank)}
        onclick={() => choose(line)}
      >
        <span class="mark">{#if line.ticked}<Icon name="check" />{/if}</span>
        <span>{line.label}</span>
        {#if line.note}<small>{line.note}</small>{/if}
      </li>
    {/each}
  </ul>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: 30;
    padding: 0;
    background: none;
    animation: none;
  }
  .menu {
    position: fixed;
    max-height: calc(100vh - 16px);
    overflow: auto;
    margin: 0;
    list-style: none;
    outline: none;
    font-family: var(--font);
    font-size: var(--text);
    color: var(--ink);
  }
  li[role^="menuitem"] {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 26px;
    box-sizing: border-box;
    padding: 3px 10px 3px 6px;
    border-radius: var(--radius);
    cursor: default;
  }
  li.current {
    background: var(--accent-soft);
  }
  li[aria-disabled="true"] {
    opacity: 0.45;
  }
  small {
    margin-left: auto;
    padding-left: 24px;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .rule {
    height: 1px;
    margin: 4px 6px;
    background: var(--line);
  }
</style>
