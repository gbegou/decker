<!--
  A layout in a list: its picture, and its name under it. The picture is decoration: what reads
  the screen aloud is told the name.
-->
<script lang="ts">
  import type { Size } from "../../wire/Size";

  interface Props {
    /** What it is called. */
    name: string;
    /** The address of its picture; `null` while it is being drawn, or when it could not be. */
    picture: string | null;
    /** The size of the slides. */
    size: Size;
  }
  let { name, picture, size }: Props = $props();
</script>

<span class="picture" style:aspect-ratio="{size.width} / {size.height}">
  {#if picture}<img src={picture} alt="" draggable="false" data-layout-picture={name} />{/if}
</span>
<span class="name">{name}</span>

<style>
  .picture {
    display: block;
    flex: none;
    width: 100%;
    overflow: hidden;
    border-radius: 2px;
    background: var(--paper);
    box-shadow: var(--shadow-page);
  }
  img {
    display: block;
    width: 100%;
    height: 100%;
  }
  .name {
    overflow: hidden;
    max-width: 100%;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--text-small);
  }
</style>
