<!--
  Sends a picture to the person's library of pictures, with its caption and its credit. When the library has the picture
  already and says something else of it, the person is asked: the library is never changed without a word.
-->
<script lang="ts">
  import type { KeptPicture } from "../../wire/KeptPicture";
  import { say, told } from "../../words/words";
  import { unsentFields } from "../../document/kept.svelte";

  interface Props {
    /** Sends it; `replace` puts what is known here in the place of what the library says. `null` when there is no library. */
    send: (replace: boolean) => Promise<KeptPicture | null>;
  }
  let { send }: Props = $props();
  const unsent = unsentFields();

  let kept: KeptPicture | null = $state(null);
  let failed = $state("");

  async function go(replace: boolean): Promise<void> {
    // What the fields hold goes first: it is what is sent.
    unsent.send();
    failed = "";
    try {
      kept = await send(replace);
    } catch (error) {
      failed = told(error instanceof Error ? error.message : String(error));
    }
  }
</script>

<div class="send">
  {#if kept && kept.differ.length > 0}
    <div class="notice" role="alert">
      <p>{say("picture.differs", { fields: kept.differ.map((field) => say(`picture.field.${field}`)).join(", ") })}</p>
      <button type="button" onclick={() => void go(true)}>{say("picture.replaceThere")}</button>
      <button type="button" onclick={() => (kept = null)}>{say("picture.keepThere")}</button>
    </div>
  {:else}
    <button type="button" onclick={() => void go(false)}>{say("picture.send")}</button>
    {#if kept}<span class="said" role="status">{say(`picture.sent.${kept.how}`)}</span>{/if}
  {/if}
  {#if failed}<p class="failed" role="alert">{failed}</p>{/if}
</div>

<style>
  .send {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .notice {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 8px 10px;
    border-radius: var(--radius);
    background: var(--warning-soft);
  }
  .notice p {
    flex-basis: 100%;
  }
  .said {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .failed {
    color: var(--error);
    font-size: var(--text-small);
  }
</style>
