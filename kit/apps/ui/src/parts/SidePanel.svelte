<!--
  One panel of the right side of a window, with the button that closes it. How the panels
  share the height is in `controls.css` (`.side-panels`): each takes what it needs, and the
  long ones share what is left.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "../icons/Icon.svelte";
  import { say } from "../words/words";

  interface Props {
    /** The name of the pane, for F6 (see `commands/panes.ts`). */
    name: string;
    /** Hides the panel; the keyboard goes back to the text. */
    onclose: () => void;
    children: Snippet;
  }
  let { name, onclose, children }: Props = $props();
</script>

<div class="side-panel" data-pane={name}>
  {@render children()}
  <!-- After the panel, so that Tab and F6 come to what the panel holds first. -->
  <button type="button" class="quiet icon" data-close-panel data-tip={say("panel.close")} aria-label={say("panel.close")} onclick={onclose}>
    <Icon name="close" />
  </button>
</div>

<style>
  .side-panel {
    position: relative;
    min-height: 0;
  }
  button {
    position: absolute;
    top: 5px;
    right: 12px;
    /* Over the title, which stays when the panel scrolls. */
    z-index: 2;
    background-color: var(--panel);
  }
</style>
