<!--
  The versions of a document or a presentation, in a list beside the pages.

  A version keeps the whole folder of the document as it was when the person chose
  "Save version" (a git commit, made on the Rust side: decker-history). From the
  list, the person compares the document with a version (what changed since shows as
  tracked changes) or goes back to one (the present state is kept as a version first,
  so that nothing is ever lost). A presentation has no tracked changes: the window shows the
  slides that changed instead (`oncompare`). Sharing is for documents.
-->
<script lang="ts">
  import type { OpenDocument } from "../document/open.svelte";
  import { signed, type VersionCalls, type Versioned } from "../document/versions";
  import type { Version } from "../wire/Version";
  import type { VersionList } from "../wire/VersionList";
  import { say } from "../words/words";
  import Sharing from "./Sharing.svelte";

  interface Props {
    /** What the versions are of. */
    of: Versioned & { readonly versions: VersionCalls; modified: boolean };
    /** The document they are of, when it is one: its versions are also compared and shared. */
    document?: OpenDocument;
    /** Called after a comparison was asked: the window shows the tracked changes. */
    oncompared?: () => void;
    /** Shows what changed since a version, where that is not in the document itself. */
    oncompare?: (version: Version, versions: Version[]) => void;
    /** Asks the person their name. */
    onsign?: () => void;
  }
  let { of, document, oncompared, oncompare, onsign }: Props = $props();

  /** The versions, as the session last listed them. */
  let list = $state<VersionList | null>(null);
  /** What the person writes about the version they are about to save. */
  let note = $state("");
  /** Why the last thing asked here could not be done. */
  let refused = $state<string | null>(null);
  /** What the last comparison found: the version, and how many changes there are since. */
  let compared = $state<{ id: string; changes: number } | null>(null);
  /** Whether something asked here is being done: the buttons wait. */
  let busy = $state(false);

  // The list is read when the panel opens, and again whenever the document gets
  // saved or changed: "is there something to keep" depends on it.
  $effect(() => {
    void of.modified;
    void of.versions.list().then((found) => (list = found));
  });

  /** Whether a new version would keep something. */
  const worthSaving = $derived(of.modified || (list?.changed ?? true));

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
      const fresh = await of.versions.save(note);
      note = "";
      return fresh;
    });
  }

  function compare(version: Version): void {
    if (!document) {
      oncompare?.(version, list?.versions ?? []);
      return;
    }
    compared = null;
    void attempt(async () => {
      // Tracked changes that were there already are not what this comparison found.
      const listed = async () => (await document.review())?.changes ?? [];
      const before = JSON.stringify(await listed());
      await document.compareWith(version.id);
      const changes = await listed();
      compared = { id: version.id, changes: JSON.stringify(changes) === before ? 0 : changes.length };
    }).then(() => {
      if (compared?.changes) oncompared?.();
    });
  }
</script>

<section class="pane versions" aria-label={say("versions.title")}>
  <h2 class="pane-title">{say("versions.title")}</h2>

  {#if list?.elsewhere}
    <p class="soft">{say("versions.elsewhere", { path: list.elsewhere })}</p>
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
    {#if of.author === "" && onsign}
      <p class="soft">{say("versions.unsigned")} <button type="button" onclick={onsign}>{say("settings")}</button></p>
    {/if}
    {#if list && list.versions.length > 0 && !worthSaving}
      <p class="soft">{say("versions.upToDate")}</p>
    {/if}
  {/if}

  {#if refused}
    <p class="refused" role="alert">{refused}</p>
  {/if}

  {#each list?.versions ?? [] as version (version.id)}
    <article class="card" aria-label={say("versions.version")}>
      <p class="note">{version.note === "" ? say("versions.noNote") : version.note}</p>
      <p class="soft">{signed(version)}</p>
      {#if compared?.id === version.id}
        <p role="status" data-compared>{compared.changes === 0 ? say("versions.same") : say("versions.compared", { count: compared.changes })}</p>
      {/if}
      <div class="row">
        {#if document || oncompare}
          <button type="button" disabled={busy} data-tip={say("versions.compare.help")} onclick={() => compare(version)}>
            {say("versions.compare")}
          </button>
        {/if}
        <button
          type="button"
          disabled={busy}
          data-tip={say(document?.chapter ? "versions.restore.chapter" : "versions.restore.help")}
          onclick={() => attempt(() => of.versions.restore(version.id))}
        >
          {say("versions.restore")}
        </button>
      </div>
    </article>
  {/each}

  {#if list && list.versions.length === 0 && !list.elsewhere}
    <p class="soft">{say("versions.empty")}</p>
  {/if}

  <!-- Changes are received, and sent, for all the chapters: in the main document. -->
  {#if document && !document.chapter && list && !list.elsewhere}
    <Sharing {document} bind:list onreceived={oncompared} />
  {/if}
</section>

<style>
  .versions {
    gap: 8px;
    padding-bottom: 12px;
    overflow: auto;
  }
  form,
  article {
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex: none;
  }
  article {
    border-left: 3px solid var(--accent);
  }
  .note {
    white-space: pre-wrap;
  }
  .soft {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .refused {
    color: var(--error);
  }
  .row {
    display: flex;
    gap: 6px;
  }
  .versions > :global(:not(h2)) {
    margin-inline: 12px;
  }
</style>
