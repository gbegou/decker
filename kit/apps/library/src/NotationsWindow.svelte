<!-- The notations and acronyms of a library file: the same manager as beside a document. -->
<script lang="ts">
  import type { OpenLibrary } from "$ui/library/open.svelte";
  import Notations from "$ui/parts/notations/Notations.svelte";
  import type { LibraryProposal } from "$ui/wire/LibraryProposal";
  import { say } from "$ui/words/words";
  import ExportBox from "./ExportBox.svelte";
  import type { LibraryBackend } from "./backend";
  import type { Tools } from "./tools";

  interface Props {
    backend: LibraryBackend;
    library: OpenLibrary;
    tools: Tools;
  }
  let { backend, library, tools }: Props = $props();

  /** What is being exported: the names listed, and all of them. */
  let exporting: { shown: string[]; all: string[]; groups: [string, string[]][] } | null = $state.raw(null);

  /** What the document chosen uses of them. */
  let used: { name: string; names: string[] } | null = $state.raw(null);
  $effect(() => {
    const target = tools.target;
    let late = false;
    if (!target) used = null;
    else library.usedIn(target.place).then((names) => late || (used = { name: target.name, names }), () => (used = null));
    return () => (late = true);
  });

  /** The name a proposal is about. */
  function nameOf(proposal: LibraryProposal): string {
    return proposal.what.type === "Notation" ? proposal.what.value.entry.name : "";
  }

  function answer(proposal: LibraryProposal, take: boolean): void {
    void tools.run(async () => {
      const { what } = proposal;
      await library.answer(proposal.id, take && what.type === "Notation" ? { type: "Notation", value: what.value.entry } : { type: "Dismiss" });
    });
  }
</script>

{#each library.proposals as proposal (proposal.id)}
  <div class="proposal" role="status">
    <p><strong>{nameOf(proposal)}</strong> · {say("manager.proposed", { by: proposal.by })}{proposal.why ? `: ${proposal.why}` : ""}</p>
    <button type="button" class="main" onclick={() => answer(proposal, true)}>{say("manager.compare.apply")}</button>
    <button type="button" onclick={() => answer(proposal, false)}>{say("manager.compare.dismiss")}</button>
  </div>
{/each}
<Notations
  document={library}
  windowed
  onuse={(names, insert) => void tools.use(names, insert)}
  mayUse={tools.target !== null}
  {used}
  onexport={(shown, all, groups) => (exporting = { shown, all, groups })}
/>
{#if exporting}
  <ExportBox {backend} {library} {...exporting} chosen={[]} {tools} onclose={() => (exporting = null)} />
{/if}

<style>
  .proposal {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    padding: var(--space-4) var(--space-5);
    border-bottom: 1px solid var(--line);
    background: var(--accent-soft);
  }
  .proposal p {
    flex: 1;
  }
</style>
