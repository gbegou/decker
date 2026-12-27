<!--
  The keywords of a set of entries (the document's or the library's), each with how many entries
  have it: rename one (every entry follows), merge one into another, delete one from all the
  entries, and a hint where two spellings look like one keyword.

  The parent does the changing (the Rust side writes the file); this only asks for it.
-->
<script lang="ts">
  import type { KeywordCount } from "../../wire/KeywordCount";
  import { say } from "../../words/words";

  interface Props {
    rows: KeywordCount[];
    /** Groups of spellings that look like one keyword, the most used first. */
    similar: string[][];
    onrename: (from: string, to: string) => void;
    ondelete: (keyword: string) => void;
    /** Shows the entries that have the keyword. */
    onshow: (keyword: string) => void;
  }
  let { rows, similar, onrename, ondelete, onshow }: Props = $props();

  /** What is being done to a keyword: a rename, a merge or a delete, with what is typed or chosen. */
  let doing: { keyword: string; what: "rename" | "merge" | "delete"; to: string } | null = $state(null);

  const countOf = (keyword: string): number => rows.find((row) => row.keyword === keyword)?.count ?? 0;

  function start(keyword: string, what: "rename" | "merge" | "delete"): void {
    const other = rows.find((row) => row.keyword !== keyword)?.keyword ?? "";
    doing = { keyword, what, to: what === "rename" ? keyword : other };
  }

  function finish(): void {
    if (!doing) return;
    const { keyword, what, to } = doing;
    doing = null;
    if (what === "delete") ondelete(keyword);
    else if (to.trim() !== "" && to.trim() !== keyword) onrename(keyword, to.trim());
  }
</script>

<div class="keywords">
  {#each similar as group (group.join("|"))}
    <p class="hint">
      {say("keywords.similar", { keywords: group.join(", ") })}
      {#each group.slice(1) as other (other)}
        <button type="button" onclick={() => onrename(other, group[0] ?? other)}>
          {say("keywords.mergeSimilar", { other, keyword: group[0] ?? "" })}
        </button>
      {/each}
    </p>
  {/each}
  {#each rows as row (row.keyword)}
    <div class="card row" role="group" aria-label={row.keyword}>
      <strong>{row.keyword}</strong>
      <span class="count">{say("keywords.entries", { count: row.count })}</span>
      <div class="do">
        {#if doing?.keyword === row.keyword}
          {#if doing.what === "delete"}
            <span>{say("keywords.deleteSure", { keyword: row.keyword, count: countOf(row.keyword) })}</span>
            <button type="button" onclick={finish}>{say("keywords.deleteYes")}</button>
          {:else if doing.what === "rename"}
            <input bind:value={doing.to} aria-label={say("keywords.newName", { keyword: row.keyword })} onkeydown={(event) => event.key === "Enter" && finish()} />
            <button type="button" onclick={finish}>{say("keywords.renameDo")}</button>
          {:else}
            <select bind:value={doing.to} aria-label={say("keywords.mergeInto", { keyword: row.keyword })}>
              {#each rows.filter((other) => other.keyword !== row.keyword) as other (other.keyword)}
                <option value={other.keyword}>{other.keyword}</option>
              {/each}
            </select>
            <button type="button" onclick={finish}>{say("keywords.mergeDo")}</button>
          {/if}
          <button type="button" onclick={() => (doing = null)}>{say("keywords.cancel")}</button>
        {:else}
          <button type="button" onclick={() => onshow(row.keyword)}>{say("keywords.show")}</button>
          <button type="button" onclick={() => start(row.keyword, "rename")}>{say("keywords.rename")}</button>
          {#if rows.length > 1}
            <button type="button" onclick={() => start(row.keyword, "merge")}>{say("keywords.merge")}</button>
          {/if}
          <button type="button" onclick={() => start(row.keyword, "delete")}>{say("keywords.delete")}</button>
        {/if}
      </div>
    </div>
  {:else}
    <p class="empty">{say("keywords.none")}</p>
  {/each}
</div>

<style>
  .keywords {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .row {
    flex-direction: row;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
  }
  .count,
  .empty {
    color: var(--ink-soft);
  }
  .count {
    font-size: var(--text-small);
  }
  .hint {
    padding: 8px 10px;
    border-radius: var(--radius);
    background: var(--warning-soft);
    color: var(--ink);
  }
  .count {
    flex: 1;
    min-width: 60px;
  }
  /* What can be done with a keyword, on a line of its own. */
  .do {
    display: flex;
    flex-basis: 100%;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
  }
  .do input,
  .do select {
    flex: 1;
  }
</style>
