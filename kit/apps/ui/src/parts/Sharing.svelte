<!--
  Working with others on the document: where it is shared, "Send" and "Receive
  changes". Shown at the foot of the Versions panel.

  Work goes by turns. A person receives what the others sent (it shows as tracked
  changes under their names), accepts or rejects, and sends the result. The shared
  place is a repository on a git host or a folder everyone reaches; the work is done
  on the Rust side (decker-host, sharing.rs).
-->
<script lang="ts" module>
  import type { Access } from "../wire/Access";

  /**
   * The key last typed for a shared place. It is kept here, outside the component, so
   * that it lasts while the app runs; it is never written anywhere.
   */
  let remembered: Access = { name: "", secret: "" };
</script>

<script lang="ts">
  import type { OpenDocument } from "../document/open.svelte";
  import type { Received } from "../wire/Received";
  import type { VersionList } from "../wire/VersionList";
  import { say } from "../words/words";
  import KeyFields from "./KeyFields.svelte";

  interface Props {
    document: OpenDocument;
    /** The versions and where they are shared; replaced when something here changes them. */
    list: VersionList;
    /** Called when changes were received: the window shows them. */
    onreceived?: () => void;
  }
  let { document, list = $bindable(), onreceived }: Props = $props();

  /** The place being typed, before the document is shared. */
  let place = $state("");
  /** The key for the shared place. */
  let key = $state<Access>({ ...remembered });
  /** What was asked last and needs a key to be tried again. */
  let waiting = $state<"send" | "receive" | null>(null);
  /** What the last thing done here brought. */
  let outcome = $state<"sent" | Received | null>(null);
  /** Why the last thing asked here could not be done. */
  let refused = $state<string | null>(null);
  /** Whether something asked here is being done: the buttons wait. */
  let busy = $state(false);

  /** Does something, and shows why if it cannot be done. */
  async function attempt(work: () => Promise<void>): Promise<void> {
    busy = true;
    refused = null;
    outcome = null;
    try {
      await work();
    } catch (error) {
      refused = error instanceof Error ? error.message : String(error);
    }
    busy = false;
  }

  function share(): void {
    void attempt(async () => {
      list = await document.shareWith(place);
    });
  }

  function send(): void {
    void attempt(async () => {
      const sent = await document.sendVersions(key);
      waiting = sent === "NeedsKey" ? "send" : null;
      if (sent === "NeedsKey") return;
      remembered = { ...key };
      list = sent;
      outcome = "sent";
    });
  }

  function receive(): void {
    void attempt(async () => {
      const received = await document.receiveChanges(key);
      waiting = received === "NeedsKey" ? "receive" : null;
      if (received === "NeedsKey") return;
      remembered = { ...key };
      outcome = received;
      list = (await document.versions()) ?? list;
      if (received.from !== null) onreceived?.();
    });
  }
</script>

<section aria-label={say("sharing.title")}>
  <h2>{say("sharing.title")}</h2>

  {#if list.shared === null}
    <form
      onsubmit={(event) => {
        event.preventDefault();
        share();
      }}
    >
      <input bind:value={place} aria-label={say("sharing.place")} placeholder={say("sharing.place")} />
      <button type="submit" disabled={busy || place.trim() === ""}>{say("sharing.share")}</button>
    </form>
  {:else}
    <p class="soft">{say("sharing.sharedWith")} <span class="place">{list.shared}</span></p>
    {#if waiting}
      <KeyFields bind:key />
    {/if}
    <div class="row">
      {#if waiting}
        <button type="button" disabled={busy} onclick={waiting === "send" ? send : receive}>
          {say("sharing.retry")}
        </button>
      {:else}
        <button type="button" disabled={busy} title={say("sharing.receive.help")} onclick={receive}>
          {say("sharing.receive")}
        </button>
        <button type="button" disabled={busy} title={say("sharing.send.help")} onclick={send}>
          {say("sharing.send")}
        </button>
      {/if}
    </div>
  {/if}

  {#if refused}
    <p class="refused" role="alert">{refused}</p>
  {/if}
  {#if outcome === "sent"}
    <p class="soft" role="status">{say("sharing.sent")}</p>
  {:else if outcome && outcome.from === null}
    <p class="soft" role="status">{say("sharing.nothingNew")}</p>
  {:else if outcome}
    <p role="status">{say("sharing.received")} {outcome.from}. {say("sharing.receivedHow")}</p>
    {#if outcome.conflicts > 0}
      <p class="soft">{say("sharing.conflicts")} {outcome.conflicts}</p>
    {/if}
    {#if outcome.kept.length > 0}
      <p class="soft">{say("sharing.kept")} {outcome.kept.join(", ")}</p>
    {/if}
  {/if}
</section>

<style>
  section,
  form {
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex: none;
  }
  section {
    gap: 8px;
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }
  h2 {
    margin: 0;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  p {
    margin: 0;
  }
  .soft {
    color: var(--ink-soft);
    font-size: 11px;
  }
  .place {
    overflow-wrap: anywhere;
    color: var(--ink);
  }
  .refused {
    color: var(--error, #b3261e);
  }
  .row {
    display: flex;
    gap: 6px;
  }
  button {
    height: 22px;
    padding: 0 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: #1d2230;
    cursor: pointer;
    font: inherit;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  input {
    padding: 4px 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: #1d2230;
    font: inherit;
  }
</style>
