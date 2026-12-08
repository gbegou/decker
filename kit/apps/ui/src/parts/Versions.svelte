<!--
  The versions of the document, in a list beside the pages.

  A version keeps the whole folder of the document as it was when the person chose
  "Save a version" (a git commit, made on the Rust side: decker-history). From the
  list, the person compares the document with a version (what changed since shows as
  tracked changes) or goes back to one (the present state is kept as a version first,
  so that nothing is ever lost).
-->
<script lang="ts">
  import type { OpenDocument } from "../document/open.svelte";
  import type { Version } from "../wire/Version";
  import type { VersionList } from "../wire/VersionList";
  import { say } from "../words/words";
  import Sharing from "./Sharing.svelte";

  interface Props {
    document: OpenDocument;
    /** Called after a comparison was asked: the window shows the tracked changes. */
    oncompared?: () => void;
  }
  let { document, oncompared }: Props = $props();

  /** The versions, as the session last listed them. */
  let list = $state<VersionList | null>(null);
  /** What the person writes about the version they are about to save. */
  let note = $state("");
  /** Why the last thing asked here could not be done. */
  let refused = $state<string | null>(null);
  /** Whether something asked here is being done: the buttons wait. */
  let busy = $state(false);

  // The list is read when the panel opens, and again whenever the document gets
  // saved or changed: "is there something to keep" depends on it.
  $effect(() => {
    void document.modified;
    void document.versions().then((found) => (list = found));
  });

  /** Whether a new version would keep something. */
  const worthSaving = $derived(document.modified || (list?.changed ?? true));

  /** Who and when, as one line: "Ana, 8 Dec 2026, 14:30". */
  function signed(version: Version): string {
    const when = new Date(version.date).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
    return [version.author, when].filter((part) => part !== "").join(", ");
  }

  /** Does something that gives a new list, and shows why if it cannot be done. */
  async function attempt(work: () => Promise<VersionList | void>): Promise<void> {
    busy = true;
    refused = null;
    try {
      const fresh = await work();
      if (fresh) list = fresh;
    } catch (error) {
      refused = error instanceof Error ? error.message : String(error);
    }
    busy = false;
  }

  function save(): void {
    void attempt(async () => {
      const fresh = await document.saveVersion(note);
      note = "";
      return fresh;
    });
  }

  function compare(version: Version): void {
    void attempt(() => document.compareWith(version.id)).then(() => {
      if (refused === null) oncompared?.();
    });
  }
</script>

<section class="versions" aria-label={say("versions.title")}>
  <h2>{say("versions.title")}</h2>

  {#if list?.elsewhere}
    <p class="soft">{say("versions.elsewhere")} {list.elsewhere}</p>
  {:else}
    <form
      onsubmit={(event) => {
        event.preventDefault();
        save();
      }}
    >
      <input bind:value={note} aria-label={say("versions.note")} placeholder={say("versions.note")} />
      <button type="submit" disabled={busy || !worthSaving}>{say("versions.save")}</button>
    </form>
    {#if list && list.versions.length > 0 && !worthSaving}
      <p class="soft">{say("versions.upToDate")}</p>
    {/if}
  {/if}

  {#if refused}
    <p class="refused" role="alert">{refused}</p>
  {/if}

  {#each list?.versions ?? [] as version (version.id)}
    <article aria-label={say("versions.version")}>
      <p class="note">{version.note === "" ? say("versions.noNote") : version.note}</p>
      <p class="soft">{signed(version)}</p>
      <div class="row">
        <button type="button" disabled={busy} title={say("versions.compare.help")} onclick={() => compare(version)}>
          {say("versions.compare")}
        </button>
        <button
          type="button"
          disabled={busy}
          title={say("versions.restore.help")}
          onclick={() => attempt(() => document.restoreVersion(version.id))}
        >
          {say("versions.restore")}
        </button>
      </div>
    </article>
  {/each}

  {#if list && list.versions.length === 0 && !list.elsewhere}
    <p class="soft">{say("versions.empty")}</p>
  {/if}

  {#if list && !list.elsewhere}
    <Sharing {document} bind:list onreceived={oncompared} />
  {/if}
</section>

<style>
  .versions {
    display: flex;
    flex-direction: column;
    gap: 8px;
    height: 100%;
    box-sizing: border-box;
    padding: 10px;
    overflow: auto;
    background: var(--panel);
  }
  h2 {
    margin: 0;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  form,
  article {
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex: none;
  }
  article {
    padding: 6px 8px;
    border: 1px solid var(--line);
    border-left: 3px solid var(--accent, var(--note));
    border-radius: var(--radius);
  }
  p {
    margin: 0;
  }
  .note {
    white-space: pre-wrap;
  }
  .soft {
    color: var(--ink-soft);
    font-size: 11px;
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
