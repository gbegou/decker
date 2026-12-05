<script lang="ts">
  // The bibliography editor: the entries of the deck's .bib file, read and
  // written directly, in the managers' shared window: a list with a search
  // on the left, the selected entry's form on the right (its type's fields
  // first, the required ones marked). Each change is written to the file
  // at once.
  import Plus from "@lucide/svelte/icons/plus";
  import ClipboardPaste from "@lucide/svelte/icons/clipboard-paste";
  import { api, type BibEntry, type BibInfo } from "./api";
  import Manager, { type ManagerItem } from "./Manager.svelte";

  let { onclose, oncite, onstatus, backend = api }: {
    /** The calls that read and write the file: the deck's, or a written document's. */
    backend?: {
      bibInfo: () => Promise<BibInfo>;
      newBibliography: () => Promise<unknown>;
      bibPut: (old: string | null, entry: BibEntry) => Promise<unknown>;
      bibDrop: (key: string) => Promise<unknown>;
      bibMerge: (text: string) => Promise<string[]>;
    };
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
    info = await backend.bibInfo();
    const key = select === undefined ? selected : select;
    const entry = info.entries.find((e) => e.key === key) ?? null;
    selected = entry?.key ?? null;
    // The form is kept while changes of it wait to be written.
    if (!(pending > 0 && draft && entry)) draft = entry ? { kind: entry.kind, key: entry.key, fields: entry.fields.map((f) => ({ ...f })) } : null;
    error = "";
  }
  refresh();

  const field = (e: BibEntry, name: string) => e.fields.find((f) => f.name === name)?.value ?? "";
  const items = $derived.by((): ManagerItem[] | null => {
    if (!info?.file || !info.editable) return null;
    const q = filter.trim().toLowerCase();
    return info.entries
      .filter((e) => !q || [e.key, e.kind, ...e.fields.map((f) => f.value)].join(" ").toLowerCase().includes(q))
      .map((e) => ({
        id: e.key,
        lead: e.author,
        after: field(e, "year") || field(e, "date"),
        title: field(e, "title") || "(no title)",
        note: `${e.key} · ${e.kind}`,
        used: e.cited,
        problems: e.problems,
      }));
  });
  const type = $derived(info?.types.find((t) => t.kind === draft?.kind));
  /** The form's fields: the type's required and usual ones, then the entry's others. */
  const names = $derived.by(() => {
    if (!draft) return [];
    const known = [...(type?.required ?? []), ...(type?.optional ?? [])];
    return [...known, ...draft.fields.map((f) => f.name).filter((n) => !known.includes(n))];
  });

  // Changes are written one after the other, in the order they were made.
  let queue: Promise<void> = Promise.resolve();
  /** Saves of the form waiting for their turn: the form is kept until they are through. */
  let pending = 0;
  function act(f: () => Promise<unknown>, select?: string | null | (() => string | null), done?: () => void) {
    queue = queue.then(async () => {
      try {
        await f();
        done?.();
        await refresh(typeof select === "function" ? select() : select);
      } catch (e) {
        done?.();
        error = String(e);
      }
    });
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
    const form = draft;
    if (!form) return;
    pending++;
    // The form as it is when its turn comes: a change made meanwhile goes with it.
    act(() => backend.bibPut(selected, { ...form, fields: form.fields.filter((f) => f.value.trim() !== "") }), () => form.key.trim(), () => pending--);
  }
  function create() {
    if (!info) return;
    let key = "new", n = 1;
    while (info.entries.some((e) => e.key === key)) key = `new${++n}`;
    act(() => backend.bibPut(null, { kind: "article", key, fields: [] }), key);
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
      const added = await backend.bibMerge(pasted);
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

<Manager title={`Bibliography${info?.file ? ` · ${info.file}` : ""}`} {items} {selected} bind:filter {error} {onclose}
         placeholder="Search: author, title, year, key…" empty="No entry yet: Entry, or Paste BibTeX…" onselect={(key) => refresh(key)}>
  {#snippet blank()}
    {#if !info}
      <p class="muted">Reading…</p>
    {:else if !info.file}
      <p class="muted">The deck has no bibliography yet. Create an empty one here, or import a .bib file from the Typst section of the Slide tab.</p>
      <div><button class="primary" disabled={!info.saved} title={info.saved ? "" : "Save the deck first"} onclick={() => act(backend.newBibliography, null)}>New bibliography</button></div>
    {:else}
      <p class="muted">{info.file} is not a BibTeX (.bib) file: edit it in a text editor.</p>
    {/if}
  {/snippet}
  {#snippet tools()}
    <button onclick={create} title="A new, empty entry"><Plus />Entry</button>
    <button onclick={() => (pasting = !pasting)} title="Add entries from BibTeX text copied from a publisher's site or a search engine"><ClipboardPaste />Paste BibTeX…</button>
  {/snippet}
  {#snippet above()}
    {#if pasting}
      <div class="paste">
        <textarea rows="6" placeholder={"@article{key,\n  author = {…},\n  title = {…},\n}"} bind:value={pasted}></textarea>
        <button class="primary" disabled={!pasted.trim()} onclick={paste}>Add</button>
      </div>
    {/if}
  {/snippet}
  {#snippet form()}
    {#if draft && info}
      {@const current = info.entries.find((e) => e.key === selected)}
      <div class="row">
        <label>type
          <select value={draft.kind} onchange={(e) => { draft!.kind = e.currentTarget.value; save(); }}>
            {#each info.types as t}<option value={t.kind}>{t.kind}</option>{/each}
            {#if !info.types.some((t) => t.kind === draft!.kind)}<option value={draft.kind}>{draft.kind}</option>{/if}
          </select>
        </label>
        <label class="grow key">key
          <input value={draft.key} onchange={(e) => { draft!.key = e.currentTarget.value; save(); }} title="What you type after @ to cite it; changing it updates the deck's citations" />
        </label>
        <button onclick={suggestKey} title="The key from the first author and the year">Auto</button>
      </div>
      <div class="row end">
        <button class="primary" onclick={cite} title="Insert @{selected} where you were typing, or copy it">Cite @{selected}</button>
        <button onclick={() => act(() => backend.bibDrop(selected!), null)} title="Delete this entry from the file">Delete</button>
      </div>
      {#each names as name (name)}
        {@const f = draft.fields.find((x) => x.name === name)}
        <label class="field" class:required={type?.required.includes(name)} class:missing={type?.required.includes(name) && !(f?.value ?? "").trim()}>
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
        <button disabled={!newField.trim()} onclick={addField}><Plus />Field</button>
      </div>
      {#if current?.problems.length}<p class="error problems">{current.problems.join("; ")}</p>{/if}
    {:else}
      <p class="muted">Select an entry to edit it. Changes are written to the file at once.</p>
    {/if}
  {/snippet}
</Manager>

<style>
  .paste { display: flex; gap: 6px; align-items: flex-end; }
  .paste textarea { flex: 1; font-family: ui-monospace, "DejaVu Sans Mono", monospace; font-size: 11px; }
</style>
