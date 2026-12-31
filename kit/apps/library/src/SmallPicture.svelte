<!--
  A picture of the library drawn small. It is asked for only once it comes in sight: a library may have hundreds.
-->
<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import type { OpenLibrary } from "$ui/library/open.svelte";
  import { say } from "$ui/words/words";

  interface Props {
    library: OpenLibrary;
    file: string;
    /** Whether the file is not in the folder. */
    missing: boolean;
    /** Whether it is the one beside the fields, which is taller. */
    large?: boolean;
  }
  let { library, file, missing, large = false }: Props = $props();

  let address: string | null = $state(null);
  let seen = $state(false);

  /** Notes when the frame comes in sight, once. */
  const inSight: Attachment = (frame) => {
    const watch = new IntersectionObserver((entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      seen = true;
      watch.disconnect();
    });
    watch.observe(frame);
    return () => watch.disconnect();
  };

  $effect(() => {
    // Drawn again when the library changed: the file may have been written anew. The host keeps what it drew.
    void library.revision;
    if (!seen || missing) return;
    let late = false;
    library.smallPicture(file).then(
      (drawn) => late || (address = drawn),
      () => late || (address = null),
    );
    return () => (late = true);
  });
</script>

<span class="frame" class:large {@attach inSight}>
  {#if missing}
    <span class="missing">{say("pictures.missing")}</span>
  {:else if address}
    <!-- The caption beside it says what it is. -->
    <img src={address} alt="" draggable="false" />
  {/if}
</span>

<style>
  .frame {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 96px;
    overflow: hidden;
    border-radius: var(--radius);
    /* Under every theme: most pictures are made for a white page. */
    background: var(--paper);
  }
  .large {
    height: 200px;
  }
  img {
    max-width: 100%;
    max-height: 100%;
  }
  .missing {
    color: var(--error);
    font-size: var(--text-small);
  }
</style>
