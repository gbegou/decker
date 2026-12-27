<!--
  Working with others on the document: where it is shared, "Send" and "Receive
  changes". Shown at the foot of the Versions panel.

  BibEntryRow goes by turns. A person receives what the others sent (it shows as tracked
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
  import WrappedField from "./WrappedField.svelte";

  interface Props {
    document: OpenDocument;
    /** The versions and where they are shared; replaced when something here changes them. */
    list: VersionList;
    /** Called when changes were received: the window shows them. */
    onreceived?: () => void;
  }
  let { document, list = $bindable(), onreceived }: Props = $props();

  /** The place being typed, before the document is shared; or the one it came with, to be looked at. */
  // svelte-ignore state_referenced_locally
  let place = $state(list.shared ?? "");
  /** Whether the document came with an address nobody here has agreed to. */
  const came = $derived(list.shared !== null && !list.agreed);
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
      list = (await document.versions.list()) ?? list;
      if (received.from !== null) onreceived?.();
    });
  }
</script>

<section aria-label={say("sharing.title")}>
  <h2>{say("sharing.title")}</h2>

  {#if list.shared === null || came}
    {#if came}
      <p class="soft" role="status">{say("sharing.came")}</p>
    {/if}
    <form
      onsubmit={(event) => {
        event.preventDefault();
        share();
      }}
    >
      <!-- All of the address shows: it is to be read before it is agreed to. -->
      <WrappedField
        long={place}
        value={place}
        oninput={(event) => (place = event.currentTarget.value)}
        aria-label={say("sharing.place")}
        placeholder={say("sharing.place")}
        spellcheck="false"
      />
      <button type="submit" disabled={busy || place.trim() === ""}>{say(came ? "sharing.agree" : "sharing.share")}</button>
    </form>
  {:else}
    <p class="soft place">{say("sharing.sharedWith", { place: list.shared })}</p>
    {#if waiting}
      <KeyFields bind:key />
    {/if}
    <div class="row">
      {#if waiting}
        <button type="button" disabled={busy} onclick={waiting === "send" ? send : receive}>
          {say("sharing.retry")}
        </button>
      {:else}
        <button type="button" disabled={busy} data-tip={say("sharing.receive.help")} onclick={receive}>
          {say("sharing.receive")}
        </button>
        <button type="button" disabled={busy} data-tip={say("sharing.send.help")} onclick={send}>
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
    <p role="status">{say("sharing.received", { name: outcome.from ?? "" })}</p>
    {#if outcome.conflicts > 0}
      <p class="soft">
        {say("sharing.conflicts", { count: outcome.conflicts })}
        {#if outcome.conflict_files.length > 0}
          {say("sharing.conflictFiles", { files: outcome.conflict_files.join(", ") })}
        {/if}
      </p>
    {/if}
    {#if outcome.kept.length > 0}
      <p class="soft">{say("sharing.kept", { files: outcome.kept.join(", ") })}</p>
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
  .soft {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .place {
    overflow-wrap: anywhere;
    color: var(--ink);
  }
  .refused {
    color: var(--error);
  }
  .row {
    display: flex;
    gap: 6px;
  }
</style>
