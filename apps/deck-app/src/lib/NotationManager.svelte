<script lang="ts">
  // The notation manager: the deck's notations, acronyms, abbreviations and
  // styles, created and edited in the managers' shared window, with their
  // groups and languages. Each valid change is applied at once (and can be
  // undone with the deck); an invalid one says why and stays in the form.
  import Plus from "@lucide/svelte/icons/plus";
  import X from "@lucide/svelte/icons/x";
  import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
  import { api, type NotationEdit, type NAcronym, type NEntry, type NGroup, type NotationSet, type Rendered, type Translated } from "./api";
  import Manager, { type ManagerItem } from "./Manager.svelte";

  let { onclose, oninsert, onstatus, onimport, backend = api }: {
    onclose: () => void;
    /** Inserts text where the user was typing; false when nowhere. */
    oninsert: (text: string) => boolean;
    onstatus: (text: string) => void;
    /** Asks for a notation file to import. */
    onimport: () => void;
    /** Where the notations live: the deck (default) or a written document. */
    backend?: Pick<typeof api, "notationsData" | "previewMath" | "exportNotations" | "importLatexNotations"> & {
      editNotations: (edit: NotationEdit) => Promise<unknown>;
      newNotations: () => Promise<unknown>;
    };
  } = $props();

  let set = $state<NotationSet | null>(null);
  let loaded = $state(false);
  let used = $state<string[]>([]);
  let filter = $state("");
  let selected = $state<string | null>(null);
  let draft = $state<NEntry | null>(null);
  let error = $state("");
  let structure = $state(false);
  let preview = $state("");
  let newGroup = $state("");

  const clone = <T,>(v: T): T => JSON.parse(JSON.stringify(v));
  function entries(s: NotationSet): NEntry[] {
    return [
      ...s.notations.map((n) => ({ kind: "notation" as const, ...n })),
      ...s.acronyms.map((a) => ({ kind: "acronym" as const, ...a })),
      ...s.styles.map((x) => ({ kind: "style" as const, ...x })),
    ];
  }

  async function refresh(select?: string | null) {
    const data = await backend.notationsData();
    set = data.set;
    used = data.used;
    loaded = true;
    const name = select === undefined ? selected : select;
    const entry = set ? entries(set).find((e) => e.name === name) ?? null : null;
    selected = entry?.name ?? null;
    // The form is kept while changes of it wait to be applied.
    if (!(pending > 0 && draft && entry)) draft = entry ? clone(entry) : null;
    error = "";
    showPreview();
  }
  refresh();

  /** The selected notation, typeset with the deck's notations. */
  function showPreview() {
    const e = draft;
    preview = "";
    if (!e || e.kind === "acronym") return;
    const args = e.kind === "style" ? 1 : e.arguments;
    const source = args ? `${e.name}(${Array(args).fill("x").join(", ")})` : e.name;
    backend.previewMath(source).then((svg) => { if (draft?.name === e.name) preview = svg; }).catch(() => {});
  }

  const lang = $derived(set?.languages[0] ?? "en");
  const text = (t: Translated, l = lang) => t.find(([k]) => k === l)?.[1].typst ?? "";
  const items = $derived.by((): ManagerItem[] | null => {
    if (!set) return null;
    const q = filter.trim().toLowerCase();
    const titles: Record<string, string> = { notation: "Notations", acronym: "Acronyms and abbreviations", style: "Styles" };
    let last = "";
    return entries(set)
      .filter((e) => !q || JSON.stringify(e).toLowerCase().includes(q))
      .map((e) => {
        const heading = e.kind !== last ? titles[e.kind] : undefined;
        last = e.kind;
        if (e.kind === "notation") return { id: e.name, heading, lead: e.name, after: e.symbol.typst, title: text(e.description) || "(no description)", note: [e.group, ...e.tags.map((t) => `#${t}`)].filter(Boolean).join(" · ") };
        if (e.kind === "acronym") return { id: e.name, heading, lead: e.name, after: text(e.short), title: text(e.long), note: [e.abbreviation ? "abbreviation" : "acronym", e.group].filter(Boolean).join(" · "), used: used.includes(e.name) };
        return { id: e.name, heading, lead: e.name, after: e.template.typst, title: text(e.description) || "style" };
      });
  });

  // Edits are applied one after the other, in the order they were made:
  // two quick changes must not overtake each other.
  let queue: Promise<void> = Promise.resolve();
  /** Saves of the form waiting for their turn: the form is kept until they are through. */
  let pending = 0;
  function apply(edit: () => Parameters<typeof api.editNotations>[0], select?: () => string | null | undefined, done?: () => void) {
    queue = queue.then(async () => {
      try {
        await backend.editNotations(edit());
        done?.();
        await refresh(select?.());
      } catch (e) {
        done?.();
        error = String(e);
      }
    });
  }
  /** Applies the form's entry, as it is when its turn comes: a change made
      while another was being applied goes with it. */
  function save() {
    const form = draft;
    if (!form) return;
    pending++;
    apply(() => ({ op: "put", old: selected, entry: clone(form) }), () => form.name.trim(), () => pending--);
  }
  function freeName(base: string): string {
    const names = set ? entries(set).map((e) => e.name) : [];
    let name = base;
    for (const c of "bcdefghijklmnopqrstuvwxyz") {
      if (!names.includes(name)) break;
      name = base + c;
    }
    return name;
  }
  function create(kind: "notation" | "acronym" | "abbreviation" | "style") {
    const name = freeName(kind === "notation" ? "symbol" : kind === "style" ? "style" : "acronym");
    const one = (t: string): Translated => [[lang, { latex: t, typst: t }]];
    const entry: NEntry =
      kind === "notation" ? { kind, name, group: "", style: "", arguments: 0, sort: "", tags: [], symbol: { latex: "x", typst: "x" }, description: [], units: { latex: "", typst: "" } }
      : kind === "style" ? { kind, name, template: { latex: "#1", typst: "#1" }, description: [] }
      : { kind: "acronym", name, group: "", sort: "", tags: [], short: one("ABC"), long: one("a long form"), description: [], abbreviation: kind === "abbreviation" };
    apply(() => ({ op: "put", old: null, entry }), () => name);
  }

  /** A text per format: typing the Typst side carries the LaTeX side along while they are the same. */
  function setRendered(r: Rendered, which: "typst" | "latex", value: string) {
    if (which === "typst" && r.latex === r.typst) r.latex = value;
    r[which] = value;
    save();
  }
  function setTranslated(t: Translated, l: string, which: "typst" | "latex", value: string) {
    let r = t.find(([k]) => k === l)?.[1];
    if (!r) {
      r = { latex: "", typst: "" };
      t.push([l, r]);
    }
    if (which === "typst" && r.latex === r.typst) r.latex = value;
    r[which] = value;
    save();
  }
  const of = (t: Translated, l: string): Rendered => t.find(([k]) => k === l)?.[1] ?? { latex: "", typst: "" };

  function insert() {
    if (!draft || draft.kind === "style") return;
    const call = draft.kind === "notation" && draft.arguments ? `${draft.name}(${Array(draft.arguments).fill("x").join(", ")})` : draft.name;
    const t = draft.kind === "notation" ? `$${call}$` : `@${draft.name}`;
    if (oninsert(t)) onstatus(`Inserted ${t}`);
    else navigator.clipboard?.writeText(t).then(() => onstatus(`Copied ${t}: paste it in a text`)).catch(() => {});
  }
  /** The file's extension chooses what is written: the notation file, LaTeX or Typst. */
  async function exportFile() {
    const picked = await saveDialog({
      defaultPath: "notations.toml",
      filters: [
        { name: "Notation file", extensions: ["toml"] },
        { name: "LaTeX (\\input in the preamble)", extensions: ["tex"] },
        { name: "Typst module", extensions: ["typ"] },
      ],
    });
    if (!picked) return;
    try {
      await backend.exportNotations(picked, latexTarget);
      onstatus(`Notations written to ${picked}`);
    } catch (e) {
      error = String(e);
    }
  }

  // ----- LaTeX -----
  let latexOpen = $state(false);
  let latexTarget = $state<"nomencl_acro" | "glossaries">("nomencl_acro");
  let importStyles = $state("");
  let importGroup = $state("");
  let importAcronymGroup = $state("");
  let report = $state<{ imported: string[]; review: string[]; skipped: string[] } | null>(null);
  /** Reads the commands, nomenclature entries and acronyms of a LaTeX file. */
  async function importLatex() {
    const picked = await openDialog({ multiple: false, filters: [{ name: "LaTeX", extensions: ["tex", "sty", "cls", "ltx"] }] });
    if (typeof picked !== "string") return;
    try {
      report = await backend.importLatexNotations(picked, {
        styles: importStyles.split(",").map((s) => s.trim().replace(/^\\/, "")).filter(Boolean),
        group: importGroup.trim(),
        acronym_group: importAcronymGroup.trim(),
      });
      onstatus(`${report.imported.length} entries imported from LaTeX`);
      await refresh(report.imported[0] ?? null);
    } catch (e) {
      error = String(e);
    }
  }
  function addGroup() {
    const key = newGroup.trim();
    newGroup = "";
    if (key) apply(() => ({ op: "put_group", old: null, group: { key, title: [] } }));
  }
  function groupTitle(g: NGroup, l: string, value: string) {
    const next = clone(g);
    const r = next.title.find(([k]) => k === l)?.[1];
    if (r) { r.latex = value; r.typst = value; } else next.title.push([l, { latex: value, typst: value }]);
    apply(() => ({ op: "put_group", old: g.key, group: next }));
  }
</script>

{#snippet rendered(label: string, r: Rendered, hint: string)}
  <div class="pair">
    <label class="grow">{label} <span class="fmt">Typst</span>
      <input class="code" value={r.typst} placeholder={hint} onchange={(e) => setRendered(r, "typst", e.currentTarget.value)} />
    </label>
    <label class="grow"><span class="fmt">LaTeX</span>
      <input class="code" value={r.latex} onchange={(e) => setRendered(r, "latex", e.currentTarget.value)} />
    </label>
  </div>
{/snippet}

{#snippet translated(label: string, t: Translated, required: boolean)}
  <div class="langs">
  {#each set?.languages ?? [] as l, i}
    {@const r = of(t, l)}
    <div class="pair">
      <label class="grow" class:required={required && i === 0}>{label} <span class="fmt">{l}{r.latex !== r.typst ? " · Typst" : ""}</span>
        <input value={r.typst} onchange={(e) => setTranslated(t, l, "typst", e.currentTarget.value)} />
      </label>
      {#if r.latex !== r.typst}
        <label class="grow"><span class="fmt">{l} · LaTeX</span>
          <input value={r.latex} onchange={(e) => setTranslated(t, l, "latex", e.currentTarget.value)} />
        </label>
      {/if}
    </div>
  {/each}
  </div>
{/snippet}

{#snippet placement(e: { group: string; sort: string; tags: string[] })}
  <div class="row">
    <label class="grow">group
      <select value={e.group} onchange={(ev) => { e.group = ev.currentTarget.value; save(); }}>
        <option value="">none</option>
        {#each set?.groups ?? [] as g}<option value={g.key}>{g.key}</option>{/each}
      </select>
    </label>
    <label class="grow" title="What orders it in its list, instead of its name">sort as
      <input value={e.sort} onchange={(ev) => { e.sort = ev.currentTarget.value; save(); }} />
    </label>
    <label class="grow" title="Tags select the entries a document uses; separate them with commas">tags
      <input value={e.tags.join(", ")} onchange={(ev) => { e.tags = ev.currentTarget.value.split(",").map((t) => t.trim()).filter(Boolean); save(); }} />
    </label>
  </div>
{/snippet}

<Manager title="Notations" {items} {selected} bind:filter {error} {onclose}
         placeholder="Search: name, symbol, description…" empty="No entry yet: add a notation or an acronym" onselect={(name) => refresh(name)}>
  {#snippet blank()}
    {#if !loaded}
      <p class="muted">Reading…</p>
    {:else}
      <p class="muted">There are no notations yet. Start empty here, or import a notation file (.toml).</p>
      <div class="row">
        <button class="primary" onclick={() => backend.newNotations().then(() => refresh(null)).catch((e) => (error = String(e)))}>New notations</button>
        <button onclick={onimport}>Import a file…</button>
      </div>
    {/if}
  {/snippet}
  {#snippet tools()}
    <button onclick={() => create("notation")} title="A symbol with its description and units"><Plus />Notation</button>
    <button onclick={() => create("acronym")} title="Long form at its first use, short afterwards"><Plus />Acronym</button>
    <button onclick={() => create("abbreviation")} title="Always its short form"><Plus />Abbreviation</button>
    <button onclick={() => create("style")} title="A template applied to symbols, such as bold for vectors"><Plus />Style</button>
    <button class:on={structure} onclick={() => (structure = !structure)} title="The sections of the lists, and the languages of the descriptions">Groups and languages</button>
    <button class:on={latexOpen} onclick={() => (latexOpen = !latexOpen)} title="Import an existing LaTeX preamble; choose the packages of the LaTeX export">LaTeX</button>
    <button onclick={exportFile} title="Write the notations as a file: the notation file (.toml), LaTeX (.tex) or Typst (.typ), by the extension you choose">Export…</button>
  {/snippet}
  {#snippet above()}
    {#if latexOpen}
      <div class="structure latex">
        <div class="row">
          <label class="grow" title="Commands of one argument to import as styles, such as a vect command that sets its argument in bold">styles to import
            <input class="code" placeholder="vect, tens" bind:value={importStyles} />
          </label>
          <label class="grow" title="The group the imported notations go to (created if needed)">group of the notations
            <input class="code" placeholder="symbols" bind:value={importGroup} />
          </label>
          <label class="grow" title="The group the imported acronyms go to (created if needed)">group of the acronyms
            <input class="code" placeholder="acronyms" bind:value={importAcronymGroup} />
          </label>
          <button class="primary" onclick={importLatex} title="Read the commands, nomenclature entries and acronyms defined in a preamble, a package or a document">Import LaTeX…</button>
        </div>
        {#if report}
          <div class="report">
            <p><b>{report.imported.length} imported</b>{report.imported.length ? `: ${report.imported.join(", ")}` : ""}</p>
            {#if report.review.length}<p class="warn">To review: {report.review.join(" · ")}</p>{/if}
            {#if report.skipped.length}<p class="muted">Skipped: {report.skipped.join(" · ")}</p>{/if}
          </div>
        {/if}
        <label title="Which LaTeX packages the exported lists use">LaTeX export (Export… to a .tex file): the lists use
          <select bind:value={latexTarget}>
            <option value="nomencl_acro">nomencl (nomenclature) and acro (acronyms)</option>
            <option value="glossaries">glossaries-extra (one glossary per group)</option>
          </select>
        </label>
      </div>
    {/if}
    {#if structure && set}
      <div class="structure">
        <label title="Language codes separated by commas; the first is the default">languages
          <input value={set.languages.join(", ")} onchange={(e) => { const languages = e.currentTarget.value.split(",").map((l) => l.trim()).filter(Boolean); apply(() => ({ op: "languages", languages })); }} />
        </label>
        <div class="groups">
          {#each set.groups as g (g.key)}
            <div class="row" style="padding-left: {(g.key.split('.').length - 1) * 16}px">
              <input class="code key" value={g.key} title="The group's key; a dot makes a subsection (symbols.greek)" onchange={(e) => { const group = { ...clone(g), key: e.currentTarget.value }; apply(() => ({ op: "put_group", old: g.key, group })); }} />
              {#each set.languages as l}
                <input class="grow" value={text(g.title, l)} placeholder="title ({l})" onchange={(e) => groupTitle(g, l, e.currentTarget.value)} />
              {/each}
              <button title="Remove this group; its entries go to its parent" aria-label="Remove this group" onclick={() => apply(() => ({ op: "remove_group", key: g.key }))}><X /></button>
            </div>
          {/each}
          <div class="row">
            <input class="code grow" placeholder="a new group's key (symbols, or symbols.greek for a subsection)" bind:value={newGroup}
                   onkeydown={(e) => { if (e.key === "Enter" && newGroup.trim()) { addGroup(); } }} />
            <button disabled={!newGroup.trim()} onclick={() => { addGroup(); }}><Plus />Group</button>
          </div>
        </div>
      </div>
    {/if}
  {/snippet}
  {#snippet form()}
    {#if draft && set}
      <div class="row">
        <label class="grow name">name
          <input class="code" value={draft.name} onchange={(e) => { draft!.name = e.currentTarget.value.trim(); save(); }}
                 title="Letters only. What you type in a formula (a notation) or after @ (an acronym); the entries that refer to it follow a change" />
        </label>
        {#if preview}<div class="preview" title="As typeset">{@html preview}</div>{/if}
        {#if draft.kind !== "style"}<button class="primary" onclick={insert} title="Insert it where you were typing, or copy it">Insert</button>{/if}
        <button onclick={() => { const name = selected!; apply(() => ({ op: "remove", name }), () => null); }} title="Delete this entry">Delete</button>
      </div>
      {#if draft.kind === "notation"}
        {@const n = draft}
        {@render rendered("symbol", n.symbol, "u, rho, lr(|| #1 ||)…")}
        <div class="row">
          <label class="grow">style
            <select value={n.style} onchange={(e) => { n.style = e.currentTarget.value; save(); }}>
              <option value="">none</option>
              {#each set.styles as st}<option value={st.name}>{st.name}</option>{/each}
            </select>
          </label>
          <label title="How many arguments the symbol takes, written #1, #2… in it: the notation is then a function">arguments
            <input type="number" min="0" max="9" value={n.arguments} onchange={(e) => { n.arguments = Math.max(0, Math.min(9, +e.currentTarget.value || 0)); save(); }} />
          </label>
        </div>
        {@render translated("description", n.description, false)}
        {@render rendered("units", n.units, "m/s")}
        {@render placement(n)}
        <p class="muted">Refer to another entry with <code>{"@{name}"}</code>, in a symbol or a description: it follows that entry's changes.</p>
      {:else if draft.kind === "acronym"}
        {@const a = draft as NAcronym & { kind: "acronym" }}
        {@render translated("short", a.short, true)}
        {@render translated("long", a.long, true)}
        {@render translated("description", a.description, false)}
        <label class="check"><input type="checkbox" checked={a.abbreviation} onchange={(e) => { a.abbreviation = e.currentTarget.checked; save(); }} /> an abbreviation: always its short form</label>
        {@render placement(a)}
      {:else}
        {@const st = draft}
        {@render rendered("template", st.template, "bold(#1)")}
        {@render translated("description", st.description, false)}
        <p class="muted"><code>#1</code> is the symbol the style is applied to. Changing the template changes every notation of this style.</p>
      {/if}
    {:else}
      <p class="muted">Select an entry to edit it. A notation is used in formulas by its name (<code>$velocity$</code>), an acronym in texts as <code>@name</code>.</p>
    {/if}
  {/snippet}
</Manager>

<style>
  .pair { display: flex; gap: 6px; align-items: flex-end; }
  /* The languages of a field side by side. */
  .langs { display: flex; gap: 6px; flex-wrap: wrap; }
  .langs .pair { flex: 1 1 220px; }
  .fmt { color: var(--muted); font-size: 10px; text-transform: uppercase; letter-spacing: 0.04em; }
  .code { font-family: ui-monospace, "DejaVu Sans Mono", monospace; }
  .preview { background: white; border-radius: 6px; padding: 4px 10px; min-height: 28px; display: flex; align-items: center; }
  .preview :global(svg) { max-height: 36px; width: auto; }
  .structure { border: 1px solid var(--border); border-radius: 8px; padding: 8px; display: flex; flex-direction: column; gap: 6px; max-height: 40%; overflow-y: auto; }
  .structure label { display: flex; flex-direction: column; gap: 2px; font-size: 11px; color: var(--muted); }
  .groups { display: flex; flex-direction: column; gap: 4px; }
  .report { font-size: 12px; display: flex; flex-direction: column; gap: 2px; max-height: 110px; overflow-y: auto; }
  .report p { margin: 0; }
  .report .warn { color: #e0a23f; }
  .key { width: 170px; }
  .check { flex-direction: row !important; align-items: center; gap: 6px !important; }
  .check input { width: auto; }
  button.on { border-color: var(--accent); color: var(--accent); }
</style>
