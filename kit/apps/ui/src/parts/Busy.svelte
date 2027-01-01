<!--
  Says what decker is doing for the person, at the bottom of the window, once it has taken half a second:
  what goes faster has its own line that says it is done, and two lines in a blink read as a fault.
-->
<script lang="ts">
  import { onMount } from "svelte";

  interface Props {
    /** What is being done: "Exporting tides.pdf…". */
    text: string;
  }
  let { text }: Props = $props();

  let isLong = $state(false);
  onMount(() => {
    const timer = setTimeout(() => (isLong = true), 500);
    return () => clearTimeout(timer);
  });
</script>

{#if isLong}<div class="toast" role="status" data-busy>{text}</div>{/if}
