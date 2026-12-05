<script lang="ts">
  // The bibliography editor: the entries of the deck's .bib file, read and
  // written directly. A list with a search on the left, the selected
  // entry's form on the right (its type's fields first, the required ones
  // marked). Each change is written to the file at once.
  import { api, type BibEntry, type BibInfo } from "./api";

  let { onclose, oncite, onstatus }: {
    onclose: () => void;
    /** Inserts `@key` where the user was typing; false when nowhere. */
    oncite: (text: string) => boolean;
    onstatus: (text: string) => void;
  } = $props();

  let info = $state<BibInfo | null>(null);
  let filter = $state("");
  /** The key of the entry in the form (as in the file), and its edited copy. */
  let selected = $state<string | null>(null);
  let draft = $state<BibEntry | null>(null);
  let error = $state("");
  let pasting = $state(false);
  let pasted = $state("");
  let newField = $state("");

  async function refresh(select?: string | null) {
    info = await api.bibInfo();
    const key = select === undefined ? selected : select;
    const entry = info.entries.find((e) => e.key === key) ?? null;
    selected = entry?.key ?? null;
    draft = entry ? { kind: entry.kind, key: entry.key, fields: entry.fields.map((f) => ({ ...f })) } : null;
    error = "";
  }
  refresh();

  const field = (e: BibEntry, name: string) => e.fields.find((f) => f.name === name)?.value ?? "";
  const shown = $derived.by(() => {
    if (!info) return [];
    const q = filter.trim().toLowerCase();
    return info.entries.filter((e) => !q || [e.key, e.kind, ...e.fields.map((f) => f.value)].join(" ").toLowerCase().includes(q));
  });
  const type = $derived(info?.types.find((t) => t.kind === draft?.kind));
  /** The form's fields: the type's required and usual ones, then the entry's others. */
  const names = $derived.by(() => {
    if (!draft) return [];
    const known = [...(type?.required ?? []), ...(type?.optional ?? [])];
    return [...known, ...draft.fields.map((f) => f.name).filter((n) => !known.includes(n))];
  });

  async function act(f: () => Promise<unknown>, select?: string | null) {
    try {
      await f();
      await refresh(select);
    } catch (e) {
      error = String(e);
    }
  }

  function setField(name: string, value: string) {
    if (!draft) return;
    const f = draft.fields.find((x) => x.name === name);
    if (f) f.value = value;
    else draft.fields.push({ name, value });
    save();
  }
  /** Writes the form's entry to the file. */
  function save() {
    if (!draft) return;
    const entry = { ...draft, fields: draft.fields.filter((f) => f.value.trim() !== "") };
    act(() => api.bibPut(selected, entry), draft.key.trim());
  }
  function create() {
    if (!info) return;
    let key = "new", n = 1;
    while (info.entries.some((e) => e.key === key)) key = `new${++n}`;
    act(() => api.bibPut(null, { kind: "article", key, fields: [] }), key);
  }
  /** The key from the first author and the year. */
  function suggestKey() {
    if (!draft || !info) return;
    const author = (field(draft, "author") || field(draft, "editor")).split(" and ")[0].trim();
    const family = (author.includes(",") ? author.split(",")[0] : author.split(" ").pop() ?? "").replace(/[^A-Za-z0-9]/g, "");
    const year = (field(draft, "year") || field(draft, "date")).replace(/\D/g, "").slice(0, 4);
    let key = (family.toLowerCase() + year) || "entry";
    for (const c of "abcdefghijklmnopqrstuvwxyz") {
      if (!info.entries.some((e) => e.key === key && e.key !== selected)) break;
      key = family.toLowerCase() + year + c;
    }
    draft.key = key;
    save();
  }
  function addField() {
    const name = newField.trim().toLowerCase();
    if (!draft || !name || draft.fields.some((f) => f.name === name)) return;
    draft.fields.push({ name, value: "" });
    newField = "";
  }
  async function paste() {
    try {
      const added = await api.bibMerge(pasted);
      pasting = false;
      pasted = "";
      onstatus(`Added ${added.join(", ")}`);
      await refresh(added[0]);
    } catch (e) {
      error = String(e);
    }
  }
  function cite() {
    if (!selected) return;
    const text = `@${selected}`;
    if (oncite(text)) onstatus(`Cited ${text}`);
    else navigator.clipboard?.writeText(text).then(() => onstatus(`Copied ${text}: paste it in a text`)).catch(() => {});
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<div class="modal" onclick={onclose} onkeydown={(e) => e.stopPropagation()}>
  <div class="bib" onclick={(e) => e.stopPropagation()}>
    <div class="head">
      <h2>Bibliography{info?.file ? ` · ${info.file}` : ""}</h2>
      <button onclick={onclose}>Close</button>
    </div>
    {#if !info}
      <p class="muted">Reading…</p>
    {:else if !info.file}
      <p class="muted">The deck has no bibliography yet. Create an empty one here, or import a .bib file from the Typst section of the Slide tab.</p>
      <button class="primary" disabled={!info.saved} title={info.saved ? "" : "Save the deck first"} onclick={() => act(api.newBibliography, null)}>New bibliography</button>
      {#if error}<p class="error">{error}</p>{/if}
    {:else if !info.editable}
      <p class="muted">{info.file} is not a BibTeX (.bib) file: edit it in a text editor.</p>
    {:else}
      <div class="tools">
        <input class="search" placeholder="Search: author, title, year, key…" bind:value={filter} />
        <button onclick={create} title="A new, empty entry">+ Entry</button>
        <button onclick={() => (pasting = !pasting)} title="Add entries from BibTeX text copied from a publisher's site or a search engine">Paste BibTeX…</button>
      </div>
      {#if pasting}
        <div class="paste">
          <textarea rows="6" placeholder={"@article{key,\n  author = {…},\n  title = {…},\n}"} bind:value={pasted}></textarea>
          <button class="primary" disabled={!pasted.trim()} onclick={paste}>Add</button>
        </div>
      {/if}
      {#if error}<p class="error">{error}</p>{/if}
      <div class="panes">
        <div class="list" role="listbox" aria-label="Entries">
          {#each shown as e (e.key)}
            <button role="option" aria-selected={e.key === selected} class:on={e.key === selected} onclick={() => refresh(e.key)}
                    title={e.problems.length ? e.problems.join("; ") : e.cited ? "Cited in the deck" : ""}>
              <span class="line"><b>{e.author || "—"}</b> {field(e, "year") || field(e, "date")}{#if e.cited}<span class="cited" title="Cited in the deck">●</span>{/if}{#if e.problems.length}<span class="warn" title={e.problems.join("; ")}>!</span>{/if}</span>
              <span class="title">{field(e, "title") || "(no title)"}</span>
              <span class="key"><code>{e.key}</code> · {e.kind}</span>
            </button>
          {:else}
            <p class="muted">{info.entries.length ? "Nothing matches." : "No entry yet: + Entry, or Paste BibTeX…"}</p>
          {/each}
        </div>
        <div class="form">
          {#if draft}
            {@const current = info.entries.find((e) => e.key === selected)}
            <div class="row">
              <label>type
                <select value={draft.kind} onchange={(e) => { draft!.kind = e.currentTarget.value; save(); }}>
                  {#each info.types as t}<option value={t.kind}>{t.kind}</option>{/each}
                  {#if !info.types.some((t) => t.kind === draft!.kind)}<option value={draft.kind}>{draft.kind}</option>{/if}
                </select>
              </label>
              <label class="grow">key
                <input value={draft.key} onchange={(e) => { draft!.key = e.currentTarget.value; save(); }} title="What you type after @ to cite it; changing it updates the deck's citations" />
              </label>
              <button onclick={suggestKey} title="The key from the first author and the year">Auto</button>
            </div>
            <div class="row end">
              <button class="primary" onclick={cite} title="Insert @{selected} where you were typing, or copy it">Cite @{selected}</button>
              <button onclick={() => act(() => api.bibDrop(selected!), null)} title="Delete this entry from the file">Delete</button>
            </div>
            {#each names as name (name)}
              {@const f = draft.fields.find((x) => x.name === name)}
              <label class:required={type?.required.includes(name)} class:missing={type?.required.includes(name) && !(f?.value ?? "").trim()}>
                {name}{type?.required.includes(name) ? " *" : ""}
                {#if name === "abstract" || name === "note" || (f?.value.length ?? 0) > 90}
                  <textarea rows="3" value={f?.value ?? ""} onchange={(e) => setField(name, e.currentTarget.value)}></textarea>
                {:else}
                  <input value={f?.value ?? ""} onchange={(e) => setField(name, e.currentTarget.value)}
                         placeholder={name === "author" || name === "editor" ? "Family, Given and Family, Given" : name === "pages" ? "12--34" : ""} />
                {/if}
              </label>
            {/each}
            <div class="row">
              <input class="grow" placeholder="another field (doi, url, keywords…)" bind:value={newField} onkeydown={(e) => { if (e.key === "Enter") addField(); }} />
              <button disabled={!newField.trim()} onclick={addField}>+ Field</button>
            </div>
            {#if current?.problems.length}<p class="error">{current.problems.join("; ")}</p>{/if}
          {:else}
            <p class="muted">Select an entry to edit it. Changes are written to the file at once.</p>
          {/if}
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .modal { position: fixed; inset: 0; background: rgba(0,0,0,0.6); display: flex; align-items: center; justify-content: center; z-index: 30; }
  .bib { width: min(1000px, 94vw); height: min(680px, 90vh); background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 14px 16px; display: flex; flex-direction: column; gap: 8px; }
  .head { display: flex; justify-content: space-between; align-items: center; }
  h2 { margin: 0; font-size: 15px; }
  .tools { display: flex; gap: 6px; }
  .search { flex: 1; }
  .paste { display: flex; gap: 6px; align-items: flex-end; }
  .paste textarea { flex: 1; font-family: ui-monospace, "DejaVu Sans Mono", monospace; font-size: 11px; }
  .panes { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(240px, 2fr) 3fr; gap: 12px; }
  .list { overflow-y: auto; display: flex; flex-direction: column; gap: 3px; padding-right: 4px; }
  .list button { display: flex; flex-direction: column; align-items: stretch; text-align: left; gap: 1px; padding: 5px 8px; }
  .list button.on { border-color: var(--accent); }
  .line { display: flex; gap: 6px; align-items: baseline; font-size: 12px; }
  .title { font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .key { font-size: 10px; color: var(--muted); }
  .cited { color: var(--accent); margin-left: auto; font-size: 9px; }
  .warn { color: #e0a23f; font-weight: 700; }
  .cited + .warn { margin-left: 0; }
  .line .warn:not(.cited + .warn) { margin-left: auto; }
  .form { overflow-y: auto; display: flex; flex-direction: column; gap: 6px; padding-right: 4px; }
  .form label { display: flex; flex-direction: column; gap: 2px; font-size: 11px; color: var(--muted); }
  .form label.required { color: var(--fg); }
  .form label.missing input { border-color: #e0a23f; }
  .row { display: flex; gap: 6px; align-items: flex-end; }
  .row.end { justify-content: flex-end; margin-top: 4px; }
  .grow { flex: 1; }
  .muted { color: var(--muted); font-size: 12px; }
  .error { color: #e0703f; font-size: 12px; margin: 0; }
  input, select, textarea { background: var(--bg); color: var(--fg); border: 1px solid var(--border); border-radius: 6px; padding: 4px 6px; font: inherit; font-size: 12px; min-width: 0; }
</style>
