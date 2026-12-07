<script lang="ts">
  // The editor of a written document: the pages as Typst typesets them,
  // with a caret in their text. Every edit goes to the Rust side, which
  // typesets again and sends the pages that changed.
  import { onMount, tick, untrack } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
  import { htmlBlocks } from "./pasteHtml";
  import { paper, pickImport, type ImportReport, caretOf, selectionRects, type PaperView, type Pos, type BlockGeometry, type BlockInfo, type Op, type Move, type Kind, type Meta, type Layout, type PageRect, type Found, type WordCount, type CharacterStyle, type ColumnAlign, type Span } from "./paper";
  import MenuButton from "./MenuButton.svelte";
  import Bibliography from "./Bibliography.svelte";
  import NotationManager from "./NotationManager.svelte";
  import type { NotationsInfo } from "./api";
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import Redo2 from "@lucide/svelte/icons/redo-2";
  import ListTree from "@lucide/svelte/icons/list-tree";
  import MessageSquarePlus from "@lucide/svelte/icons/message-square-plus";
  import LinkIcon from "@lucide/svelte/icons/link";
  import TextQuote from "@lucide/svelte/icons/text-quote";
  import Bold from "@lucide/svelte/icons/bold";
  import Italic from "@lucide/svelte/icons/italic";
  import UnderlineIcon from "@lucide/svelte/icons/underline";
  import Strikethrough from "@lucide/svelte/icons/strikethrough";
  import SuperscriptIcon from "@lucide/svelte/icons/superscript";
  import SubscriptIcon from "@lucide/svelte/icons/subscript";
  import SmallCaps from "@lucide/svelte/icons/a-large-small";
  import Highlighter from "@lucide/svelte/icons/highlighter";
  import Sigma from "@lucide/svelte/icons/sigma";
  import ImageIcon from "@lucide/svelte/icons/image";
  import PenTool from "@lucide/svelte/icons/pen-tool";
  import TableIcon from "@lucide/svelte/icons/table";
  import Code from "@lucide/svelte/icons/code";
  import SquareCode from "@lucide/svelte/icons/square-code";
  import ScrollText from "@lucide/svelte/icons/scroll-text";
  import Pilcrow from "@lucide/svelte/icons/pilcrow";
  import Heading1 from "@lucide/svelte/icons/heading-1";
  import Heading2 from "@lucide/svelte/icons/heading-2";
  import Heading3 from "@lucide/svelte/icons/heading-3";
  import List from "@lucide/svelte/icons/list";
  import ListOrdered from "@lucide/svelte/icons/list-ordered";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import ArrowUp from "@lucide/svelte/icons/arrow-up";
  import ArrowDown from "@lucide/svelte/icons/arrow-down";
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import ArrowRight from "@lucide/svelte/icons/arrow-right";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import Plus from "@lucide/svelte/icons/plus";
  import Minus from "@lucide/svelte/icons/minus";
  import ZoomIn from "@lucide/svelte/icons/zoom-in";
  import ZoomOut from "@lucide/svelte/icons/zoom-out";
  import FileDown from "@lucide/svelte/icons/file-down";
  import ScanEye from "@lucide/svelte/icons/scan-eye";
  import LatexPreview from "./LatexPreview.svelte";
  import Search from "@lucide/svelte/icons/search";
  import TagIcon from "@lucide/svelte/icons/tag";
  import FileDiff from "@lucide/svelte/icons/file-diff";
  import ChevronUp from "@lucide/svelte/icons/chevron-up";
  import X from "@lucide/svelte/icons/x";

  let { onleave, ondraw, focus = null }: {
    /** The block shown and selected at first: the figure whose drawing was just edited. */ focus?: number | null;
    /** Back to the presentations. */ onleave: () => void;
    /** Opens the drawing of a figure with the tools of the slides. */ ondraw: (block: number) => Promise<void>;
  } = $props();
  const isDrawing = (src: string | undefined) => !!src && src.toLowerCase().endsWith(".fig.json");
  /** Edits a figure's drawing: what is being typed is applied first. */
  function draw(block: number) {
    enqueue(() => ondraw(block));
  }
  function insertDrawing() {
    enqueue(async () => {
      accept(await paper.edit({ op: "insert", after: after(), what: "drawing" }, known()));
      if (selected !== null) await ondraw(selected);
    });
  }

  let view = $state<PaperView | null>(null);
  /** The pages with their drawings (those the backend did not send again come from `svgs`). */
  let pages = $state<{ width: number; height: number; hash: string; svg: string }[]>([]);
  const svgs = new Map<string, string>();
  /** The geometry of the blocks, and a counter that says it changed. */
  const geo = new Map<number, BlockGeometry>();
  let geoRev = $state(0);
  let caret = $state<Pos | null>(null);
  /** The other end of the selection. */
  let anchor = $state<Pos | null>(null);
  /** A block selected as a whole: an equation, a figure, a table. */
  let selected = $state<number | null>(null);
  let status = $state("");
  let zoom = $state(1.3);
  let blink = $state(0);
  let style = $state<CharacterStyle>({ bold: false, italic: false });
  let tab = $state<"block" | "document" | "layout" | "comments">("block");
  let fileMenu = $state(false);
  let input: HTMLTextAreaElement | undefined = $state();
  let scroller: HTMLDivElement | undefined = $state();
  /** The horizontal place kept over a run of Up and Down. */
  let goalX: number | null = null;

  const known = () => pages.map((p) => p.hash);
  const info = (id: number | null | undefined) => view?.blocks.find((b) => b.id === id);
  const indexOf = (id: number) => view?.blocks.findIndex((b) => b.id === id) ?? -1;

  function accept(v: PaperView, fresh = false) {
    if (fresh) { svgs.clear(); geo.clear(); }
    for (const p of v.pages) if (p.svg !== null) svgs.set(p.hash, p.svg);
    pages = v.pages.map((p) => ({ width: p.width, height: p.height, hash: p.hash, svg: p.svg ?? svgs.get(p.hash) ?? "" }));
    const hashes = new Set(v.pages.map((p) => p.hash));
    for (const h of [...svgs.keys()]) if (!hashes.has(h)) svgs.delete(h);
    const ids = new Set(v.blocks.map((b) => b.id));
    for (const id of [...geo.keys()]) if (!ids.has(id)) geo.delete(id);
    for (const b of v.blocks) if (b.geometry) geo.set(b.id, b.geometry);
    geoRev++;
    view = v;
    if (v.caret) { caret = v.caret; anchor = v.anchor; selected = null; }
    if (v.select !== null && v.select !== undefined) {
      selected = v.select;
      caret = anchor = null;
      // A new equation, listing or Typst block: its source is typed at once.
      const b = v.blocks.find((b) => b.id === v.select);
      if (b && !b.source && (b.kind === "equation" || b.kind === "raw" || b.kind === "code")) focusSource();
    }
    if (caret && !ids.has(caret.block)) caret = anchor = null;
    if (anchor && !ids.has(anchor.block)) anchor = null;
    if (selected !== null && !ids.has(selected)) selected = null;
    if (v.error) status = v.error;
  }

  // Edits and caret moves run one after the other: each starts from
  // where the one before left the caret.
  let chain: Promise<unknown> = Promise.resolve();
  function enqueue(f: () => Promise<unknown>) {
    chain = chain.then(f).catch(async (e) => {
      status = String(e);
      try { accept(await paper.view([], true), true); } catch { /* the window keeps what it has */ }
    });
    return chain;
  }
  function edit(make: () => Op | null, done = "") {
    return enqueue(async () => {
      const op = make();
      if (!op) return;
      accept(await paper.edit(op, known()));
      if (done) status = done;
      goalX = null;
      await shown();
    });
  }
  /** After a change of the caret: it blinks from now, and is scrolled to. */
  async function shown() {
    blink++;
    await tick();
    scroller?.querySelector(".caret-mark, .block-mark")?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }

  // ----- the selection -----
  function ordered(a: Pos, b: Pos): [Pos, Pos] {
    const [i, j] = [indexOf(a.block), indexOf(b.block)];
    return i < j || (i === j && a.offset <= b.offset) ? [a, b] : [b, a];
  }
  /** The two ends of the selection in the order of the text, or `null` without one. */
  function range(): [Pos, Pos] | null {
    if (!caret || !anchor || (caret.block === anchor.block && caret.offset === anchor.offset)) return null;
    return ordered(anchor, caret);
  }
  /** The blocks the caret, the selection or the selected block touch. */
  function touched(): number[] {
    if (selected !== null) return [selected];
    if (!caret || !view) return [];
    const r = range() ?? [caret, caret];
    return view.blocks.slice(indexOf(r[0].block), indexOf(r[1].block) + 1).map((b) => b.id);
  }
  const current = $derived(info(selected ?? caret?.block));

  /** What the overlay of a page draws: the selection, the caret, the selected block, the blocks in error. */
  const marks = $derived.by(() => {
    void geoRev;
    const out = pages.map(() => ({ selection: [] as PageRect[], caret: null as null | { x: number; y: number; height: number }, block: [] as PageRect[], errors: [] as PageRect[], found: [] as PageRect[], spelling: [] as PageRect[], comments: [] as (PageRect & { on: boolean })[], breaks: [] as { y: number; left: number; right: number }[] }));
    if (!view) return out;
    // Page breaks: a dashed line where the page ends, on the screen only.
    const layout = view.layout;
    for (const [i, b] of view.blocks.entries()) {
      if (b.kind !== "raw" || !isPageBreak(b.source) || i === 0) continue;
      // The break takes no room: its line goes under the block before it.
      const rects = geo.get(view.blocks[i - 1].id)?.rects ?? [];
      const rect = rects[rects.length - 1];
      if (rect && out[rect.page]) out[rect.page].breaks.push({ y: rect.y + rect.height, left: layout.margins.left, right: pages[rect.page].width - layout.margins.right });
    }
    // The passages commented on (not those resolved), the current one darker.
    for (const [i, c] of (view.comments ?? []).entries()) {
      const g = c.place && !c.resolved ? geo.get(c.place.block) : undefined;
      if (g && c.place) for (const rect of selectionRects(g, c.place.start, c.place.end)) out[rect.page]?.comments.push({ ...rect, on: i === currentComment });
    }
    // Misspelled words, but not the one being typed.
    if (spellingOn) for (const f of view.misspelled ?? []) {
      if (caret && !range() && caret.block === f.block && caret.offset >= f.start && caret.offset <= f.end) continue;
      const g = geo.get(f.block);
      if (g) for (const rect of selectionRects(g, f.start, f.end)) out[rect.page]?.spelling.push(rect);
    }
    const whole = new Set<number>();
    for (const [i, f] of founds.entries()) {
      const g = geo.get(f.block);
      // The occurrence shown is the selection.
      if (!g || i === foundAt) continue;
      if (info(f.block)?.text) for (const rect of selectionRects(g, f.start, f.end)) out[rect.page]?.found.push(rect);
      else if (!whole.has(f.block)) { whole.add(f.block); for (const rect of g.rects) out[rect.page]?.found.push(rect); }
    }
    const r = range();
    if (r) {
      for (const b of view.blocks.slice(indexOf(r[0].block), indexOf(r[1].block) + 1)) {
        const g = geo.get(b.id);
        if (!g) continue;
        const from = b.id === r[0].block ? r[0].offset : 0;
        const to = b.id === r[1].block ? r[1].offset : g.chars;
        if (b.text || r[0].block === r[1].block) for (const rect of selectionRects(g, from, to)) out[rect.page]?.selection.push(rect);
        else for (const rect of g.rects) out[rect.page]?.selection.push(rect);
      }
    }
    if (caret) {
      const c = caretOf(geo.get(caret.block), caret.offset);
      if (c && out[c.page]) out[c.page].caret = c;
    }
    if (selected !== null) for (const rect of geo.get(selected)?.rects ?? []) out[rect.page]?.block.push(rect);
    for (const e of view.errors) for (const rect of geo.get(e.id)?.rects ?? []) out[rect.page]?.errors.push(rect);
    return out;
  });

  $effect(() => {
    // The formula, the footnote or the name the caret is in shows as its
    // source: the backend is told where the caret is, and typesets again
    // when that changes the pages.
    const at = caret && !range() && selected === null ? { block: caret.block, offset: caret.offset } : null;
    enqueue(async () => {
      if (await paper.caret(at)) accept(await paper.view(known(), false));
    });
  });

  $effect(() => {
    // The style buttons show the style at the caret.
    const c = caret, a = anchor;
    if (!c) return;
    paper.styleInfo(a ?? c, c).then((s) => (style = s)).catch(() => {});
  });

  // ----- find and replace -----
  let finding = $state<{ query: string; replacement: string; matchCase: boolean } | null>(null);
  let founds = $state<Found[]>([]);
  let foundAt = $state(-1);
  let findInput: HTMLInputElement | undefined = $state();
  let replaceInput: HTMLInputElement | undefined = $state();
  /** Where a search starts from: the start of the selection, the caret, the selected block. */
  function searchFrom(): Pos | null {
    if (selected !== null) return { block: selected, offset: 0 };
    return range()?.[0] ?? caret;
  }
  /** The first occurrence at or after a place (before it when going back); wraps around. */
  function nearest(list: Found[], from: Pos | null, back = false): number {
    if (!list.length) return -1;
    if (!from) return back ? list.length - 1 : 0;
    const at = indexOf(from.block);
    const after = (f: Found) => { const i = indexOf(f.block); return i > at || (i === at && f.start >= from.offset); };
    if (!back) { const i = list.findIndex(after); return i < 0 ? 0 : i; }
    const i = list.findIndex(after);
    return i < 0 ? list.length - 1 : (i + list.length - 1) % list.length;
  }
  /** The occurrence the selection is on, or -1. */
  function onFound(list: Found[]): number {
    const r = range();
    return list.findIndex((f) => (selected === f.block && !info(f.block)?.text) || (!!r && r[0].block === f.block && r[1].block === f.block && r[0].offset === f.start && r[1].offset === f.end));
  }
  function showFound(i: number) {
    foundAt = i;
    const f = founds[i];
    if (!f) return;
    if (info(f.block)?.text) { anchor = { block: f.block, offset: f.start }; caret = { block: f.block, offset: f.end }; selected = null; }
    else { selected = f.block; caret = anchor = null; tab = "block"; }
    tick().then(() => scroller?.querySelector(".selection-mark, .block-mark")?.scrollIntoView({ block: "center", inline: "nearest" }));
  }
  /** Searches again; `jump` goes to the first occurrence from where the caret is. */
  let searches = 0;
  let jumping = false;
  async function research(jump: boolean) {
    const f = finding;
    const turn = ++searches;
    jumping ||= jump;
    if (!f || !f.query) { founds = []; foundAt = -1; jumping = false; return; }
    const list = await paper.find(f.query, f.matchCase);
    // Only the latest search counts: the answers may come in any order.
    if (turn !== searches) return;
    founds = list;
    if (jumping) { jumping = false; showFound(nearest(list, searchFrom())); }
    else foundAt = onFound(list);
  }
  $effect(() => {
    // The occurrences follow the text as it changes.
    void view;
    if (finding) research(false).catch(() => {});
  });
  async function openFind(replace: boolean) {
    const r = range();
    let query = finding?.query ?? "";
    if (r && r[0].block === r[1].block && r[1].offset - r[0].offset <= 200) query = await paper.text(r[0], r[1]);
    finding = { query, replacement: finding?.replacement ?? "", matchCase: finding?.matchCase ?? false };
    await tick();
    const field = replace ? replaceInput : findInput;
    field?.focus();
    field?.select();
    await research(false);
  }
  function closeFind() {
    finding = null;
    founds = [];
    foundAt = -1;
    focusInput();
  }
  function step(dir: 1 | -1) {
    const n = founds.length;
    if (!n) { if (finding?.query) status = `"${finding.query}" is not in the document`; return; }
    const on = onFound(founds);
    showFound(on >= 0 ? (on + dir + n) % n : nearest(founds, searchFrom(), dir < 0));
  }
  function replaceOne() {
    const f = finding;
    if (!f || !founds.length) return step(1);
    const on = onFound(founds);
    if (on < 0) return step(1);
    const only = founds[on];
    enqueue(async () => {
      accept(await paper.edit({ op: "replace", query: f.query, with: f.replacement, case: f.matchCase, only }, known()));
      const next = { block: only.block, offset: only.start + [...f.replacement].length };
      founds = await paper.find(f.query, f.matchCase);
      if (founds.length) showFound(nearest(founds, next));
      else { foundAt = -1; if (info(only.block)?.text) { caret = next; anchor = null; selected = null; } status = "Replaced: no other occurrence"; }
    });
  }
  function replaceAll() {
    const f = finding;
    if (!f || !founds.length) return step(1);
    const n = founds.length;
    enqueue(async () => {
      accept(await paper.edit({ op: "replace", query: f.query, with: f.replacement, case: f.matchCase, only: null }, known()));
      anchor = null;
      if (caret) caret = { block: caret.block, offset: Math.min(caret.offset, geo.get(caret.block)?.chars ?? 0) };
      status = `${n} occurrence${n > 1 ? "s" : ""} replaced`;
    });
  }
  function findKey(e: KeyboardEvent, replace: boolean) {
    if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); closeFind(); }
    else if (e.key === "Enter") { e.preventDefault(); if (replace) replaceOne(); else step(e.shiftKey ? -1 : 1); }
  }

  // ----- completing @names -----
  /** What is typed after an `@`, while names are offered for it. */
  let completion = $state<{ query: string; index: number; x: number; y: number } | null>(null);
  const offered = $derived.by(() => {
    if (!completion || !view) return [];
    const q = completion.query.toLowerCase();
    const kinds: Record<string, string> = { heading: "Section", equation: "Equation", quote: "Quotation", figure: "Figure", table: "Table" };
    const labels = view.blocks.filter((b) => b.label).map((b) => ({ name: b.label, what: kinds[b.kind] ?? "" }));
    const keys = view.keys.map((k) => ({ name: k, what: "Citation" }));
    const all = [...labels, ...keys].filter((n) => n.name.toLowerCase().includes(q));
    // Names that start with what is typed come first.
    all.sort((a, b) => Number(b.name.toLowerCase().startsWith(q)) - Number(a.name.toLowerCase().startsWith(q)));
    return all.slice(0, 8);
  });
  /** After an edit: whether the caret is just after `@name`, and where to offer names. */
  async function complete() {
    if (!caret || selected !== null) return (completion = null);
    const before = await paper.text({ block: caret.block, offset: Math.max(0, caret.offset - 40) }, caret);
    const m = /(?:^|[^\p{L}\p{N}])@([\p{L}\p{N}:_.-]*)$/u.exec(before);
    if (!m) return (completion = null);
    await tick();
    const mark = scroller?.querySelector(".caret-mark")?.getBoundingClientRect();
    if (!mark) return (completion = null);
    completion = { query: m[1], index: 0, x: mark.left, y: mark.bottom + 4 };
  }
  function acceptCompletion() {
    const c = completion, pick = offered[c?.index ?? 0];
    completion = null;
    if (!c || !pick) return;
    edit(() => (caret ? { op: "type", from: { block: caret.block, offset: caret.offset - [...c.query].length }, to: caret, text: pick.name } : null));
  }

  // ----- the keyboard -----
  function focusInput() {
    input?.focus({ preventScroll: true });
  }
  function typed(text: string) {
    if (!text) return;
    edit(() => {
      if (!caret) return null;
      const r = range() ?? [caret, caret];
      return { op: "type", from: r[0], to: r[1], text };
    });
    if (text === "@" || completion) enqueue(complete);
  }
  let composing = false;
  function oninput() {
    if (composing || !input) return;
    const text = input.value;
    input.value = "";
    typed(text);
  }
  function move(how: Move, extend: boolean) {
    enqueue(async () => {
      if (!caret) return;
      const r = range();
      if (!extend && r && (how === "left" || how === "right")) {
        caret = how === "left" ? r[0] : r[1];
        anchor = null;
        return shown();
      }
      const vertical = how === "up" || how === "down";
      if (vertical) goalX ??= caretOf(geo.get(caret.block), caret.offset)?.x ?? null;
      else goalX = null;
      const to = await paper.move(caret, how, vertical ? goalX : null);
      if (extend) anchor ??= caret;
      else anchor = null;
      if (to) caret = to;
      await shown();
      if (completion) await complete();
    });
  }
  function erase(forward: boolean, word: boolean) {
    if (selected !== null) {
      const block = selected;
      return edit(() => ({ op: "remove", block }));
    }
    enqueue(async () => {
      if (!caret) return;
      const r = range();
      let op: Op;
      if (r) op = { op: "type", from: r[0], to: r[1], text: "" };
      else if (word) {
        const other = await paper.move(caret, forward ? "word_right" : "word_left", null);
        if (!other || other.block !== caret.block) op = forward ? { op: "delete_forward", at: caret } : { op: "backspace", at: caret };
        else { const [a, b] = ordered(caret, other); op = { op: "type", from: a, to: b, text: "" }; }
      } else op = forward ? { op: "delete_forward", at: caret } : { op: "backspace", at: caret };
      accept(await paper.edit(op, known()));
      await shown();
      if (completion) await complete();
    });
  }
  function enter() {
    if (selected !== null) {
      const after = selected;
      return edit(() => ({ op: "insert", after, what: "paragraph" }));
    }
    edit(() => {
      if (!caret) return null;
      const r = range() ?? [caret, caret];
      return { op: "enter", from: r[0], to: r[1] };
    });
    enqueue(async () => { if (completion) await complete(); });
  }
  /** Whether the Typst of a raw block is a page break. */
  const isPageBreak = (typst: string) => /^#pagebreak\((weak:true)?\)$/.test(typst.replace(/\s+/g, ""));
  /** Ctrl+Enter: the text after the caret starts a new page. */
  function pageBreak() {
    edit(() => {
      if (!caret) return null;
      const r = range() ?? [caret, caret];
      return { op: "page_break", from: r[0], to: r[1] };
    });
  }
  function setKind(kind: Kind) {
    edit(() => { const blocks = touched(); return blocks.length ? { op: "kind", blocks, kind } : null; });
    focusInput();
  }
  const TOGGLES = {
    bold: { toggle_bold: true },
    italic: { toggle_italic: true },
    underline: { toggle_underline: true },
    strike: { toggle_strike: true },
    smallcaps: { toggle_smallcaps: true },
    highlight: { toggle_highlight: true },
    super: { toggle_script: "super" },
    sub: { toggle_script: "sub" },
  } as const;
  function setStyle(which: keyof typeof TOGGLES) {
    edit(() => {
      const r = range();
      if (!r) return null;
      return { op: "style", from: r[0], to: r[1], change: TOGGLES[which] };
    });
    focusInput();
  }
  /** Copies the selection or the selected block, with what it is; `cut` removes it. */
  async function copy(cut: boolean) {
    await enqueue(async () => {
      const r = range();
      const block = selected;
      if (block !== null) await paper.copy(null, null, block);
      else if (r) await paper.copy(r[0], r[1], null);
      else return;
      if (!cut) { status = "Copied"; return; }
      accept(await paper.edit(block !== null ? { op: "remove", block } : { op: "type", from: r![0], to: r![1], text: "" }, known()));
      await shown();
    });
  }
  /** Pastes text, with the formatting of `html` unless `plain`. */
  function pasteText(text: string, html: string, plain: boolean) {
    const blocks = plain || !html ? [] : htmlBlocks(html);
    if (!text && !blocks.length) return;
    edit(() => {
      if (selected !== null) return { op: "paste", from: { block: selected, offset: 0 }, to: { block: selected, offset: 0 }, after: selected, text, blocks, plain };
      if (!caret) return null;
      const r = range() ?? [caret, caret];
      return { op: "paste", from: r[0], to: r[1], text, blocks, plain };
    });
  }
  async function pastePlain() {
    pasteText(await paper.clipboardText(), "", true);
  }
  function undo(redo: boolean) {
    enqueue(async () => {
      accept(await paper.undo(redo, known()));
      status = redo ? "Redone" : "Undone";
      if (caret && caret.offset > (geo.get(caret.block)?.chars ?? 0)) caret = { block: caret.block, offset: geo.get(caret.block)?.chars ?? 0 };
      anchor = null;
    });
  }
  function selectAll() {
    enqueue(async () => {
      const first = view?.blocks.find((b) => b.text);
      if (!first) return;
      const start = { block: first.id, offset: 0 };
      const end = await paper.move(start, "finish", null);
      if (end) { anchor = start; caret = end; selected = null; }
    });
  }

  function onkeydown(e: KeyboardEvent) {
    if (composing) return;
    const ctrl = e.ctrlKey || e.metaKey;
    // (Shift+Tab has no name in the web view of Linux.)
    const key = e.key === "Unidentified" && e.code === "Tab" ? "Tab" : e.key;
    const handled = () => { e.preventDefault(); e.stopPropagation(); };
    if (completion && offered.length) {
      const n = offered.length;
      if (key === "ArrowDown") { handled(); completion.index = (completion.index + 1) % n; return; }
      if (key === "ArrowUp") { handled(); completion.index = (completion.index + n - 1) % n; return; }
      if (key === "Enter" || key === "Tab") { handled(); return acceptCompletion(); }
    }
    if (completion && key === "Escape") { handled(); completion = null; return; }
    if (completion && key !== "Backspace" && key.length > 1 && key !== "Shift") completion = null;
    if (ctrl && e.altKey && key.toLowerCase() === "m") { handled(); return startComment(); }
    if (e.altKey && e.shiftKey && !ctrl && key.toLowerCase() === "x") { handled(); return startIndex(); }
    // Alt+Shift+arrows: the section of the caret, as from the outline.
    if (e.altKey && e.shiftKey && !ctrl && key.startsWith("Arrow") && currentSection !== null) {
      handled();
      const change = key === "ArrowUp" ? { step: -1 } : key === "ArrowDown" ? { step: 1 } : key === "ArrowLeft" ? { level: -1 } : { level: 1 };
      return section(currentSection, change, "step" in change ? "Section moved" : "Section level changed");
    }
    if (ctrl && e.altKey && /^[0-3]$/.test(key)) {
      handled();
      return setKind(key === "0" ? { type: "paragraph" } : { type: "heading", level: Number(key) });
    }
    if (ctrl) {
      const k = key.toLowerCase();
      if (k === "e" && e.shiftKey) { handled(); return toggleTracking(); }
      if (k === "b") { handled(); return setStyle("bold"); }
      if (k === "k" && e.shiftKey) { handled(); return setStyle("smallcaps"); }
      if (k === "h" && e.shiftKey) { handled(); return setStyle("highlight"); }
      if (k === "k") { handled(); return void startLink(); }
      if (k === "u") { handled(); return setStyle("underline"); }
      if (k === "x" && e.shiftKey) { handled(); return setStyle("strike"); }
      if (key === "+" || (key === "=" && e.shiftKey)) { handled(); return setStyle("super"); }
      if (key === "=") { handled(); return setStyle("sub"); }
      if (k === "i") { handled(); return setStyle("italic"); }
      if (k === "a") { handled(); return selectAll(); }
      if (k === "g" && e.shiftKey) { handled(); return void showCount(); }
      if (k === "c") { handled(); return void copy(false); }
      if (k === "x") { handled(); return void copy(true); }
      if (k === "v" && e.shiftKey) { handled(); return void pastePlain(); }
      if (k === "z") { handled(); return undo(e.shiftKey); }
      if (k === "y") { handled(); return undo(true); }
      if (key === "ArrowLeft") { handled(); return move("word_left", e.shiftKey); }
      if (key === "ArrowRight") { handled(); return move("word_right", e.shiftKey); }
      if (key === "Home") { handled(); return move("start", e.shiftKey); }
      if (key === "End") { handled(); return move("finish", e.shiftKey); }
      if (key === "Enter") { handled(); return pageBreak(); }
      if (key === "Backspace") { handled(); return void erase(false, true); }
      if (key === "Delete") { handled(); return void erase(true, true); }
      return;
    }
    const moves: Record<string, Move> = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down", Home: "home", End: "end" };
    if (moves[key]) {
      handled();
      if (selected !== null) return leaveBlock(key === "ArrowUp" || key === "ArrowLeft");
      return move(moves[key], e.shiftKey);
    }
    if (key === "Enter") { handled(); return void enter(); }
    if (key === "Backspace") { handled(); return void erase(false, false); }
    if (key === "Delete") { handled(); return void erase(true, false); }
    if (key === "Tab") {
      handled();
      // In a table: to the next cell.
      if (caret && selected === null && info(caret.block)?.kind === "table") {
        // (The caret is read when the edit runs: after the keys typed before it.)
        const back = e.shiftKey;
        return void edit(() => {
          anchor = null;
          return caret ? { op: "cell", at: caret, back } : null;
        });
      }
      const blocks = touched().filter((id) => info(id)?.kind === "list_item");
      if (blocks.length) edit(() => ({ op: "indent", blocks, deeper: !e.shiftKey }));
      return;
    }
    if (key === "Escape") {
      handled();
      anchor = null;
      // From the text of a figure or a table: the block itself, to copy, move or remove it.
      const kind = selected === null && caret ? info(caret.block)?.kind : undefined;
      if (caret && (kind === "figure" || kind === "table" || kind === "code")) selectBlock(caret.block);
      else selected = null;
    }
  }
  /** From a selected block to the text before or after it. */
  function leaveBlock(before: boolean) {
    if (selected === null || !view) return;
    const i = indexOf(selected);
    const list = before ? view.blocks.slice(0, i).reverse() : view.blocks.slice(i + 1);
    const next = list.find((b) => b.text);
    if (!next) return;
    caret = { block: next.id, offset: before ? (geo.get(next.id)?.chars ?? 0) : 0 };
    selected = null;
    anchor = null;
    shown();
  }
  function onpaste(e: ClipboardEvent) {
    e.preventDefault();
    pasteText(e.clipboardData?.getData("text/plain") ?? "", e.clipboardData?.getData("text/html") ?? "", false);
  }

  /** The keys that work wherever the focus is. */
  function onwindowkey(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || pending) return;
    const k = e.key.toLowerCase();
    if (k === "s") { e.preventDefault(); e.shiftKey ? saveAs() : save(); }
    else if (k === "n" && !e.shiftKey) { e.preventDefault(); guarded(newDocument); }
    else if (k === "o") { e.preventDefault(); guarded(openDocument); }
    else if (k === "f" && view?.open) { e.preventDefault(); openFind(false); }
    else if (k === "h" && view?.open) { e.preventDefault(); openFind(true); }
  }

  // ----- the mouse -----
  let dragging = false;
  /** The mouse button is down on the pages. */
  let held = false;
  let hitting = false;
  let latest: { page: number; x: number; y: number } | null = null;
  function pagePoint(e: MouseEvent): { page: number; x: number; y: number } | null {
    const el = (e.target as HTMLElement).closest<HTMLElement>(".page") ?? (document.elementFromPoint(e.clientX, e.clientY) as HTMLElement | null)?.closest<HTMLElement>(".page");
    if (!el) return null;
    const box = el.getBoundingClientRect();
    return { page: Number(el.dataset.page), x: (e.clientX - box.left) / zoom, y: (e.clientY - box.top) / zoom };
  }
  /** A wavy line under a word, in the page's points. */
  function squiggle(r: PageRect): string {
    const y = r.y + r.height - 0.6, step = 1.4, high = 0.9;
    let d = `M ${r.x} ${y}`;
    for (let x = r.x, up = true; x < r.x + r.width; x += step, up = !up) d += ` L ${Math.min(x + step, r.x + r.width)} ${up ? y - high : y}`;
    return d;
  }
  /** A point on the caption of a figure, or on a table (its cells, its caption): the caret goes in its text. */
  function inCaption(b: BlockInfo | undefined, p: { page: number; x: number; y: number }): boolean {
    if (!b || (b.kind !== "figure" && b.kind !== "table" && b.kind !== "code")) return false;
    const g = geo.get(b.id);
    if (!g || g.chars === 0) return false;
    if (b.kind === "table") return true;
    return g.lines.some((l) => l.page === p.page && p.y >= l.y - 2 && p.y <= l.y + l.height + 2);
  }
  /** The piece of a block's text around an offset: the whole text, or the cell of a table. */
  function pieceAround(block: number, offset: number): [number, number] {
    const g = geo.get(block);
    const starts = [0, ...(g?.pieces ?? [])];
    const k = Math.max(0, starts.filter((s) => s <= offset).length - 1);
    return [starts[k], k + 1 < starts.length ? starts[k + 1] - 1 : g?.chars ?? 0];
  }
  function blockAt(p: { page: number; x: number; y: number }): BlockInfo | undefined {
    return view?.blocks.find((b) => !b.text && !inCaption(b, p) && (geo.get(b.id)?.rects ?? []).some((r) => r.page === p.page && p.x >= r.x && p.x <= r.x + r.width && p.y >= r.y && p.y <= r.y + r.height));
  }
  async function pointerdown(e: PointerEvent) {
    if (e.button !== 0) return;
    completion = null;
    pickedComment = null;
    const p = pagePoint(e);
    e.preventDefault();
    focusInput();
    if (!p) return;
    const whole = blockAt(p);
    if (whole) {
      selectBlock(whole.id);
      if (e.detail === 2 && isDrawing(whole.src)) draw(whole.id);
      return;
    }
    held = true;
    const pos = await paper.hit(p.page, p.x, p.y);
    if (!pos) return;
    const b = info(pos.block);
    if (!b?.text && !inCaption(b, p)) return selectBlock(pos.block);
    selected = null;
    goalX = null;
    if (e.detail === 2) {
      const [a, z] = await paper.word(pos);
      anchor = { block: pos.block, offset: a };
      caret = { block: pos.block, offset: z };
    } else if (e.detail >= 3) {
      const [a, z] = pieceAround(pos.block, pos.offset);
      anchor = { block: pos.block, offset: a };
      caret = { block: pos.block, offset: z };
    } else {
      if (e.shiftKey && caret) anchor ??= caret;
      else anchor = pos;
      caret = pos;
      // Ctrl+click on a link opens it.
      if ((e.ctrlKey || e.metaKey) && b?.text) {
        const text = await paper.text({ block: pos.block, offset: 0 }, { block: pos.block, offset: geo.get(pos.block)?.chars ?? 0 });
        const link = linkIn(text, pos.offset, pos.offset);
        if (link) void openLink(link.url);
      }
      // The button may be up again before the place is known: no drag then.
      dragging = held;
    }
    blink++;
  }
  async function pointermove(e: PointerEvent) {
    if (!dragging) return;
    latest = pagePoint(e);
    if (hitting) return;
    hitting = true;
    while (latest && dragging) {
      const p = latest;
      latest = null;
      const pos = await paper.hit(p.page, p.x, p.y).catch(() => null);
      if (pos && dragging && (info(pos.block)?.text || pos.block === anchor?.block)) caret = pos;
    }
    hitting = false;
  }
  function pointerup() {
    held = false;
    dragging = false;
    if (caret && anchor && caret.block === anchor.block && caret.offset === anchor.offset) anchor = null;
  }
  function selectBlock(id: number) {
    selected = id;
    caret = anchor = null;
    tab = "block";
    const kind = info(id)?.kind;
    // An equation is edited by its source: the caret goes there.
    if (kind === "equation" || kind === "raw" || (kind === "code" && !info(id)?.source)) focusSource();
  }
  function focusSource() {
    tab = "block";
    tick().then(() => document.querySelector<HTMLTextAreaElement>(".panel textarea.source")?.focus());
  }
  // ----- sections, from the outline -----
  /** The heading of the section the caret is in. */
  const currentSection = $derived.by(() => {
    if (!view) return null;
    const at = selected ?? caret?.block;
    let last: number | null = null;
    for (const b of view.blocks) {
      if (b.kind === "heading") last = b.id;
      if (b.id === at) break;
    }
    return last;
  });
  /** The section being dragged in the outline, and where it would go (`-1`: the end). */
  let dragged = $state<number | null>(null);
  let dropAt = $state<number | null>(null);
  function section(block: number, change: { before?: number | null; step?: number; level?: number }, done: string) {
    edit(() => ({ op: "section", block, ...change }), done);
  }
  function dropSection(before: number | null) {
    const block = dragged;
    dragged = null;
    dropAt = null;
    if (block !== null && block !== before) section(block, { before }, "Section moved");
  }
  function goto(id: number) {
    const b = info(id);
    if (!b) return;
    if (b.text) { caret = { block: id, offset: 0 }; anchor = null; selected = null; }
    else selectBlock(id);
    focusInput();
    shown();
  }

  // ----- fields of the panel -----
  // What is being typed in a field stays as typed while the edits it
  // makes come back (a view from an earlier keystroke must not undo the
  // later ones).
  let drafts = $state<Record<string, string>>({});
  const timers = new Map<string, { timer: ReturnType<typeof setTimeout>; send: () => void }>();
  const draft = (key: string, actual: string) => drafts[key] ?? actual;
  function drafted(key: string, value: string, make: (value: string) => Op) {
    drafts[key] = value;
    clearTimeout(timers.get(key)?.timer);
    const send = () => { timers.delete(key); edit(() => make(drafts[key] ?? value)); };
    timers.set(key, { timer: setTimeout(send, 200), send });
  }
  /** The field is left: its last edit goes now, then the document's value shows again. */
  function settled(key: string) {
    const waiting = timers.get(key);
    if (waiting) { clearTimeout(waiting.timer); waiting.send(); }
    enqueue(async () => { delete drafts[key]; });
  }
  function setMeta(change: Partial<Meta>) {
    edit(() => (view ? { op: "meta", meta: { ...view.meta, ...change } } : null));
  }
  function setLayout(change: Partial<Layout>) {
    edit(() => (view ? { op: "layout", layout: { ...view.layout, ...change } as Layout } : null));
  }
  const MM = 72 / 25.4;
  const mm = (pt: number) => Math.round((pt / MM) * 10) / 10;
  const lines = (text: string) => text.split("\n").map((l) => l.trim()).filter(Boolean);
  function setAuthor(i: number, change: Record<string, unknown>) {
    const authors = (view?.meta.authors ?? []).map((a, k) => (k === i ? { ...a, ...change } : a));
    setMeta({ authors });
  }
  function setTable(b: BlockInfo, rows: string[][], header = b.header, align?: ColumnAlign[]) {
    edit(() => ({ op: "table", block: b.id, rows, header, align }));
  }
  // ----- merged cells -----
  /** The cells picked in a table's panel: from a cell, shift-click to another. */
  let picked = $state<{ block: number; row: number; column: number; row2: number; column2: number } | null>(null);
  function pickCell(b: BlockInfo, row: number, column: number, extend: boolean) {
    if (extend && picked?.block === b.id) picked = { ...picked, row2: row, column2: column };
    else picked = { block: b.id, row, column, row2: row, column2: column };
  }
  /** The picked cells as a range (the merge grows over the merges it touches). */
  function pickedSpan(b: BlockInfo): Span | null {
    if (picked?.block !== b.id) return null;
    return {
      row: Math.min(picked.row, picked.row2), column: Math.min(picked.column, picked.column2),
      rows: Math.abs(picked.row2 - picked.row) + 1, columns: Math.abs(picked.column2 - picked.column) + 1,
    };
  }
  const inSpan = (s: Span, r: number, c: number) => r >= s.row && r < s.row + s.rows && c >= s.column && c < s.column + s.columns;
  const covered = (b: BlockInfo, r: number, c: number) => b.spans.some((s) => inSpan(s, r, c) && (s.row !== r || s.column !== c));
  const spanAt = (b: BlockInfo, r: number, c: number) => b.spans.find((s) => s.row === r && s.column === c);
  function isPicked(b: BlockInfo, r: number, c: number) {
    const s = pickedSpan(b);
    return !!s && s.rows * s.columns > 1 && inSpan(s, r, c);
  }
  /** The cell of a table the caret is in, on the page: the panel acts on it. */
  $effect(() => {
    const at = caret;
    if (!at) return;
    const b = view?.blocks.find((x) => x.id === at.block);
    if (b?.kind !== "table") return;
    const starts = [0, ...(geo.get(b.id)?.pieces ?? [])];
    let k = starts.filter((s) => s <= at.offset).length - 2;
    if (k < 0) return;
    for (const [row, cells] of b.rows.entries()) {
      if (k < cells.length) {
        untrack(() => pickCell(b, row, k, false));
        return;
      }
      k -= cells.length;
    }
  });
  /** Inserts or removes a row (a column) of a table: at the picked cell, or at the end. */
  function tableLine(b: BlockInfo, at: number, column: boolean, remove: boolean) {
    edit(() => ({ op: "line", block: b.id, at, column, remove }));
    picked = null;
  }
  function mergeCells(b: BlockInfo, split: boolean) {
    const span = pickedSpan(b);
    if (!span) return;
    edit(() => ({ op: "merge", block: b.id, span, split }));
    picked = null;
  }
  /** Sets the width of a column, in percent of the text's width (empty: as wide as its text). */
  function widenColumn(b: BlockInfo, column: number, percent: string) {
    const columns = b.rows[0]?.length ?? 0;
    const value = Math.min(100, Math.max(0, parseFloat(percent.replace(",", ".")) || 0)) / 100;
    const widths = Array.from({ length: columns }, (_, c) => (c === column ? value : b.widths[c] ?? 0));
    edit(() => ({ op: "table", block: b.id, rows: b.rows, header: b.header, widths }));
  }
  function alignColumn(b: BlockInfo, column: number, to: ColumnAlign) {
    const columns = b.rows[0]?.length ?? 0;
    const align = Array.from({ length: columns }, (_, c) => (c === column ? to : b.align[c] ?? "left"));
    setTable(b, b.rows, b.header, align);
  }

  // ----- spelling -----
  /** Misspelled words are underlined (a setting of this computer). */
  let spellingOn = $state((() => { try { return localStorage.getItem("decker.spelling") !== "off"; } catch { return true; } })());
  function setSpelling(on: boolean) {
    spellingOn = on;
    try { localStorage.setItem("decker.spelling", on ? "on" : "off"); } catch { /* not kept */ }
  }
  let spellMenu = $state<null | { x: number; y: number; found: Found; word: string; suggestions: string[] }>(null);
  /** A right click on a misspelled word: what could replace it. */
  async function contextmenu(e: MouseEvent) {
    if (!view || !spellingOn) return;
    const p = pagePoint(e);
    if (!p) return;
    e.preventDefault();
    const pos = await paper.hit(p.page, p.x, p.y).catch(() => null);
    if (!pos) return;
    const f = (view.misspelled ?? []).find((m) => m.block === pos.block && pos.offset >= m.start && pos.offset <= m.end);
    if (!f) return;
    const [word, suggestions] = await paper.spellingSuggest(f);
    spellMenu = { x: e.clientX, y: e.clientY, found: f, word, suggestions };
  }
  function correct(found: Found, word: string, by: string) {
    spellMenu = null;
    edit(() => ({ op: "replace", query: word, with: by, case: true, only: found }));
  }
  function acceptWord(word: string, save: boolean) {
    spellMenu = null;
    enqueue(() => paper.spellingAccept(word, save));
    refresh(save ? `“${word}” added to your words` : `“${word}” ignored`);
  }
  async function addDictionary() {
    const picked = await openDialog({ multiple: false, filters: [{ name: "Hunspell dictionary (.dic, with its .aff beside it)", extensions: ["dic"] }] });
    if (typeof picked !== "string") return;
    try {
      const name = await paper.addDictionary(picked);
      refresh(`Dictionary ${name} added`);
    } catch (e) {
      status = String(e);
    }
  }
  /** What the Document tab says of the dictionary. */
  const dictionaryName = $derived(!view?.dictionary ? null : view.dictionary === "bundled" ? "bundled with decker" : view.dictionary.split(/[\\/]/).pop());

  // ----- comments -----
  /** The name shown with one's comments (a setting of this computer). */
  let myName = $state((() => { try { return localStorage.getItem("decker.author") ?? ""; } catch { return ""; } })());
  function setMyName(name: string) {
    myName = name.trim();
    try { localStorage.setItem("decker.author", myName); } catch { /* not kept */ }
  }
  // The app's own name for tracked changes too.
  $effect(() => { paper.setAuthor(myName).catch(() => {}); });
  let commentDraft = $state<null | { from: Pos; to: Pos; text: string; quote: string }>(null);
  /** The comment clicked in the list; else the one at the caret. */
  let pickedComment = $state<number | null>(null);
  const caretComment = $derived(
    caret && view ? (view.comments ?? []).findIndex((c) => !c.resolved && c.place && c.place.block === caret!.block && caret!.offset >= c.place.start && caret!.offset <= c.place.end) : -1,
  );
  const currentComment = $derived(pickedComment ?? (caretComment >= 0 ? caretComment : null));
  let editingComment = $state<number | null>(null);
  let editText = $state("");
  let replyText = $state("");
  let showResolved = $state(false);
  const isoNow = () => new Date().toISOString().replace(/\.\d+Z$/, "Z");
  function when(date: string | undefined): string {
    if (!date) return "";
    const d = new Date(date);
    return isNaN(d.getTime()) ? date : d.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
  }
  // ----- links -----
  /** The link being made or changed: `[label](url)` in place of from…to. */
  let counted = $state<WordCount | null>(null);
  let countClose = $state<HTMLButtonElement | null>(null);
  /** The word count of the document and of the selection (Ctrl+Shift+G). */
  async function showCount() {
    if (!view) return;
    const r = range();
    try {
      counted = await paper.count(r ? r[0] : null, r ? r[1] : null);
      setTimeout(() => countClose?.focus(), 0);
    } catch (e) {
      status = String(e);
    }
  }
  function closeCount() {
    counted = null;
    focusInput();
  }

  let linking = $state<null | { from: Pos; to: Pos; label: string; url: string; existing: boolean }>(null);
  let linkInput = $state<HTMLInputElement | null>(null);
  const LINK = /\[([^\]\n]+)\]\(([^)\s]+)\)/g;
  /** A link on the selected words, or the link the caret is in, to change (Ctrl+K). */
  async function startLink() {
    if (!view || !caret) return;
    const r = range();
    if (r && r[0].block !== r[1].block) { status = "Select words of one paragraph to link"; return; }
    const block = caret.block;
    if (!info(block)) return;
    const text = await paper.text({ block, offset: 0 }, { block, offset: geo.get(block)?.chars ?? 0 });
    const [a, z] = r ? [r[0].offset, r[1].offset] : [caret.offset, caret.offset];
    const found = linkIn(text, a, z);
    if (found) {
      linking = { from: { block, offset: found.start }, to: { block, offset: found.end }, label: found.label, url: found.url, existing: true };
      await tick();
      linkInput?.focus();
      return;
    }
    const words = Array.from(text).slice(a, z).join("");
    const address = /^(https?:\/\/|www\.|mailto:)\S+$/.test(words.trim());
    linking = { from: { block, offset: a }, to: { block, offset: z }, label: address ? "" : words, url: address ? words.trim() : "", existing: false };
    await tick();
    linkInput?.focus();
  }
  /** The link `[label](url)` or bare address of `text` around a…z (offsets in characters). */
  function linkIn(text: string, a: number, z: number) {
    for (const m of text.matchAll(LINK)) {
      const start = Array.from(text.slice(0, m.index)).length;
      const end = start + Array.from(m[0]).length;
      if (start <= a && z <= end) return { start, end, label: m[1], url: m[2] };
    }
    for (const m of text.matchAll(/(?:https?:\/\/|www\.)[^\s]+?(?=[.,;:!?'")\]}]*(?:\s|$))/g)) {
      const start = Array.from(text.slice(0, m.index)).length;
      const end = start + Array.from(m[0]).length;
      if (start <= a && z <= end) return { start, end, label: m[0], url: m[0] };
    }
    return null;
  }
  /** Opens the link of the dialog, or the one clicked with Ctrl, in the browser. */
  async function openLink(url: string) {
    try {
      await paper.openLink(url);
      status = `Opened ${url}`;
    } catch (e) {
      status = String(e);
    }
  }
  function closeLink() {
    linking = null;
    focusInput();
  }
  function applyLink() {
    const l = linking;
    if (!l) return;
    let url = l.url.trim().replace(/ /g, "%20").replace(/\)/g, "%29");
    if (!url) { status = "Type the address of the link"; return; }
    // `example.org` is a web address.
    if (!/^[a-z][a-z0-9+.-]*:/i.test(url) && !url.startsWith("www.")) url = `https://${url}`;
    const label = l.label.trim().replace(/\[/g, "(").replace(/\]/g, ")");
    // An address shown as it is links by itself.
    const bare = (!label || label === url) && /^(https?:\/\/|www\.)/.test(url);
    const text = bare ? url : `[${label || url}](${url})`;
    closeLink();
    edit(() => ({ op: "type", from: l.from, to: l.to, text }), l.existing ? "Link changed" : "Link added");
  }
  function removeLink() {
    const l = linking;
    if (!l) return;
    closeLink();
    edit(() => ({ op: "type", from: l.from, to: l.to, text: l.label }), "Link removed");
  }
  function linkKey(e: KeyboardEvent) {
    if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); closeLink(); }
    else if (e.key === "Enter") { e.preventDefault(); applyLink(); }
  }

  // ----- tracked changes -----
  const tracking = $derived(!!view?.meta.track_changes);
  function toggleTracking() {
    const on = !tracking;
    edit(() => ({ op: "track", on }), on ? "Changes are tracked: what you type is marked, what you delete struck" : "Changes are no longer tracked");
  }
  /** Selects the next tracked change (the one before, `back`). */
  async function goChange(back: boolean) {
    if (!view) return;
    const at = (back ? range()?.[0] : range()?.[1]) ?? caret ?? (view.blocks[0] ? { block: view.blocks[0].id, offset: 0 } : null);
    if (!at) return;
    const found = await paper.nextChange(at, back);
    if (!found) { status = "There is no tracked change"; return; }
    [anchor, caret] = found;
    selected = null;
    await tick();
    scroller?.querySelector(".selection-mark")?.scrollIntoView({ block: "center", inline: "nearest" });
  }
  /** Accepts or rejects the change at the caret or in the selection (or all), then goes to the next. */
  async function review(accept: boolean, all = false) {
    await edit(() => {
      if (all) return { op: "changes", accept };
      if (!caret) return null;
      const r = range() ?? [caret, caret];
      return { op: "changes", from: r[0], to: r[1], accept };
    }, `${all ? "All changes" : "Change"} ${accept ? "accepted" : "rejected"}`);
    if (!all && view && view.changes > 0) await goChange(false);
  }
  const CHANGES = [
    { value: "next", label: "Next change", title: "Select the next tracked change" },
    { value: "previous", label: "Previous change", title: "Select the tracked change before" },
    { value: "accept", label: "Accept", title: "Keep the change at the caret or in the selection, then go to the next" },
    { value: "reject", label: "Reject", title: "Undo the change at the caret or in the selection, then go to the next" },
    { value: "accept-all", label: "Accept all", title: "Keep every tracked change of the document" },
    { value: "reject-all", label: "Reject all", title: "Undo every tracked change of the document" },
  ];
  function pickChange(value: string) {
    if (value === "next" || value === "previous") return void goChange(value === "previous");
    void review(value.startsWith("accept"), value.endsWith("-all"));
  }

  /** An entry of the index: the selected words, or the entry the caret is in. */
  let indexing = $state<null | { from: Pos; to: Pos; term: string; existing: boolean }>(null);
  let indexInput = $state<HTMLInputElement | null>(null);
  async function startIndex() {
    if (!caret) return;
    const r = range();
    const existing = style.index !== undefined && style.index !== null;
    if (!r && !existing) { status = "Select the words to put in the index"; return; }
    const [from, to] = r ?? [caret, caret];
    indexing = { from, to, term: existing ? style.index ?? "" : "", existing };
    await tick();
    indexInput?.focus();
  }
  function closeIndex() {
    indexing = null;
    focusInput();
  }
  function applyIndex(remove = false) {
    const x = indexing;
    if (!x) return;
    closeIndex();
    const index = remove ? null : x.term.trim();
    edit(() => ({ op: "style", from: x.from, to: x.to, change: { index } }), remove ? "Index entry removed" : x.existing ? "Index entry changed" : "Index entry added");
  }
  function indexKey(e: KeyboardEvent) {
    if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); closeIndex(); }
    else if (e.key === "Enter") { e.preventDefault(); applyIndex(); }
  }

  /** A comment on the selected words (or the word at the caret): typed in the Comments tab. */
  async function startComment() {
    if (!view) return;
    const r = range();
    let from: Pos, to: Pos;
    if (r) {
      from = r[0];
      to = r[0].block === r[1].block ? r[1] : { block: r[0].block, offset: geo.get(r[0].block)?.chars ?? r[0].offset };
    } else if (caret && info(caret.block)?.text) {
      const [a, z] = await paper.word(caret);
      from = { block: caret.block, offset: a };
      to = { block: caret.block, offset: z };
    } else {
      status = "Select the words to comment on";
      return;
    }
    if (from.offset === to.offset) { status = "Select the words to comment on"; return; }
    const quote = await paper.text(from, to);
    tab = "comments";
    commentDraft = { from, to, text: "", quote };
    await tick();
    document.querySelector<HTMLTextAreaElement>(".comment-draft textarea")?.focus();
  }
  function addComment() {
    const d = commentDraft;
    if (!d || !d.text.trim()) return;
    commentDraft = null;
    edit(() => ({ op: "comment", from: d.from, to: d.to, text: d.text.trim(), author: myName, date: isoNow() }), "Comment added");
  }
  function goToComment(i: number) {
    if (pickedComment !== i) { replyText = ""; editingComment = null; }
    pickedComment = i;
    const place = view?.comments[i]?.place;
    if (!place) return;
    selected = null;
    anchor = { block: place.block, offset: place.start };
    caret = { block: place.block, offset: place.end };
    shown();
  }
  function replyTo(i: number) {
    const text = replyText.trim();
    if (!text) return;
    replyText = "";
    edit(() => ({ op: "comment_reply", index: i, text, author: myName, date: isoNow() }));
  }
  function saveComment(i: number) {
    const text = editText.trim();
    editingComment = null;
    if (text) edit(() => ({ op: "comment_edit", index: i, text }));
  }
  function removeComment(i: number) {
    pickedComment = null;
    edit(() => ({ op: "comment_remove", index: i }), "Comment deleted");
  }

  // ----- inserting -----
  const after = () => selected ?? caret?.block ?? view?.blocks[view.blocks.length - 1]?.id ?? null;
  function insert(what: "equation" | "table" | "code" | "raw" | "nomenclature" | "acronyms" | "contents" | "figures-list" | "tables-list" | "index") {
    edit(() => ({ op: "insert", after: after(), what }));
  }
  const PICTURES = ["png", "jpg", "jpeg", "gif", "svg", "webp", "typ"];
  async function insertFigure() {
    const picked = await openDialog({ multiple: false, filters: [{ name: "Picture or Typst figure", extensions: PICTURES }] });
    if (typeof picked === "string") edit(() => ({ op: "insert", after: after(), what: "figure", path: picked }), "Figure added");
  }
  async function replaceFigure(block: number) {
    const picked = await openDialog({ multiple: false, filters: [{ name: "Picture or Typst figure", extensions: PICTURES }] });
    if (typeof picked === "string") edit(() => ({ op: "figure", block, path: picked }));
  }
  /** A panel added to a figure (the picture it had becomes panel (a)), or a panel's picture replaced. */
  async function pickPanel(block: number, index: number | null) {
    const picked = await openDialog({ multiple: false, filters: [{ name: "Picture or Typst figure", extensions: PICTURES }] });
    if (typeof picked === "string") edit(() => ({ op: "panel", block, index, path: picked }), index === null ? "Panel added" : undefined);
  }

  // ----- the bibliography -----
  let bibOpen = $state(false);
  /** After a change the backend made on its own: the view again. */
  const refresh = (done = "") => enqueue(async () => { accept(await paper.view(known(), false)); if (done) status = done; });
  async function importBibliography() {
    const picked = await openDialog({ multiple: false, filters: [{ name: "Bibliography", extensions: ["bib", "yml", "yaml"] }] });
    if (typeof picked !== "string") return;
    await enqueue(async () => { const n = await paper.importBibliography(picked); status = `Bibliography imported: ${n} entr${n > 1 ? "ies" : "y"}`; });
    refresh();
  }
  /** A journal's CSL style, copied into the document and cited with. */
  async function addCitationStyle() {
    const picked = await openDialog({ multiple: false, title: "A citation style: a .csl file (the Zotero style repository has those of journals)", filters: [{ name: "CSL style", extensions: ["csl", "xml"] }] });
    if (typeof picked !== "string") return;
    await enqueue(async () => { const title = await paper.addCitationStyle(picked); status = `Citation style: ${title}`; });
    refresh();
  }
  /** The layout of a LaTeX document or class, a Typst template, a Word document or template. */
  async function layoutFrom() {
    const picked = await openDialog({ multiple: false, title: "The layout of a LaTeX, Typst or Word file", filters: [{ name: "LaTeX, Typst, Word", extensions: ["tex", "cls", "sty", "typ", "docx", "dotx"] }] });
    if (typeof picked !== "string") return;
    await enqueue(async () => {
      const notes = await paper.layoutFrom(picked);
      status = notes.length ? `Layout read; not read: ${notes.join("; ")}` : "Layout read";
    });
    refresh();
  }
  /** A Typst template of the user's, copied into the document and applied. */
  async function addTemplate() {
    const picked = await openDialog({ multiple: false, title: "A Typst template: a .typ file defining a function `template`", filters: [{ name: "Typst", extensions: ["typ"] }] });
    if (typeof picked !== "string") return;
    await enqueue(async () => { const n = await paper.addTemplate(picked); status = `Template applied (${n} file${n === 1 ? "" : "s"} copied)`; });
    refresh();
  }
  // ----- the notations -----
  let notations = $state<NotationsInfo | null>(null);
  let notationsOpen = $state(false);
  /** The preview with LaTeX is shown; what is being typed is applied first. */
  let latexOpen = $state(false);
  const previewLatex = () => enqueue(async () => { latexOpen = true; });
  let notationFilter = $state("");
  /** The notations again, and the pages they changed. */
  const renotate = (done = "") => enqueue(async () => { notations = await paper.notationsInfo(); accept(await paper.view(known(), false)); if (done) status = done; });
  async function importNotations() {
    const picked = await openDialog({ multiple: false, filters: [{ name: "Notations", extensions: ["toml"] }] });
    if (typeof picked !== "string") return;
    await enqueue(async () => { const n = await paper.importNotations(picked); status = `Notations imported: ${n} entr${n > 1 ? "ies" : "y"}`; });
    renotate();
  }
  /** A notation as `$name$`, an acronym as `@name`, typed at the caret. */
  function insertNotation(e: { name: string; kind: string; arguments: number }) {
    const call = e.arguments ? `${e.name}(${Array(e.arguments).fill("x").join(", ")})` : e.name;
    const text = e.kind === "notation" ? `$${call}$` : `@${e.name}`;
    if (cite(text)) { focusInput(); return; }
    paper.copyText(text).then(() => (status = `Copied ${text}: paste it in the text`)).catch(() => {});
  }
  function toggleTag(tag: string) {
    if (!notations) return;
    const tags = notations.used_tags.includes(tag) ? notations.used_tags.filter((t) => t !== tag) : [...notations.used_tags, tag];
    enqueue(() => paper.notationUse(null, tags));
    renotate("Notation tags changed");
  }
  $effect(() => {
    if (tab === "document" && view?.open && !notations) paper.notationsInfo().then((n) => (notations = n)).catch(() => {});
  });
  /** Types `@key` at the caret; false when there is none. */
  function cite(text: string): boolean {
    if (!caret) return false;
    typed(text);
    return true;
  }

  // ----- files -----
  async function load(f: () => Promise<PaperView>, done: string) {
    await enqueue(async () => {
      accept(await f(), true);
      const first = view?.blocks.find((b) => b.text);
      caret = first ? { block: first.id, offset: 0 } : null;
      anchor = null;
      selected = null;
      status = done;
      scroller?.scrollTo({ top: 0 });
    });
    focusInput();
  }
  const newDocument = () => load(paper.create, "New document");
  async function openDocument() {
    const picked = await openDialog({ multiple: false, filters: [{ name: "Document (paper.md)", extensions: ["md"] }] });
    if (typeof picked === "string") await load(() => paper.open(picked), `Opened ${picked}`);
  }
  /** What an import from LaTeX or Word reported, shown until it is closed. */
  let imported = $state<ImportReport | null>(null);
  async function importDocument(kind: "latex" | "word" | "markdown" | "typst") {
    const picked = await pickImport(kind);
    if (!picked) return;
    await load(() => paper.importDocument(picked.source, picked.folder), `Imported ${picked.source}`);
    imported = await paper.importReport();
  }
  async function saveAs() {
    const picked = await saveDialog({ defaultPath: view?.path ? undefined : "report", title: "A folder for the document (paper.md and its figures)" });
    if (!picked) return;
    await enqueue(async () => { status = `Saved ${await paper.save(picked)}`; accept(await paper.view(known(), false)); });
  }
  async function save() {
    if (!view?.path) return saveAs();
    await enqueue(async () => { status = `Saved ${await paper.save()}`; accept(await paper.view(known(), false)); });
  }
  async function exportAs(kind: "pdf" | "pdf-accepted" | "latex" | "typst" | "docx" | "markdown" | "pandoc") {
    const name = view?.name || "document";
    const picked = await saveDialog(
      kind === "pdf" || kind === "pdf-accepted" ? { defaultPath: `${name}.pdf`, filters: [{ name: "PDF", extensions: ["pdf"] }] }
      : kind === "docx" ? { defaultPath: `${name}.docx`, filters: [{ name: "Word", extensions: ["docx"] }] }
      : kind === "markdown" ? { defaultPath: `${name}.md`, filters: [{ name: "Markdown", extensions: ["md"] }] }
      : kind === "typst" ? { defaultPath: `${name}-typst`, title: "A folder for the Typst project (main.typ, figures, bibliography)" }
      : kind === "pandoc" ? { defaultPath: `${name}-pandoc`, title: "A folder for pandoc (paper.md, figures, bibliography)" }
      : { defaultPath: `${name}-latex`, title: "A folder for the LaTeX project (main.tex, figures, bibliography)" },
    );
    if (!picked) return;
    await enqueue(async () => {
      const warnings = await paper.export(kind, picked);
      status = warnings.length ? `Exported ${picked} — ${warnings.length} warning${warnings.length > 1 ? "s" : ""}: ${warnings.join("; ")}` : `Exported ${picked}`;
    });
  }
  async function closeDocument() {
    await paper.close();
    onleave();
  }

  // ----- unsaved changes -----
  let pending = $state<{ action: () => unknown } | null>(null);
  function guarded(action: () => unknown) {
    if (view?.dirty) pending = { action };
    else action();
  }
  async function answer(choice: "save" | "discard" | "cancel") {
    const p = pending;
    pending = null;
    if (!p || choice === "cancel") return;
    if (choice === "save") {
      await save();
      if (view?.dirty) return;
    }
    p.action();
  }
  function fileAction(f: () => unknown) {
    fileMenu = false;
    f();
  }

  function fitWidth() {
    if (scroller && pages[0]) zoom = Math.max(0.4, (scroller.clientWidth - 56) / pages[0].width);
  }

  onMount(() => {
    load(() => paper.view([], true), "").then(() => { if (focus !== null) goto(focus); });
    paper.importReport().then((report) => (imported = report)).catch(() => {});
    const un = listen("close-requested", () => { pending = { action: paper.quit }; });
    // The document changed from elsewhere (a command of another window, a test): shown again.
    const changed = listen("paper-changed", () => refresh());
    // A recovery copy of the changes not saved, every 20 seconds.
    const keep = setInterval(() => { if (view?.dirty) enqueue(() => paper.autosave()).catch(() => {}); }, 20000);
    return () => { un.then((f) => f()); changed.then((f) => f()); clearInterval(keep); };
  });

  /** The kinds of theorem-like blocks, as in deck-core's THEOREMS. */
  const THEOREMS: [string, string][] = [["theorem", "Theorem"], ["lemma", "Lemma"], ["proposition", "Proposition"], ["corollary", "Corollary"], ["definition", "Definition"], ["remark", "Remark"], ["example", "Example"], ["proof", "Proof"]];
  const KINDS = $derived([
    { value: "paragraph", label: "Paragraph", icon: Pilcrow, key: "Ctrl+Alt+0" },
    { value: "h1", label: "Section", icon: Heading1, key: "Ctrl+Alt+1" },
    { value: "h2", label: "Subsection", icon: Heading2, key: "Ctrl+Alt+2" },
    { value: "h3", label: "Subsubsection", icon: Heading3, key: "Ctrl+Alt+3" },
    { value: "bullets", label: "Bulleted list", icon: List },
    { value: "numbers", label: "Numbered list", icon: ListOrdered },
    { value: "equation", label: "Equation", icon: Sigma, title: "The paragraph's text becomes a display equation" },
    { value: "quote", label: "Quotation", icon: TextQuote, title: "A quotation set off from the text, indented (quote in LaTeX, the Quote style in Word)" },
    ...(view?.paragraph_styles ?? []).map((style) => ({ value: `style:${style}`, label: style, icon: Pilcrow, title: `A paragraph in the style ${style} of the document's Typst definitions (an environment in LaTeX, a paragraph style in Word)` })),
    ...THEOREMS.map(([kind, label]) => ({ value: `theorem:${kind}`, label, icon: ScrollText, title: kind === "proof" ? "A proof: not numbered, ended by a square" : `A ${kind}, numbered with the theorems (amsthm in LaTeX)` })),
  ]);
  /** The character styles: the one-argument functions of the Typst definitions. */
  const CHAR_STYLES = $derived([
    ...(view?.paragraph_styles ?? []).map((s) => ({ value: s, label: s, title: `The selected words in the style ${s} of the document's Typst definitions (a command in LaTeX, a character style in Word)` })),
    { value: "", label: "No character style", title: "The selected words in no style of the document's own" },
  ]);
  function setCharStyle(name: string) {
    edit(() => {
      const r = range();
      if (!r) return null;
      return { op: "style", from: r[0], to: r[1], change: { style: name || null } };
    });
    focusInput();
  }
  const CONTENTS = [
    { value: "contents", label: "Table of contents", title: "The sections with their pages, after the block of the caret (\\tableofcontents in LaTeX, a field Word fills)" },
    { value: "figures-list", label: "List of figures", title: "The captions of the figures with their pages (\\listoffigures in LaTeX)" },
    { value: "tables-list", label: "List of tables", title: "The captions of the tables with their pages (\\listoftables in LaTeX)" },
    { value: "index", label: "Index", title: "The terms marked in the text, in alphabetical order with their pages (\\printindex in LaTeX, an INDEX field in Word)" },
    { value: "pagebreak", label: "Page break", title: "The text after the caret starts a new page (Ctrl+Enter; \\clearpage in LaTeX, a page break in Word)" },
  ];
  function pickKind(value: string) {
    setKind(
      value === "paragraph" ? { type: "paragraph" }
      : value === "bullets" ? { type: "list_item", ordered: false }
      : value === "numbers" ? { type: "list_item", ordered: true }
      : value === "equation" ? { type: "equation" }
      : value === "quote" ? { type: "quote" }
      : value.startsWith("style:") ? { type: "styled", style: value.slice(6) }
      : value.startsWith("theorem:") ? { type: "theorem", kind: value.slice(8) }
      : { type: "heading", level: Number(value[1]) },
    );
  }
  const kindLabel = $derived.by(() => {
    const b = current;
    if (!b) return "Paragraph";
    if (b.kind === "heading") return ["Section", "Subsection", "Subsubsection"][b.level - 1] ?? `Heading ${b.level}`;
    if (b.kind === "list_item") return b.ordered ? "Numbered list" : "Bulleted list";
    if (b.kind === "theorem") return THEOREMS.find(([k]) => k === b.theorem)?.[1] ?? b.theorem;
    if (b.kind === "styled") return b.style;
    return { paragraph: "Paragraph", equation: "Equation", quote: "Quotation", figure: "Figure", table: "Table", code: "Listing", raw: "Typst block" }[b.kind];
  });
  /** Languages Typst colours and the listings package of LaTeX knows. */
  const CODE_LANGUAGES = ["python", "c", "c++", "rust", "java", "julia", "fortran", "matlab", "r", "bash", "javascript", "typescript", "sql", "html", "xml", "json", "yaml", "toml", "latex", "typst"];
  const errorOf = (id: number) => view?.errors.find((e) => e.id === id)?.message;
</script>

<svelte:window onkeydown={onwindowkey} onpointerup={pointerup} />

<div class="paper-editor">
  <header>
    <div class="file-menu">
      <button aria-haspopup="menu" aria-expanded={fileMenu} onclick={() => (fileMenu = !fileMenu)}>File{#if view?.dirty}<span class="dirty" title="Unsaved changes (Ctrl+S saves)" aria-label="Unsaved changes"></span>{/if}<ChevronDown class="caret" /></button>
      {#if fileMenu}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div class="menu-backdrop" onclick={() => (fileMenu = false)}></div>
        <div class="context-menu file" role="menu">
          <button role="menuitem" onclick={() => fileAction(() => guarded(newDocument))}>New document <kbd>Ctrl+N</kbd></button>
          <button role="menuitem" title="The paper.md of a document's folder" onclick={() => fileAction(() => guarded(openDocument))}>Open document… <kbd>Ctrl+O</kbd></button>
          <button role="menuitem" title="A LaTeX document (.tex) read into a new document: text, formulas, figures, tables, bibliography" onclick={() => fileAction(() => guarded(() => importDocument("latex")))}>Import LaTeX…</button>
          <button role="menuitem" title="A Word document (.docx) read into a new document: text, equations, pictures, tables, citations of Zotero, Mendeley, EndNote and Word" onclick={() => fileAction(() => guarded(() => importDocument("word")))}>Import Word…</button>
          <button role="menuitem" title="A Markdown document for pandoc (.md) read into a new document: its metadata, formulas, figures, tables, citations and pandoc-crossref's labels" onclick={() => fileAction(() => guarded(() => importDocument("markdown")))}>Import Markdown…</button>
          <button role="menuitem" title="A Typst document (.typ) read into a new document: headings, text, formulas, figures, tables, references, its rules as the layout; the rest kept as Typst" onclick={() => fileAction(() => guarded(() => importDocument("typst")))}>Import Typst…</button>
          <hr />
          <button role="menuitem" onclick={() => fileAction(save)}>Save <kbd>Ctrl+S</kbd></button>
          <button role="menuitem" onclick={() => fileAction(saveAs)}>Save as… <kbd>Ctrl+Shift+S</kbd></button>
          <hr />
          <button role="menuitem" onclick={() => fileAction(() => exportAs("pdf"))}>Export PDF…</button>
          {#if view?.changes}<button role="menuitem" title="A clean copy: the text as it would be with every tracked change accepted (the document keeps them)" onclick={() => fileAction(() => exportAs("pdf-accepted"))}>Export PDF with the changes accepted…</button>{/if}
          <button role="menuitem" title="A folder with main.tex, the figures and the bibliography" onclick={() => fileAction(() => exportAs("latex"))}>Export LaTeX…</button>
          <button role="menuitem" title="The export compiled by the LaTeX of this computer, shown here" onclick={() => fileAction(previewLatex)}>Preview with LaTeX…</button>
          <button role="menuitem" title="A folder with main.typ and what it reads, to compile with Typst" onclick={() => fileAction(() => exportAs("typst"))}>Export Typst…</button>
          <button role="menuitem" title="A Word file: styles, editable equations, references that follow their targets" onclick={() => fileAction(() => exportAs("docx"))}>Export Word…</button>
          <button role="menuitem" title="A copy of the document's Markdown file" onclick={() => fileAction(() => exportAs("markdown"))}>Export Markdown…</button>
          <button role="menuitem" title="A folder for pandoc: standard Markdown with LaTeX formulas, the pictures and the bibliography, to convert to HTML, EPUB, ODT… (pandoc-crossref numbers the references)" onclick={() => fileAction(() => exportAs("pandoc"))}>Export for pandoc…</button>
          <hr />
          <button role="menuitem" title="Back to the presentations" onclick={() => fileAction(() => guarded(closeDocument))}>Close document</button>
        </div>
      {/if}
    </div>
    <button class="icon" title="Undo (Ctrl+Z)" aria-label="Undo" disabled={!view?.can_undo} onclick={() => undo(false)}><Undo2 /></button>
    <button class="icon" title="Redo (Ctrl+Y)" aria-label="Redo" disabled={!view?.can_redo} onclick={() => undo(true)}><Redo2 /></button>
    <span class="sep"></span>
    <MenuButton label={kindLabel ?? "Paragraph"} title="What the block is" items={KINDS} onpick={pickKind} />
    <button class="icon" class:on={style.bold} title="Bold (Ctrl+B)" aria-label="Bold" onclick={() => setStyle("bold")}><Bold /></button>
    <button class="icon" class:on={style.italic} title="Italic (Ctrl+I)" aria-label="Italic" onclick={() => setStyle("italic")}><Italic /></button>
    <button class="icon" class:on={style.underline} title="Underline (Ctrl+U)" aria-label="Underline" onclick={() => setStyle("underline")}><UnderlineIcon /></button>
    <button class="icon" class:on={style.strike} title="Strikethrough (Ctrl+Shift+X)" aria-label="Strikethrough" onclick={() => setStyle("strike")}><Strikethrough /></button>
    <button class="icon" class:on={style.script === "super"} title="Superscript (Ctrl+Shift+=)" aria-label="Superscript" onclick={() => setStyle("super")}><SuperscriptIcon /></button>
    <button class="icon" class:on={style.script === "sub"} title="Subscript (Ctrl+=)" aria-label="Subscript" onclick={() => setStyle("sub")}><SubscriptIcon /></button>
    <button class="icon" class:on={style.smallcaps} title="Small capitals (Ctrl+Shift+K)" aria-label="Small capitals" onclick={() => setStyle("smallcaps")}><SmallCaps /></button>
    <button class="icon" class:on={style.highlight} title="Highlight, as with a marker pen (Ctrl+Shift+H)" aria-label="Highlight" onclick={() => setStyle("highlight")}><Highlighter /></button>
    {#if view?.paragraph_styles.length}
      <MenuButton label={style.style ?? "Character style"} title="Put the selected words in a style of the document's Typst definitions, a function of one argument (#let term(it) = …)" items={CHAR_STYLES} onpick={setCharStyle} />
    {/if}
    <span class="sep"></span>
    <button aria-label="Equation" title="A display equation, in Typst math syntax" onclick={() => insert("equation")}><Sigma /><span class="label">Equation</span></button>
    <button aria-label="Figure" title="A picture or a Typst figure, with a caption" onclick={insertFigure}><ImageIcon /><span class="label">Figure</span></button>
    <button aria-label="Drawing" title="A drawing made with the shapes, arrows, text and formulas of the slides, as a figure" onclick={insertDrawing}><PenTool /><span class="label">Drawing</span></button>
    <button aria-label="Table" title="A table with a caption" onclick={() => insert("table")}><TableIcon /><span class="label">Table</span></button>
    <button aria-label="Listing" title="A listing of code (a program, an algorithm) with its caption, coloured by its language" onclick={() => insert("code")}><SquareCode /><span class="label">Listing</span></button>
    <button aria-label="Typst" title="Typst markup typeset as it is, with what LaTeX gets in its place" onclick={() => insert("raw")}><Code /><span class="label">Typst</span></button>
    <button aria-label="Link" title="Link the selected words to an address, or change the link the caret is in (Ctrl+K)" onclick={startLink}><LinkIcon /><span class="label">Link</span></button>
    <button aria-label="Comment" title="Comment on the selected words, or the word at the caret (Ctrl+Alt+M)" onclick={startComment}><MessageSquarePlus /><span class="label">Comment</span></button>
    <button class="icon" class:on={tracking} aria-label="Track changes" title="Track changes: what you type is marked, what you delete struck, in your colour (Ctrl+Shift+E)" onclick={toggleTracking}><FileDiff /></button>
    <MenuButton label={view?.changes ? `Changes (${view.changes})` : "Changes"} title="Go through the tracked changes, accept or reject them" items={CHANGES} onpick={pickChange} />
    <button class="icon" class:on={style.index !== undefined && style.index !== null} aria-label="Index entry" title="Put the selected words in the index, or change the entry the caret is in (Alt+Shift+X)" onclick={startIndex}><TagIcon /></button>
    <MenuButton label="Contents" icon={ListTree} title="A table of contents, a list of figures or of tables, the index, a page break" items={CONTENTS} onpick={(v) => (v === "pagebreak" ? pageBreak() : insert(v as "contents" | "figures-list" | "tables-list" | "index"))} />
    <span class="sep"></span>
    <button class="icon" class:on={!!finding} title="Find and replace (Ctrl+F, Ctrl+H)" aria-label="Find and replace" onclick={() => (finding ? closeFind() : openFind(false))}><Search /></button>
    <span class="spacer"></span>
    <button aria-label="LaTeX" title="The document as LaTeX typesets it, with the class of its layout: the export is compiled by the LaTeX of this computer" onclick={previewLatex}><ScanEye /><span class="label">LaTeX</span></button>
    <button aria-label="PDF" title="Export the document as a PDF file" onclick={() => exportAs("pdf")}><FileDown /><span class="label">PDF</span></button>
  </header>

  <nav class="outline" aria-label="Outline">
    <h3>Outline</h3>
    {#if view}
      <button class="entry title" title="The title block: see Document" onclick={() => { tab = "document"; scroller?.scrollTo({ top: 0, behavior: "smooth" }); }}>{view.meta.title || "Untitled"}</button>
      {#each view.outline as item}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="section-row" class:drop={dropAt === item.id} ondragover={(e) => { if (dragged !== null) { e.preventDefault(); dropAt = item.id; } }} ondragleave={() => { if (dropAt === item.id) dropAt = null; }} ondrop={(e) => { e.preventDefault(); dropSection(item.id); }}>
          <button class="entry" class:on={(selected ?? caret?.block) === item.id} class:current={currentSection === item.id} draggable="true" title="Drag to move the section, with its subsections" style:padding-left="{8 + (item.level - 1) * 14}px" ondragstart={(e) => { dragged = item.id; e.dataTransfer?.setData("text/plain", String(item.id)); }} ondragend={() => { dragged = null; dropAt = null; }} onclick={() => goto(item.id)}>
            <span class="grow">{item.text || "(empty)"}</span><span class="page-no">{item.page + 1}</span>
          </button>
          {#if currentSection === item.id}
            <span class="section-tools">
              <button title="Move the section before the one above" onclick={() => section(item.id, { step: -1 }, "Section moved up")}>↑</button>
              <button title="Move the section after the one below" onclick={() => section(item.id, { step: 1 }, "Section moved down")}>↓</button>
              <button title="A level up: its subsections too" onclick={() => section(item.id, { level: -1 }, "Section a level up")}>←</button>
              <button title="A level down: its subsections too" onclick={() => section(item.id, { level: 1 }, "Section a level down")}>→</button>
            </span>
          {/if}
        </div>
      {/each}
      {#if dragged !== null}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="section-end" class:drop={dropAt === -1} ondragover={(e) => { e.preventDefault(); dropAt = -1; }} ondrop={(e) => { e.preventDefault(); dropSection(null); }}>At the end</div>
      {/if}
      {#if view.errors.length}
        <h3 class="problems">Problems</h3>
        {#each view.errors as e}
          <button class="entry error" title={e.message} onclick={() => goto(e.id)}>{e.message}</button>
        {/each}
      {/if}
    {/if}
  </nav>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="pages" bind:this={scroller} onpointerdown={pointerdown} onpointermove={pointermove} oncontextmenu={contextmenu}>
    <textarea class="keys" bind:this={input} aria-label="Document text" autocomplete="off" autocapitalize="off" spellcheck="false"
              {oninput} {onkeydown} {onpaste}
              oncompositionstart={() => (composing = true)}
              oncompositionend={() => { composing = false; oninput(); }}></textarea>
    {#each pages as page, i (i)}
      <div class="page" data-page={i} style:width="{page.width * zoom}px" style:height="{page.height * zoom}px">
        <svg class="sheet" viewBox="0 0 {page.width} {page.height}" aria-hidden="true">{@html page.svg}</svg>
        <svg class="marks" viewBox="0 0 {page.width} {page.height}" aria-hidden="true">
          {#each marks[i]?.errors ?? [] as r}<rect class="error-mark" x={r.x - 2} y={r.y - 2} width={r.width + 4} height={r.height + 4} />{/each}
          {#each marks[i]?.comments ?? [] as r}<rect class="comment-mark" class:on={r.on} x={r.x} y={r.y} width={Math.max(r.width, 2)} height={r.height} />{/each}
          {#each marks[i]?.found ?? [] as r}<rect class="found-mark" x={r.x} y={r.y} width={Math.max(r.width, 2)} height={r.height} />{/each}
          {#each marks[i]?.spelling ?? [] as r}<path class="spell-mark" d={squiggle(r)} />{/each}
          {#each marks[i]?.selection ?? [] as r}<rect class="selection-mark" x={r.x} y={r.y} width={Math.max(r.width, 2)} height={r.height} />{/each}
          {#each marks[i]?.breaks ?? [] as b}
            <line class="break-mark" x1={b.left} x2={b.right} y1={b.y + 6} y2={b.y + 6} />
            <text class="break-label" x={(b.left + b.right) / 2} y={b.y + 9}>Page break</text>
          {/each}
          {#each marks[i]?.block ?? [] as r}<rect class="block-mark" x={r.x - 3} y={r.y - 3} width={r.width + 6} height={r.height + 6} rx="2" />{/each}
          {#if marks[i]?.caret}
            {@const c = marks[i].caret}
            {#key blink}<rect class="caret-mark" x={c.x - 0.4} y={c.y} width="0.9" height={c.height} />{/key}
          {/if}
        </svg>
      </div>
    {/each}
  </div>

  {#if spellMenu}
    {@const m = spellMenu}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div class="menu-backdrop" onclick={() => (spellMenu = null)} oncontextmenu={(e) => { e.preventDefault(); spellMenu = null; }}></div>
    <div class="context-menu spelling" role="menu" style="left: {m.x}px; top: {m.y}px">
      {#each m.suggestions as w}
        <button role="menuitem" class="suggestion" onclick={() => correct(m.found, m.word, w)}>{w}</button>
      {:else}
        <button role="menuitem" disabled>No suggestions</button>
      {/each}
      <hr />
      <button role="menuitem" title="Kept in your words on this computer: right in every document" onclick={() => acceptWord(m.word, true)}>Add to dictionary</button>
      <button role="menuitem" title="Right until decker closes" onclick={() => acceptWord(m.word, false)}>Ignore all</button>
    </div>
  {/if}

  {#if linking}
    <div class="find-bar link-bar" role="dialog" aria-label="Link">
      <div class="line">
        <input placeholder="Text shown" aria-label="Text shown" bind:value={linking.label} onkeydown={linkKey} />
      </div>
      <div class="line">
        <input bind:this={linkInput} placeholder="Address (https://…, mailto:…)" aria-label="Address" spellcheck="false" bind:value={linking.url} onkeydown={linkKey} />
      </div>
      <div class="line">
        <button onclick={applyLink}>{linking.existing ? "Change" : "Link"}</button>
        {#if linking.existing}<button onclick={removeLink}>Remove link</button><button title="In the browser (Ctrl+click on a link)" onclick={() => linking && openLink(linking.url)}>Open</button>{/if}
        <button onclick={closeLink}>Cancel</button>
      </div>
    </div>
  {/if}

  {#if indexing}
    <div class="find-bar link-bar" role="dialog" aria-label="Index entry">
      <div class="line">
        <input bind:this={indexInput} placeholder="Term (empty: the words themselves)" aria-label="Index term" bind:value={indexing.term} onkeydown={indexKey} />
      </div>
      <div class="line">
        <button onclick={() => applyIndex()}>{indexing.existing ? "Change" : "Add to index"}</button>
        {#if indexing.existing}<button onclick={() => applyIndex(true)}>Remove entry</button>{/if}
        <button onclick={closeIndex}>Cancel</button>
      </div>
    </div>
  {/if}

  {#if finding}
    <div class="find-bar" role="search">
      <div class="line">
        <input bind:this={findInput} placeholder="Find" aria-label="Find" spellcheck="false" bind:value={finding.query} oninput={() => research(true)} onkeydown={(e) => findKey(e, false)} />
        <span class="count" aria-live="polite">{founds.length ? `${foundAt >= 0 ? foundAt + 1 : "–"} of ${founds.length}` : finding.query ? "None" : ""}</span>
        <button class="icon" class:on={finding.matchCase} title="Match case" aria-label="Match case" aria-pressed={finding.matchCase} onclick={() => { if (finding) finding.matchCase = !finding.matchCase; research(true); }}>Aa</button>
        <button class="icon" title="Previous (Shift+Enter)" aria-label="Previous" onclick={() => step(-1)}><ChevronUp /></button>
        <button class="icon" title="Next (Enter)" aria-label="Next" onclick={() => step(1)}><ChevronDown /></button>
        <button class="icon" title="Close (Esc)" aria-label="Close find" onclick={closeFind}><X /></button>
      </div>
      <div class="line">
        <input bind:this={replaceInput} placeholder="Replace with" aria-label="Replace with" spellcheck="false" bind:value={finding.replacement} onkeydown={(e) => findKey(e, true)} />
        <button title="Replaces this occurrence and goes to the next (Enter)" disabled={!founds.length} onclick={replaceOne}>Replace</button>
        <button title="Replaces every occurrence, as one step to undo" disabled={!founds.length} onclick={replaceAll}>Replace all</button>
      </div>
    </div>
  {/if}

  <aside class="panel">
    <div class="tabs" role="tablist">
      <button role="tab" aria-selected={tab === "block"} class:on={tab === "block"} onclick={() => (tab = "block")}>Block</button>
      <button role="tab" aria-selected={tab === "document"} class:on={tab === "document"} onclick={() => (tab = "document")}>Document</button>
      <button role="tab" aria-selected={tab === "layout"} class:on={tab === "layout"} onclick={() => (tab = "layout")}>Layout</button>
      <button role="tab" aria-selected={tab === "comments"} class:on={tab === "comments"} onclick={() => (tab = "comments")}>Comments{#if view?.comments?.some((c) => !c.resolved)}<span class="count-badge">{view.comments.filter((c) => !c.resolved).length}</span>{/if}</button>
    </div>
    {#if view && tab === "block"}
      {@const b = current}
      {#if !b}
        <p class="muted">Click in the text to type, or on an equation, a figure or a table to change it.</p>
      {:else}
        <h3>{kindLabel}</h3>
        {#if errorOf(b.id)}<p class="error-text">{errorOf(b.id)}</p>{/if}
        {#if b.kind === "equation" || b.kind === "raw"}
          <label>{b.kind === "equation" ? "Typst math" : "Typst markup"}
            <textarea class="source" rows={b.kind === "equation" ? 4 : 8} spellcheck="false" value={draft(`${b.id}:source`, b.source)}
                      oninput={(e) => drafted(`${b.id}:source`, e.currentTarget.value, (typst) => ({ op: "source", block: b.id, typst }))}
                      onblur={() => settled(`${b.id}:source`)}></textarea>
          </label>
          {#if b.kind === "equation"}
            <p class="muted">As in Typst: <code>c^2 = g/k tanh(k h)</code>, <code>&amp;</code> aligns, <code>\</code> breaks the line. The LaTeX export translates it.</p>
          {:else}
            <label>LaTeX in its place
              <textarea rows="5" spellcheck="false" value={draft(`${b.id}:latex`, b.latex)}
                        oninput={(e) => drafted(`${b.id}:latex`, e.currentTarget.value, (latex) => ({ op: "source", block: b.id, typst: drafts[`${b.id}:source`] ?? b.source, latex }))}
                        onblur={() => settled(`${b.id}:latex`)}></textarea>
            </label>
            <p class="muted">Without it, the LaTeX export leaves the block out and says so.</p>
          {/if}
        {/if}
        {#if b.kind === "figure"}
          {#if b.panels.length === 0}
            <div class="row"><span class="grow file" title={b.src}>{b.src}</span>{#if isDrawing(b.src)}<button class="primary" title="Opens the drawing with the tools of the slides (also a double click on it)" onclick={() => draw(b.id)}>Edit drawing…</button>{/if}<button onclick={() => replaceFigure(b.id)}>Replace…</button></div>
          {:else}
            {#each b.panels as panel, k}
              <fieldset class="subfigure" aria-label="Panel {String.fromCharCode(97 + (k % 26))}">
                <legend>({String.fromCharCode(97 + (k % 26))})</legend>
                <span class="file" title={panel.src}>{panel.src}</span>
                <div class="row">
                  <button class="icon" title="Move the panel to the left" aria-label="Move panel left" disabled={k === 0} onclick={() => edit(() => ({ op: "panel", block: b.id, index: k, shift: -1 }))}><ArrowLeft /></button>
                  <button class="icon" title="Move the panel to the right" aria-label="Move panel right" disabled={k + 1 === b.panels.length} onclick={() => edit(() => ({ op: "panel", block: b.id, index: k, shift: 1 }))}><ArrowRight /></button>
                  <button onclick={() => pickPanel(b.id, k)}>Replace…</button>
                  <button title="Removes this panel; a figure left with one picture is a plain figure again" onclick={() => edit(() => ({ op: "panel", block: b.id, index: k, remove: true }))}>Remove</button>
                </div>
                <label>Caption of the panel
                  <input value={panel.caption} onchange={(e) => { const caption = e.currentTarget.value; edit(() => ({ op: "panel", block: b.id, index: k, caption })); }} />
                </label>
                <label>Label of the panel
                  <input placeholder="fig:calm" value={panel.label} onchange={(e) => { const label = e.currentTarget.value; edit(() => ({ op: "panel", block: b.id, index: k, label })); }} />
                </label>
              </fieldset>
            {/each}
          {/if}
          <button title="Another picture beside this one: the figure is made of panels (a), (b)…, each with its caption and label, under one caption" onclick={() => pickPanel(b.id, null)}>Add a panel…</button>
          <label>Width
            <select value={String(b.width)} onchange={(e) => { const width = Number(e.currentTarget.value); edit(() => ({ op: "figure", block: b.id, width })); }}>
              <option value="0">As the layout sets it</option>
              {#each [0.25, 0.33, 0.5, 0.6, 0.75, 1] as w}<option value={String(w)}>{Math.round(w * 100)}% of the text width</option>{/each}
              {#if ![0, 0.25, 0.33, 0.5, 0.6, 0.75, 1].includes(b.width)}<option value={String(b.width)}>{Math.round(b.width * 100)}%</option>{/if}
            </select>
          </label>
          {#if !b.panels.length}
            <label title="What the picture shows, for readers who cannot see it: read out by screen readers, kept in the PDF, LaTeX (alt), Word and pandoc">Alternative text
              <textarea rows="2" aria-label="Alternative text" placeholder="A long tank, a wavemaker at one end…" value={b.alt ?? ""} onchange={(e) => { const alt = e.currentTarget.value; edit(() => ({ op: "figure", block: b.id, alt })); }}></textarea>
            </label>
            <label title="Points cut off the picture's left, bottom, right and top edges, as LaTeX's trim (72 points an inch); empty for none">Crop (pt)
              <input aria-label="Crop" placeholder="left bottom right top" value={(b.crop ?? []).join(" ")} onchange={(e) => { const crop = e.currentTarget.value.split(/[\s,]+/).filter((v) => v !== "").map(Number); if (crop.length === 0 || (crop.length === 4 && crop.every((v) => Number.isFinite(v)))) edit(() => ({ op: "figure", block: b.id, crop })); else e.currentTarget.value = (b.crop ?? []).join(" "); }} />
            </label>
          {/if}
          <label class="check" title="A wide figure on a page of its own, turned sideways (landscape in LaTeX, a landscape section in Word)"><input type="checkbox" aria-label="Landscape page" checked={b.landscape} onchange={(e) => { const on = e.currentTarget.checked; edit(() => ({ op: "landscape", block: b.id, on })); }} />On a landscape page</label>
          {#if (view.layout.columns ?? 1) > 1}<label class="check" title="Across the columns of the page, at its top (figure* in LaTeX, a section of one column in Word)"><input type="checkbox" aria-label="Across the columns" checked={b.wide} onchange={(e) => { const on = e.currentTarget.checked; edit(() => ({ op: "wide", block: b.id, on })); }} />Across the columns</label>{/if}
        {/if}
        {#if b.kind === "table"}
          <div class="grid" style:grid-template-columns="repeat({b.rows[0]?.length ?? 1}, 1fr)">
            {#each b.rows as row, r}
              {#each row as cell, c}
                {#if !covered(b, r, c)}
                  {@const span = spanAt(b, r, c)}
                  <input class:head={b.header && r === 0} class:picked={isPicked(b, r, c)} aria-label="Row {r + 1}, column {c + 1}" value={cell}
                         style:grid-column={span ? `span ${span.columns}` : undefined} style:grid-row={span ? `span ${span.rows}` : undefined}
                         title={span ? "Merged cells (shift-click another cell to pick a range)" : "Shift-click another cell to pick a range"}
                         onfocus={() => pickCell(b, r, c, false)}
                         onmousedown={(e) => { if (e.shiftKey) e.preventDefault(); pickCell(b, r, c, e.shiftKey); }}
                         onchange={(e) => setTable(b, b.rows.map((row, i) => row.map((v, j) => (i === r && j === c ? e.currentTarget.value : v))))} />
                {/if}
              {/each}
            {/each}
            {#each b.rows[0] ?? [] as _, c}
              <select class="align" aria-label="Alignment of column {c + 1}" title="How column {c + 1} is aligned" value={b.align[c] ?? "left"}
                      onchange={(e) => alignColumn(b, c, e.currentTarget.value as ColumnAlign)}>
                <option value="left">Left</option><option value="center">Centre</option><option value="right">Right</option>
              </select>
            {/each}
            {#each b.rows[0] ?? [] as _, c}
              <input class="width" aria-label="Width of column {c + 1}" title="The width of column {c + 1}, in % of the text's width (empty: as wide as its text)"
                     placeholder="auto" inputmode="decimal" value={b.widths[c] ? `${Math.round(b.widths[c] * 1000) / 10}%` : ""}
                     onchange={(e) => widenColumn(b, c, e.currentTarget.value)} />
            {/each}
          </div>
          {@const at = picked?.block === b.id ? picked : null}
          <div class="row">
            <button title={at ? `Add a row under row ${at.row + 1}` : "Add a row at the end"} onclick={() => tableLine(b, at ? at.row + 1 : b.rows.length, false, false)}><Plus />Row</button>
            <button title={at ? `Remove row ${at.row + 1}` : "Remove the last row"} disabled={b.rows.length < 2} onclick={() => tableLine(b, at ? at.row : b.rows.length - 1, false, true)}><Minus />Row</button>
            <button title={at ? `Add a column right of column ${at.column + 1}` : "Add a column at the end"} onclick={() => tableLine(b, at ? at.column + 1 : (b.rows[0]?.length ?? 0), true, false)}><Plus />Column</button>
            <button title={at ? `Remove column ${at.column + 1}` : "Remove the last column"} disabled={(b.rows[0]?.length ?? 0) < 2} onclick={() => tableLine(b, at ? at.column : (b.rows[0]?.length ?? 1) - 1, true, true)}><Minus />Column</button>
          </div>
          <div class="row">
            <button title="Merge the picked cells into one (click a cell, then shift-click another)" disabled={(pickedSpan(b)?.rows ?? 0) * (pickedSpan(b)?.columns ?? 0) < 2}
                    onclick={() => mergeCells(b, false)}>Merge cells</button>
            <button title="Split the merged cells of the picked cell" disabled={!pickedSpan(b) || !b.spans.some((s) => inSpan(s, pickedSpan(b)!.row, pickedSpan(b)!.column))}
                    onclick={() => mergeCells(b, true)}>Split cells</button>
          </div>
          <label class="check"><input type="checkbox" checked={b.header} onchange={(e) => setTable(b, b.rows, e.currentTarget.checked)} />The first row is a header</label>
          <label class="check" title="A wide table on a page of its own, turned sideways (landscape in LaTeX, a landscape section in Word)"><input type="checkbox" aria-label="Landscape page" checked={b.landscape} onchange={(e) => { const on = e.currentTarget.checked; edit(() => ({ op: "landscape", block: b.id, on })); }} />On a landscape page</label>
          {#if (view.layout.columns ?? 1) > 1}<label class="check" title="Across the columns of the page, at its top (table* in LaTeX, a section of one column in Word)"><input type="checkbox" aria-label="Across the columns" checked={b.wide} onchange={(e) => { const on = e.currentTarget.checked; edit(() => ({ op: "wide", block: b.id, on })); }} />Across the columns</label>{/if}
        {/if}
        {#if b.kind === "theorem"}
          <label>Kind
            <select value={b.theorem} onchange={(e) => { const kind = e.currentTarget.value; edit(() => ({ op: "kind", blocks: [b.id], kind: { type: "theorem", kind } })); }}>
              {#each THEOREMS as [k, l]}<option value={k}>{l}</option>{/each}
              {#if !THEOREMS.some(([k]) => k === b.theorem)}<option value={b.theorem}>{b.theorem}</option>{/if}
            </select>
          </label>
          <label>{b.theorem === "proof" ? "Title (instead of “Proof”)" : "Name"}
            <input placeholder={b.theorem === "proof" ? "Proof of Theorem 1" : "Stokes"} value={b.name}
                   onchange={(e) => { const name = e.currentTarget.value; edit(() => ({ op: "theorem_name", block: b.id, name })); }} />
          </label>
          <p class="muted">Its text is typed on the page. Theorems, lemmas, definitions… share one number; Enter goes on in a paragraph after it.</p>
        {/if}
        {#if b.kind === "code"}
          <label>Code
            <textarea class="source code" rows="10" spellcheck="false" wrap="off" value={draft(`${b.id}:source`, b.source)}
                      oninput={(e) => drafted(`${b.id}:source`, e.currentTarget.value, (typst) => ({ op: "source", block: b.id, typst }))}
                      onblur={() => settled(`${b.id}:source`)}
                      onkeydown={(e) => { if (e.key === "Tab" && !e.ctrlKey && !e.altKey) { e.preventDefault(); const t = e.currentTarget; t.setRangeText("    ", t.selectionStart, t.selectionEnd, "end"); t.dispatchEvent(new Event("input", { bubbles: true })); } }}></textarea>
          </label>
          <label>Language
            <input list="code-languages" placeholder="plain text" value={b.language}
                   onchange={(e) => { const language = e.currentTarget.value.trim(); edit(() => ({ op: "source", block: b.id, typst: drafts[`${b.id}:source`] ?? b.source, language })); }} />
            <datalist id="code-languages">{#each CODE_LANGUAGES as l}<option value={l}></option>{/each}</datalist>
          </label>
          <p class="muted">Shown as it is, coloured by its language. The LaTeX export writes it with the listings package.</p>
        {/if}
        {#if b.kind === "figure" || b.kind === "table" || b.kind === "code"}
          <label>Caption
            <textarea rows="2" value={draft(`${b.id}:caption`, b.caption)}
                      oninput={(e) => drafted(`${b.id}:caption`, e.currentTarget.value, (text) => ({ op: "caption", block: b.id, text }))}
                      onblur={() => settled(`${b.id}:caption`)}></textarea>
          </label>
        {/if}
        {#if b.kind === "heading" || b.kind === "equation"}
          <label class="check"><input type="checkbox" checked={b.numbered} onchange={(e) => { const on = e.currentTarget.checked; edit(() => ({ op: "numbered", block: b.id, on })); }} />Numbered</label>
        {/if}
        {#if b.kind === "heading" && b.level === 1}
          <label class="check" title="This section and the next ones are lettered: Appendix A, B…"><input type="checkbox" checked={b.appendix} onchange={(e) => { const on = e.currentTarget.checked; edit(() => ({ op: "appendix", block: b.id, on })); }} />Appendices start here</label>
        {/if}
        {#if b.kind === "heading" || b.kind === "equation" || b.kind === "figure" || b.kind === "table" || b.kind === "code" || (b.kind === "theorem" && b.theorem !== "proof")}
          <label>Label
            <input placeholder={{ heading: "sec:method", equation: "eq:dispersion", figure: "fig:tank", table: "tab:speeds", code: "lst:solver", theorem: "thm:main" }[b.kind as string]} value={b.label}
                   onchange={(e) => { const label = e.currentTarget.value; edit(() => ({ op: "label", block: b.id, label })); }} />
          </label>
          <p class="muted">{b.label ? `Type @${b.label} in the text to refer to it.` : "With a label, @label in the text refers to it by its number."}</p>
        {/if}
        {#if b.kind === "list_item" && b.ordered}
          <label title="The number of this item: the list starts again there, the next items count on. Empty: it follows the item before">Number from
            <input type="number" min="1" aria-label="Number from" placeholder="follows on" value={b.start ?? ""}
                   onchange={(e) => { const n = parseInt(e.currentTarget.value, 10); const start = Number.isFinite(n) && n > 0 ? n : null; edit(() => ({ op: "list_start", block: b.id, start })); }} />
          </label>
        {/if}
        {#if b.kind === "paragraph" || b.kind === "list_item"}
          <p class="muted"><code>$x^2$</code> is a formula in the line, <code>@label</code> a reference to a section, an equation, a figure or a table, <code>@key</code> a citation.</p>
          {#if view.labels.length}
            <p class="muted">Labels: {#each view.labels as l, k}{k ? ", " : ""}<code>@{l}</code>{/each}</p>
          {/if}
        {/if}
        <div class="row">
          <button class="icon" title="Move the block up" aria-label="Move up" onclick={() => edit(() => ({ op: "move", block: b.id, up: true }))}><ArrowUp /></button>
          <button class="icon" title="Move the block down" aria-label="Move down" onclick={() => edit(() => ({ op: "move", block: b.id, up: false }))}><ArrowDown /></button>
          <span class="grow"></span>
          <button title="Remove the block" onclick={() => edit(() => ({ op: "remove", block: b.id }))}><Trash2 />Remove</button>
        </div>
      {/if}
    {:else if view && tab === "document"}
      {@const m = view.meta}
      <label>Title<input value={m.title} onchange={(e) => setMeta({ title: e.currentTarget.value })} /></label>
      <h3>Authors</h3>
      {#each m.authors ?? [] as a, i}
        <div class="author">
          <input aria-label="Name" placeholder="Name" value={a.name} onchange={(e) => setAuthor(i, { name: e.currentTarget.value })} />
          <div class="row">
            <input aria-label="Affiliations" title="The numbers of the author's affiliations, as 1, 2" placeholder="1, 2" class="short"
                   value={(a.affiliations ?? []).map((n) => n + 1).join(", ")}
                   onchange={(e) => setAuthor(i, { affiliations: e.currentTarget.value.split(/[ ,;]+/).map(Number).filter((n) => n >= 1).map((n) => n - 1) })} />
            <input aria-label="E-mail" placeholder="E-mail" value={a.email ?? ""} onchange={(e) => setAuthor(i, { email: e.currentTarget.value })} />
            <button class="icon" title="Remove the author" aria-label="Remove the author" onclick={() => setMeta({ authors: (m.authors ?? []).filter((_, k) => k !== i) })}><Trash2 /></button>
          </div>
          <label class="check"><input type="checkbox" checked={a.corresponding ?? false} onchange={(e) => setAuthor(i, { corresponding: e.currentTarget.checked })} />Corresponding author</label>
        </div>
      {/each}
      <button onclick={() => setMeta({ authors: [...(m.authors ?? []), { name: "" }] })}><Plus />Author</button>
      <label>Affiliations (one per line)
        <textarea rows="3" value={(m.affiliations ?? []).join("\n")} onchange={(e) => setMeta({ affiliations: lines(e.currentTarget.value) })}></textarea>
      </label>
      <label>Abstract
        <textarea rows="7" value={m.abstract ?? ""} onchange={(e) => setMeta({ abstract: e.currentTarget.value })}></textarea>
      </label>
      <label>Keywords (separated by commas)
        <input value={(m.keywords ?? []).join(", ")} onchange={(e) => setMeta({ keywords: e.currentTarget.value.split(",").map((k) => k.trim()).filter(Boolean) })} />
      </label>
      <div class="row">
        <label>Date<input value={m.date ?? ""} onchange={(e) => setMeta({ date: e.currentTarget.value })} /></label>
        <label>Language<input class="short" placeholder="en" value={m.language ?? ""} onchange={(e) => setMeta({ language: e.currentTarget.value.trim() })} /></label>
      </div>
      <h3>Spelling</h3>
      <label class="check"><input type="checkbox" checked={spellingOn} onchange={(e) => setSpelling(e.currentTarget.checked)} />Underline misspelled words</label>
      {#if view.dictionary}
        <p class="muted dictionary">Dictionary of <code>{m.language || "en"}</code>: {dictionaryName}. A right click on an underlined word suggests others.</p>
      {:else}
        <p class="muted dictionary">No dictionary for <code>{m.language}</code>. decker has English and French; add a Hunspell dictionary (LibreOffice's, for one) for this language.</p>
      {/if}
      <div class="row">
        <button title="A Hunspell dictionary: a .dic file, with its .aff beside it (LibreOffice and Firefox use them)" onclick={addDictionary}>Add dictionary…</button>
      </div>
      <h3>Bibliography</h3>
      {#if view.bibliography}
        <p class="muted"><code>typst/{view.bibliography.file}</code>: {view.keys.length} entr{view.keys.length === 1 ? "y" : "ies"}. <code>@key</code> in the text cites one; the list is printed at the end.</p>
        <label>Citation style
          <select value={view.bibliography.style} onchange={(e) => { const style = e.currentTarget.value; enqueue(() => paper.citationStyle(style)); refresh("Citation style changed"); }}>
            {#each view.styles as [id, label]}<option value={id}>{label}</option>{/each}
            {#if !view.styles.some(([id]) => id === view?.bibliography?.style)}<option value={view.bibliography.style}>{view.bibliography.style}</option>{/if}
          </select>
        </label>
        <div class="row">
          <button class="primary" title="The entries of the .bib file: search, add, edit, paste BibTeX, cite" onclick={() => (bibOpen = true)}>Edit bibliography…</button>
          <button title="Another .bib file (or Hayagriva .yml), copied into the document's folder" onclick={importBibliography}>Import…</button>
          <button title="A journal's citation style: a .csl file (from the Zotero style repository), copied into the document's folder" onclick={addCitationStyle}>Style from a CSL file…</button>
          <button title="The document stops citing from the file; the file stays" onclick={() => { enqueue(() => paper.citationStyle(null)); refresh("Bibliography removed"); }}>Remove</button>
        </div>
      {:else}
        <p class="muted">None yet. With one, <code>@key</code> in the text cites an entry.</p>
        <div class="row">
          <button onclick={() => { enqueue(async () => { await paper.newBibliography(); bibOpen = true; }); refresh("Bibliography created"); }}><Plus />New bibliography</button>
          <button title="A .bib file (or Hayagriva .yml), copied into the document's folder" onclick={importBibliography}>Import…</button>
        </div>
      {/if}
      <h3>Notations</h3>
      {#if notations?.present}
        {@const shown = notations.entries.filter((e) => !notationFilter || (e.name + " " + e.description + " " + e.text).toLowerCase().includes(notationFilter.toLowerCase()))}
        <p class="muted"><code>notations.toml</code>: {notations.entries.length} notation{notations.entries.length === 1 ? "" : "s"} and acronyms. Click one to type it at the caret: a notation as <code>$name$</code>, an acronym as <code>@name</code> (long form at its first use).</p>
        <input placeholder="Search…" bind:value={notationFilter} />
        <div class="notation-list">
          {#each shown as e (e.name)}
            <button title="{e.kind}: {e.description || e.text}" onpointerdown={(ev) => ev.preventDefault()} onclick={() => insertNotation(e)}>
              <code>{e.name}</code><span>{e.kind === "notation" ? e.description : `${e.text} · ${e.description}`}</span>
            </button>
          {:else}
            <span class="muted">Nothing matches.</span>
          {/each}
        </div>
        {#if notations.languages.length > 1}
          <label>Language
            <select value={notations.language} onchange={(e) => { const v = e.currentTarget.value; enqueue(() => paper.notationUse(v, null)); renotate("Notation language changed"); }}>
              {#each notations.languages as l}<option value={l}>{l}</option>{/each}
            </select>
          </label>
        {/if}
        {#if notations.tags.length}
          <div class="row tags" title="Only the entries with one of the checked tags, and the untagged ones; none checked: every entry">
            <span class="muted">Tags</span>
            {#each notations.tags as tag}
              <label class="check"><input type="checkbox" checked={notations.used_tags.includes(tag)} onchange={() => toggleTag(tag)} /> {tag}</label>
            {/each}
          </div>
        {/if}
        <div class="row">
          <span class="muted">Insert the list of</span>
          <button title="The notations with their descriptions and units, by group, after the block of the caret (nomencl in LaTeX, a table in Word)" onclick={() => insert("nomenclature")}>Symbols</button>
          <button title="The acronyms and abbreviations with their long forms, by group, after the block of the caret (acro in LaTeX, a table in Word)" onclick={() => insert("acronyms")}>Acronyms</button>
        </div>
        <div class="row">
          <button class="primary" title="Create and edit the notations, acronyms, styles, groups and languages" onclick={() => (notationsOpen = true)}>Manage notations…</button>
          <button title="Another notation file (.toml) replaces these" onclick={importNotations}>Replace…</button>
          <button title="The document stops reading the notations; the file stays" onclick={() => { enqueue(() => paper.notationUse(null, null, true)); renotate("Notations removed"); }}>Remove</button>
        </div>
      {:else}
        <p class="muted">Symbols, acronyms and abbreviations defined once, for the formulas and the text. Exported to LaTeX as commands and a glossary.</p>
        <div class="row">
          <button onclick={() => { enqueue(async () => { await paper.newNotations(); notationsOpen = true; }); renotate("Notations created"); }}><Plus />New notations</button>
          <button title="A notation file (.toml): notations, styles, acronyms, groups, in several languages" onclick={importNotations}>Import…</button>
        </div>
      {/if}
    {:else if view && tab === "comments"}
      <label>Your name<input placeholder="Shown with your comments and changes" value={myName} onchange={(e) => setMyName(e.currentTarget.value)} /></label>
      {#if commentDraft}
        <div class="comment-card on comment-draft">
          <blockquote>{commentDraft.quote}</blockquote>
          <textarea rows="3" placeholder="Comment (Ctrl+Enter)" bind:value={commentDraft.text}
                    onkeydown={(e) => { if ((e.ctrlKey || e.metaKey) && e.key === "Enter") addComment(); else if (e.key === "Escape") commentDraft = null; }}></textarea>
          <div class="row">
            <button class="primary" disabled={!commentDraft.text.trim()} onclick={addComment}>Add comment</button>
            <button onclick={() => (commentDraft = null)}>Cancel</button>
          </div>
        </div>
      {/if}
      {#each view.comments ?? [] as c, i}
        {#if !c.resolved || showResolved}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div class="comment-card" class:on={i === currentComment} class:resolved={c.resolved} onclick={() => goToComment(i)}>
            <blockquote class:detached={!c.place}>{c.quote}</blockquote>
            {#if !c.place}<p class="muted small">Its words were changed: the comment has no place in the text.</p>{/if}
            <div class="who"><strong>{c.author || "Anonymous"}</strong>{#if c.date}<span class="muted">&nbsp;· {when(c.date)}</span>{/if}{#if c.resolved}<span class="muted">&nbsp;· resolved</span>{/if}</div>
            {#if editingComment === i}
              <textarea rows="3" bind:value={editText} onclick={(e) => e.stopPropagation()}></textarea>
              <div class="row"><button class="primary" onclick={(e) => { e.stopPropagation(); saveComment(i); }}>Save</button><button onclick={(e) => { e.stopPropagation(); editingComment = null; }}>Cancel</button></div>
            {:else}
              <p class="comment-text">{c.text}</p>
            {/if}
            {#each c.replies ?? [] as r}
              <div class="reply"><div class="who"><strong>{r.author || "Anonymous"}</strong>{#if r.date}<span class="muted">&nbsp;· {when(r.date)}</span>{/if}</div><p class="comment-text">{r.text}</p></div>
            {/each}
            {#if i === currentComment && editingComment !== i}
              <input class="reply-input" placeholder="Reply (Enter)" bind:value={replyText} onclick={(e) => e.stopPropagation()} onkeydown={(e) => { if (e.key === "Enter") replyTo(i); }} />
              <div class="row">
                <button title={c.resolved ? "Open the comment again" : "Done with: hidden from the page and the list"} onclick={(e) => { e.stopPropagation(); pickedComment = null; edit(() => ({ op: "comment_resolve", index: i, resolved: !c.resolved })); }}>{c.resolved ? "Reopen" : "Resolve"}</button>
                <button onclick={(e) => { e.stopPropagation(); editText = c.text; editingComment = i; }}>Edit</button>
                <button title="Delete the comment and its replies" onclick={(e) => { e.stopPropagation(); removeComment(i); }}>Delete</button>
              </div>
            {/if}
          </div>
        {/if}
      {:else}
        {#if !commentDraft}<p class="muted">No comments. Select words in the text and press <strong>Comment</strong> (Ctrl+Alt+M). Comments are not printed; they go to Word as its comments.</p>{/if}
      {/each}
      {#if (view.comments ?? []).some((c) => c.resolved)}
        <label class="check"><input type="checkbox" bind:checked={showResolved} />Show resolved comments ({view.comments.filter((c) => c.resolved).length})</label>
      {/if}
    {:else if view && tab === "layout"}
      {@const l = view.layout}
      <label>Layout
        <select value={view.presets.includes(l.name) ? l.name : ""} onchange={(e) => { const name = e.currentTarget.value; if (name) edit(() => ({ op: "preset", name })); }}>
          {#if !view.presets.includes(l.name)}<option value="">{l.name || "Custom"}</option>{/if}
          {#each view.presets as p}<option value={p}>{p}</option>{/each}
        </select>
      </label>
      <button title="Take the layout of a LaTeX document or class, a Typst template, or a Word document or template (.dotx)" onclick={layoutFrom}>From a file…</button>
      <h3>Typst template</h3>
      <div class="row">
        <label class="grow" title="A template of the document's typst folder typesets the document instead of the settings below: its function `template` receives the title, authors, affiliations, abstract, keywords and date">Template
          <select onchange={(e) => { const name = e.currentTarget.value; setLayout({ typst_template: name || null }); }}>
            <option value="" selected={!l.typst_template}>None: the settings below</option>
            {#each view.typst_files as f}<option value={f} selected={l.typst_template === f}>{f}</option>{/each}
          </select>
        </label>
        <button title="Copy a Typst template (.typ, with the Typst files beside it) into the document and apply it" onclick={addTemplate}>Add…</button>
      </div>
      {#if l.typst_template}
        {#if view.template_error}
          <p class="bad template-error">The template is not applied: {view.template_error}</p>
        {:else}
          <p class="muted">The template sets the page and the text: the settings below are those of the LaTeX and Word exports, and of the page view when the template fails.</p>
        {/if}
      {/if}
      <h3>Page</h3>
      <div class="row">
        <label>Width (mm)<input type="number" step="1" value={mm(l.width)} onchange={(e) => setLayout({ width: Number(e.currentTarget.value) * MM })} /></label>
        <label>Height (mm)<input type="number" step="1" value={mm(l.height)} onchange={(e) => setLayout({ height: Number(e.currentTarget.value) * MM })} /></label>
      </div>
      <div class="row">
        {#each ["top", "bottom", "left", "right"] as const as side}
          <label>{side[0].toUpperCase() + side.slice(1)}<input type="number" step="1" value={mm(l.margins[side])} onchange={(e) => setLayout({ margins: { ...l.margins, [side]: Number(e.currentTarget.value) * MM } })} /></label>
        {/each}
      </div>
      <div class="row">
        <label>Columns
          <select style="min-width: 6em" value={String(l.columns)} onchange={(e) => setLayout({ columns: Number(e.currentTarget.value) })}>
            <option value="1">One</option><option value="2">Two</option><option value="3">Three</option>
          </select>
        </label>
        {#if l.columns > 1}
          <label title="The space between the columns, in millimetres">Gap (mm)<input type="number" step="1" min="0" value={mm(l.gutter)} onchange={(e) => setLayout({ gutter: Number(e.currentTarget.value) * MM })} /></label>
        {/if}
        <label class="check"><input type="checkbox" checked={l.page_numbers} onchange={(e) => setLayout({ page_numbers: e.currentTarget.checked })} />Page numbers</label>
        <label class="check" title="Numbers every line in the margin, as journals ask of a manuscript sent for review"><input type="checkbox" checked={l.line_numbers ?? false} onchange={(e) => setLayout({ line_numbers: e.currentTarget.checked })} />Line numbers</label>
      </div>
      <h3>Text</h3>
      <label>Font<input placeholder="The default (New Computer Modern)" value={l.font ?? ""} onchange={(e) => setLayout({ font: e.currentTarget.value.trim() || null })} /></label>
      <div class="row">
        <label>Size (pt)<input type="number" step="0.5" min="6" value={l.size} onchange={(e) => setLayout({ size: Number(e.currentTarget.value) })} /></label>
        <label title="The space between lines, in ems">Leading<input type="number" step="0.05" min="0.3" value={l.leading} onchange={(e) => setLayout({ leading: Number(e.currentTarget.value) })} /></label>
        <label title="The indent of a paragraph's first line, in points (0: the paragraphs are spaced instead)">Indent (pt)<input type="number" step="0.5" min="0" value={l.indent} onchange={(e) => setLayout({ indent: Number(e.currentTarget.value) })} /></label>
        <label title="The space between two paragraphs, as a multiple of the text size; empty: the usual one">Spacing<input type="number" step="0.1" min="0" placeholder="usual" aria-label="Paragraph spacing" value={l.par_spacing ?? ""} onchange={(e) => setLayout({ par_spacing: e.currentTarget.value === "" ? null : Number(e.currentTarget.value) })} /></label>
      </div>
      <div class="row">
        <label class="check"><input type="checkbox" checked={l.justify} onchange={(e) => setLayout({ justify: e.currentTarget.checked })} />Justified</label>
        <label class="check" title="Words are cut at the end of lines of justified text"><input type="checkbox" aria-label="Hyphenated" checked={l.hyphenate ?? true} onchange={(e) => setLayout({ hyphenate: e.currentTarget.checked })} />Hyphenated</label>
        <label title="How numbered lists are numbered, level by level, as Typst writes it">Numbered lists
          <select aria-label="List numbering" value={l.list_numbering ?? "1."} onchange={(e) => setLayout({ list_numbering: e.currentTarget.value })}>
            {#each [["1.", "1. 1. 1."], ["1.a.i.", "1. a. i."], ["1)a)i)", "1) a) i)"], ["(1)(a)(i)", "(1) (a) (i)"], ["A.1.a.", "A. 1. a."]] as [pattern, shown]}<option value={pattern}>{shown}</option>{/each}
            {#if l.list_numbering && !["1.", "1.a.i.", "1)a)i)", "(1)(a)(i)", "A.1.a."].includes(l.list_numbering)}<option value={l.list_numbering}>{l.list_numbering}</option>{/if}
          </select>
        </label>
        <label title="How footnotes are numbered">Footnotes
          <select aria-label="Footnote numbering" value={l.footnote_numbering ?? "1"} onchange={(e) => setLayout({ footnote_numbering: e.currentTarget.value })}>
            {#each [["1", "1, 2, 3"], ["*", "*, †, ‡"], ["a", "a, b, c"], ["i", "i, ii, iii"]] as [symbol, shown]}<option value={symbol}>{shown}</option>{/each}
            {#if l.footnote_numbering && !["1", "*", "a", "i"].includes(l.footnote_numbering)}<option value={l.footnote_numbering}>{l.footnote_numbering}</option>{/if}
          </select>
        </label>
      </div>
      <h3>Headings</h3>
      <label>Font<input placeholder="The text's" aria-label="Heading font" value={l.heading_font ?? ""} onchange={(e) => setLayout({ heading_font: e.currentTarget.value.trim() || null })} /></label>
      <div class="row">
        {#each [0, 1, 2] as level}
          <label title="The size of level {level + 1} headings, in points">Level {level + 1} (pt)<input type="number" step="0.5" min="6" aria-label="Level {level + 1} heading size" value={(l.heading_sizes ?? [14, 12, 11])[level]} onchange={(e) => { const sizes = [...(l.heading_sizes ?? [14, 12, 11])] as [number, number, number]; sizes[level] = Number(e.currentTarget.value); setLayout({ heading_sizes: sizes }); }} /></label>
        {/each}
      </div>
      <div class="row">
        <label class="check"><input type="checkbox" checked={l.heading_numbers} onchange={(e) => setLayout({ heading_numbers: e.currentTarget.checked })} />Numbered</label>
        {#if l.heading_numbers}
          <label title="How the headings are numbered, as Typst writes it: 1.1, 1.1. (with a final dot), I.A.1, A.1">Numbering
            <select aria-label="Heading numbering" value={l.heading_numbering ?? "1.1"} onchange={(e) => setLayout({ heading_numbering: e.currentTarget.value })}>
              {#each ["1.1", "1.1.", "I.A.1", "A.1", "1.a"] as pattern}<option value={pattern}>{pattern}</option>{/each}
              {#if l.heading_numbering && !["1.1", "1.1.", "I.A.1", "A.1", "1.a"].includes(l.heading_numbering)}<option value={l.heading_numbering}>{l.heading_numbering}</option>{/if}
            </select>
          </label>
        {/if}
      </div>
      <label class="check"><input type="checkbox" checked={l.heading_bold} onchange={(e) => setLayout({ heading_bold: e.currentTarget.checked })} />Bold</label>
      <label class="check" title="For theses, reports and books: each level 1 heading starts a page under &quot;Chapter 1&quot; (\chapter in LaTeX, with the report class for an article)"><input type="checkbox" checked={l.chapters ?? false} onchange={(e) => setLayout({ chapters: e.currentTarget.checked })} />Level 1 headings are chapters</label>
      <label class="check" title="For theses and books: the title page, the abstract and the contents are numbered i, ii, iii…, and the pages from the first numbered level 1 heading 1, 2, 3… (\pagenumbering in LaTeX, sections in Word)"><input type="checkbox" checked={l.roman_front_matter ?? false} onchange={(e) => setLayout({ roman_front_matter: e.currentTarget.checked })} />Front matter numbered i, ii, iii</label>
      <label class="check" title="The notes are numbered in the text and printed together under Notes at the end of the document, as some journals and the humanities have them (the endnotes package in LaTeX, Word's endnotes)"><input type="checkbox" checked={l.endnotes ?? false} onchange={(e) => setLayout({ endnotes: e.currentTarget.checked })} />Endnotes instead of footnotes</label>
      <label class="check" title="For printing on both sides and binding: the margins inside and outside (the left margin is the inner one), the running head and foot mirrored on left-hand pages, chapters on a right-hand page (twoside in LaTeX, mirrored margins in Word)"><input type="checkbox" checked={l.two_sided ?? false} onchange={(e) => setLayout({ two_sided: e.currentTarget.checked })} />Two-sided, for binding</label>
      <label class="check" title="For theses and reports: the title, the authors and the date alone on the first page, which has no number; the abstract and the text from page 1 (titlepage in LaTeX, a section of its own in Word)"><input type="checkbox" checked={l.title_page ?? false} onchange={(e) => setLayout({ title_page: e.currentTarget.checked })} />Title on a page of its own</label>
      <div class="row">
        <label title="A word printed faintly across every page, as drafts and confidential documents have it (draftwatermark in LaTeX, Word's own watermark); empty for none">Watermark<input placeholder="none" aria-label="Watermark" value={l.watermark ?? ""} onchange={(e) => setLayout({ watermark: e.currentTarget.value.trim() })} /></label>
      </div>
      <h3>Figures and tables</h3>
      <div class="row">
        <label title="What captions and references call a figure, as the journal asks (Fig. 1); empty: the word of the document's language">Figures are called<input placeholder="Figure" value={l.figure_name ?? ""} onchange={(e) => setLayout({ figure_name: e.currentTarget.value.trim() })} /></label>
        <label title="What captions and references call a table; empty: the word of the document's language">Tables are called<input placeholder="Table" value={l.table_name ?? ""} onchange={(e) => setLayout({ table_name: e.currentTarget.value.trim() })} /></label>
      </div>
      <label class="check" title="As IEEE journals number them"><input type="checkbox" checked={l.roman_tables ?? false} onchange={(e) => setLayout({ roman_tables: e.currentTarget.checked })} />Tables numbered I, II, III</label>
      <label class="check" title="As many journals ask: a table's caption above it, a figure's below"><input type="checkbox" checked={l.table_caption_above ?? false} onchange={(e) => setLayout({ table_caption_above: e.currentTarget.checked })} />Table captions above the tables</label>
      <label class="check" title="A rule round every cell, as many reports and forms have them, rather than rules above, below and under the header only (vertical rules and \hline in LaTeX, Word's borders)"><input type="checkbox" checked={l.table_grid ?? false} onchange={(e) => setLayout({ table_grid: e.currentTarget.checked })} />Tables ruled round every cell</label>
      <label class="check" title="Figure 2.1, Table 2.1: numbered again in each section, as theses and reports do"><input type="checkbox" checked={l.figures_by_section ?? false} onchange={(e) => setLayout({ figures_by_section: e.currentTarget.checked })} />Figures and tables numbered by section</label>
      <label class="check" title="Equations (2.1), (2.2)…: numbered again in each section"><input type="checkbox" checked={l.equations_by_section ?? false} onchange={(e) => setLayout({ equations_by_section: e.currentTarget.checked })} />Equations numbered by section</label>
      <label class="check" title="As some journals and fields have them: (1) at the left of the column (leqno in LaTeX)"><input type="checkbox" checked={l.equation_numbers_left ?? false} onchange={(e) => setLayout({ equation_numbers_left: e.currentTarget.checked })} />Equation numbers on the left</label>
      <h3>Running head and foot</h3>
      {#each ["header", "footer"] as const as where}
        <div class="row" title="{'{title}'}, {'{authors}'}, {'{page}'}, {'{pages}'}, {'{date}'} stand for the document's">
          {#each ["left", "center", "right"] as const as side}
            <label>{where === "header" ? "Head" : "Foot"} {side}<input value={l[where]?.[side] ?? ""} onchange={(e) => setLayout({ [where]: { ...(l[where] ?? {}), [side]: e.currentTarget.value } })} /></label>
          {/each}
        </div>
      {/each}
      <h3>PDF</h3>
      <label title="The standard the exported PDF conforms to: PDF/A, which archives and universities ask theses in, keeps the document readable for ever (fonts embedded, the date and metadata written); PDF/UA, which public bodies ask for, lets screen readers read it out (pictures need their alternative text, formulas are read as typed)">Standard
        <select aria-label="PDF standard" value={l.pdf_standard ?? ""} onchange={(e) => setLayout({ pdf_standard: e.currentTarget.value })}>
          <option value="">None</option>
          <option value="a-2b">PDF/A-2b (archives)</option>
          <option value="a-3b">PDF/A-3b (archives, with files attached)</option>
          <option value="ua-1">PDF/UA-1 (accessible: read out by screen readers)</option>
        </select>
      </label>
      <h3>Typst definitions</h3>
      <label class="definitions" title="Your own Typst at the top of the document: functions for the formulas (#let vb(x) = math.bold(x)) and paragraph styles: a function of one argument, the text (#let note(body) = block(fill: luma(240), inset: 8pt, body)), is a style of the paragraph menu">
        <textarea class="source code" rows="6" spellcheck="false" wrap="off" aria-label="Typst definitions"
                  placeholder={"#let note(body) = block(fill: luma(240), inset: 8pt, body)"}
                  value={draft("definitions", view?.definitions ?? "")}
                  oninput={(e) => drafted("definitions", e.currentTarget.value, (typst) => ({ op: "definitions", typst }))}
                  onblur={() => settled("definitions")}></textarea>
      </label>
      {#if view?.paragraph_styles.length}
        <p class="hint">Paragraph styles: {view.paragraph_styles.join(", ")}</p>
      {/if}
    {/if}
  </aside>

  <footer>
    <span class="status" class:bad={!!view?.error}>{status}</span>
    <span class="grow"></span>
    {#if view}
      {#if tracking}<button class="tracking" title="Edits are tracked changes: click to stop (Ctrl+Shift+E)" onclick={toggleTracking}>Tracking changes</button>{/if}
      <button class="count" title="Word count (Ctrl+Shift+G)" onclick={showCount}>{pages.length} page{pages.length > 1 ? "s" : ""} · {view.words} word{view.words === 1 ? "" : "s"}</button>
      <span class="zoom">
        <button class="icon" title="Zoom out" aria-label="Zoom out" onclick={() => (zoom = Math.max(0.4, zoom / 1.15))}><ZoomOut /></button>
        <button title="Fit the page's width in the window" onclick={fitWidth}>Fit</button>
        <button title="Actual size" onclick={() => (zoom = 96 / 72)}>100%</button>
        <button class="icon" title="Zoom in" aria-label="Zoom in" onclick={() => (zoom = Math.min(4, zoom * 1.15))}><ZoomIn /></button>
      </span>
    {/if}
  </footer>

  {#if completion && offered.length}
    <div class="completion" role="listbox" aria-label="Names" style:left="{completion.x}px" style:top="{Math.min(completion.y, window.innerHeight - 30 * offered.length - 12)}px">
      {#each offered as item, i}
        <button role="option" aria-selected={i === completion.index} class:on={i === completion.index}
                onpointerdown={(e) => { e.preventDefault(); e.stopPropagation(); if (completion) completion.index = i; acceptCompletion(); }}>
          <span class="grow">@{item.name}</span><span class="what">{item.what}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if latexOpen}
    <LatexPreview onclose={() => { latexOpen = false; focusInput(); }} />
  {/if}
  {#if notationsOpen}
    <NotationManager backend={paper} onclose={() => { notationsOpen = false; renotate(); focusInput(); }} oninsert={cite} onstatus={(t) => (status = t)} onimport={() => { notationsOpen = false; importNotations(); }} />
  {/if}
  {#if bibOpen}
    <Bibliography backend={paper} onclose={() => { bibOpen = false; refresh(); focusInput(); }} oncite={cite} onstatus={(t) => (status = t)} />
  {/if}

  {#if imported}
    {@const from = imported.kind === "word" ? "Word" : imported.kind === "markdown" ? "Markdown" : imported.kind === "typst" ? "Typst" : "LaTeX"}
    <div class="modal">
      <div class="dialog imported" role="dialog" aria-modal="true" aria-label="Imported from {from}">
        <h3>Imported from {from}</h3>
        <p>The document is in <span class="path">{imported.folder}</span>; the {imported.kind === "word" ? "Word file is" : imported.kind === "markdown" ? "Markdown file is" : imported.kind === "typst" ? "Typst files are" : "LaTeX files are"} untouched.</p>
        {#if imported.warnings.length}
          <p>To check:</p>
          <ul>{#each imported.warnings as w}<li>{w}</li>{/each}</ul>
        {:else}
          <p>Everything was carried.</p>
        {/if}
        <div class="row">
          <button class="primary" onclick={() => (imported = null)}>Close</button>
          <button title="The document as the LaTeX of this computer typesets it, to compare" onclick={() => { imported = null; previewLatex(); }}>Preview with LaTeX…</button>
        </div>
      </div>
    </div>
  {/if}
  {#if counted}
    {@const c = counted.count}
    {@const total = c.text.words + c.abstract_text.words + c.footnotes.words + c.captions_and_tables.words}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="modal" onclick={(e) => { if (e.target === e.currentTarget) closeCount(); }}>
      <div class="dialog word-count" role="dialog" aria-label="Word count" tabindex="-1" onkeydown={(e) => { if (e.key === "Escape") { e.preventDefault(); closeCount(); } }}>
        <h3>Word count</h3>
        <table>
          <thead><tr><th></th><th>Words</th><th>Characters</th></tr></thead>
          <tbody>
            {#if counted.selection}
              <tr class="selection"><th>Selection</th><td>{counted.selection.words}</td><td>{counted.selection.characters}</td></tr>
            {/if}
            <tr><th>Text</th><td>{c.text.words}</td><td>{c.text.characters}</td></tr>
            <tr><th>Abstract</th><td>{c.abstract_text.words}</td><td>{c.abstract_text.characters}</td></tr>
            <tr><th>Footnotes</th><td>{c.footnotes.words}</td><td>{c.footnotes.characters}</td></tr>
            <tr><th>Captions and tables</th><td>{c.captions_and_tables.words}</td><td>{c.captions_and_tables.characters}</td></tr>
            <tr class="total"><th>All</th><td>{total}</td><td>{c.text.characters + c.abstract_text.characters + c.footnotes.characters + c.captions_and_tables.characters}</td></tr>
          </tbody>
        </table>
        <p class="hint">Characters without spaces in the text: {c.text.characters_no_spaces}. A formula in the text counts as one word; display equations, references lists and the title do not count.</p>
        <p class="figures">{pages.length} page{pages.length > 1 ? "s" : ""} · {c.headings} heading{c.headings === 1 ? "" : "s"} · {c.paragraphs} paragraph{c.paragraphs === 1 ? "" : "s"} · {c.equations} equation{c.equations === 1 ? "" : "s"} · {c.figures} figure{c.figures === 1 ? "" : "s"} · {c.tables} table{c.tables === 1 ? "" : "s"} · {c.citations} citation{c.citations === 1 ? "" : "s"}</p>
        <div class="row">
          <button class="primary" bind:this={countClose} onclick={closeCount}>Close</button>
        </div>
      </div>
    </div>
  {/if}
  {#if view?.recovery && !pending}
    <div class="modal">
      <div class="dialog confirm recovery">
        <h3>Changes not saved</h3>
        <p>decker stopped on {new Date(view.recovery * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })} with changes to this document that were not saved. A copy was kept.</p>
        <div class="row">
          <button class="primary" onclick={() => load(() => paper.restore(true), "Changes restored: save to keep them")}>Restore them</button>
          <button onclick={() => load(() => paper.restore(false), "")}>Discard them</button>
        </div>
      </div>
    </div>
  {/if}

  {#if pending}
    <div class="modal">
      <div class="dialog confirm">
        <h3>Unsaved changes</h3>
        <p>The document has changes that are not saved.</p>
        <div class="row">
          <button class="primary" onclick={() => answer("save")}>Save</button>
          <button onclick={() => answer("discard")}>Don't save</button>
          <button onclick={() => answer("cancel")}>Cancel</button>
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .paper-editor { display: grid; grid-template: "head head head" auto "outline pages panel" 1fr "foot foot foot" auto / 220px 1fr 300px; height: 100%; }
  header { grid-area: head; display: flex; flex-wrap: wrap; gap: 6px; padding: 8px; border-bottom: 1px solid var(--border); align-items: center; }
  /* A narrow window: the buttons that insert keep their icons and tooltips. */
  @media (max-width: 1560px) { header .label { display: none; } }
  header .sep { width: 1px; align-self: stretch; background: var(--border); margin: 2px 4px; }
  .spacer, .grow { flex: 1; }
  button.icon { width: 30px; height: 30px; padding: 0; }
  .dirty { width: 8px; height: 8px; border-radius: 50%; background: var(--accent); flex: none; margin-left: 6px; }
  .file-menu { position: relative; }
  .file-menu > button { display: inline-flex; align-items: center; gap: 4px; }
  .menu-backdrop { position: fixed; inset: 0; z-index: 40; }
  .context-menu { position: absolute; left: 0; top: calc(100% + 4px); z-index: 41; min-width: 240px; background: var(--panel); border: 1px solid var(--border); border-radius: 8px; padding: 4px; box-shadow: 0 8px 24px rgba(0,0,0,0.45); display: flex; flex-direction: column; }
  .context-menu button { text-align: left; border: none; background: none; padding: 6px 10px; border-radius: 5px; }
  .context-menu button:hover:not(:disabled) { background: var(--accent); color: white; }
  .context-menu hr { border: none; border-top: 1px solid var(--border); margin: 4px 2px; width: 100%; }
  .context-menu kbd { float: right; margin-left: 16px; color: var(--muted); font: inherit; font-size: 11px; }
  .context-menu button:hover kbd { color: white; }

  .outline { grid-area: outline; border-right: 1px solid var(--border); overflow: auto; padding: 8px 6px; display: flex; flex-direction: column; gap: 1px; }
  h3 { margin: 10px 4px 4px; font-size: 11px; text-transform: uppercase; letter-spacing: 0.05em; color: var(--muted); font-weight: 600; }
  .outline h3:first-child, .panel h3:first-child { margin-top: 2px; }
  .entry { display: flex; gap: 6px; align-items: baseline; text-align: left; border: none; background: none; padding: 4px 8px; border-radius: 5px; font-size: 13px; }
  .entry .grow { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .entry.title { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; display: block; }
  .entry.on { background: var(--on); color: var(--accent); }
  .entry.current { font-weight: 600; }
  .section-row { display: flex; flex-direction: column; border-top: 2px solid transparent; }
  .section-row.drop, .section-end.drop { border-top-color: var(--accent); }
  .section-tools { display: flex; gap: 2px; padding: 0 8px 2px; }
  .section-tools button { font-size: 11px; padding: 0 6px; line-height: 18px; }
  .section-end { font-size: 12px; color: var(--muted); padding: 6px 8px; border-top: 2px solid transparent; }
  .entry.error { color: #ff8f8f; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; display: block; }
  .page-no { color: var(--muted); font-size: 11px; }

  .pages { grid-area: pages; overflow: auto; background: #15161a; padding: 24px; display: flex; flex-direction: column; align-items: center; gap: 20px; position: relative; cursor: text; }
  .page { position: relative; flex: none; background: white; box-shadow: 0 2px 14px rgba(0, 0, 0, 0.55); color-scheme: light; forced-color-adjust: none; }
  .page svg { position: absolute; inset: 0; width: 100%; height: 100%; display: block; user-select: none; -webkit-user-select: none; }
  .marks { pointer-events: none; }
  .selection-mark { fill: rgba(60, 120, 255, 0.3); }
  .spell-mark { fill: none; stroke: #e0322b; stroke-width: 0.45; }
  .comment-mark { fill: rgba(255, 196, 0, 0.28); }
  .comment-mark.on { fill: rgba(255, 170, 0, 0.5); }
  .count-badge { margin-left: 5px; padding: 0 5px; border-radius: 8px; background: var(--accent); color: white; font-size: 10px; }
  .comment-card { border: 1px solid var(--border); border-radius: 6px; padding: 8px; margin: 6px 0; cursor: pointer; display: flex; flex-direction: column; gap: 4px; }
  .comment-card.on { border-color: #f0a500; }
  .comment-card.resolved { opacity: 0.6; }
  .comment-card blockquote { margin: 0; padding-left: 6px; border-left: 3px solid #f0a500; color: var(--muted); font-style: italic; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .comment-card blockquote.detached { border-left-color: var(--border); text-decoration: line-through; }
  .comment-card .comment-text { margin: 0; white-space: pre-wrap; }
  .comment-card .reply { margin-left: 10px; padding-left: 6px; border-left: 1px solid var(--border); }
  .comment-card .who { font-size: 11px; }
  .small { font-size: 11px; margin: 0; }
  .context-menu.spelling { position: fixed; top: auto; min-width: 180px; }
  .context-menu .suggestion { font-weight: 600; }
  .dictionary { margin: 2px 0 6px; }
  .found-mark { fill: rgba(255, 196, 0, 0.4); }
  .find-bar { grid-area: pages; align-self: start; justify-self: end; z-index: 5; margin: 10px 26px; padding: 8px; display: flex; flex-direction: column; gap: 6px; background: var(--panel, #24262c); border: 1px solid var(--border); border-radius: 8px; box-shadow: 0 6px 22px rgba(0, 0, 0, 0.5); }
  .find-bar .line { display: flex; gap: 4px; align-items: center; }
  .find-bar input { width: 220px; flex: 1; }
  .find-bar .count { min-width: 64px; text-align: center; font-size: 12px; color: var(--muted); }
  .find-bar button.icon { width: 26px; height: 26px; font-size: 12px; }
  .block-mark { fill: rgba(60, 120, 255, 0.07); stroke: #3c78ff; stroke-width: 1; }
  .error-mark { fill: rgba(255, 60, 60, 0.07); stroke: #e04848; stroke-width: 0.8; stroke-dasharray: 3 2; }
  .caret-mark { fill: #111; animation: blink 1.1s steps(1) infinite; }
  @keyframes blink { 50% { opacity: 0; } }
  /* Where the keys go: a field nobody sees, in the corner of the pages. */
  .keys { position: fixed; left: 0; top: 0; width: 1px; height: 1px; padding: 0; border: none; opacity: 0; resize: none; pointer-events: none; }

  .panel { grid-area: panel; border-left: 1px solid var(--border); overflow: auto; padding: 8px 10px 16px; display: flex; flex-direction: column; gap: 8px; }
  .tabs { display: flex; border: 1px solid var(--border); border-radius: 6px; overflow: hidden; flex: none; }
  .tabs button { flex: 1; border: none; border-radius: 0; padding: 5px 6px; }
  .tabs button.on { background: var(--accent); color: white; }
  .panel label { display: flex; flex-direction: column; gap: 3px; font-size: 12px; color: var(--muted); flex: none; min-width: 0; }
  .panel .row label { flex: 1; }
  .panel label.check { flex-direction: row; align-items: center; gap: 6px; color: var(--fg); font-size: 13px; flex: none; }
  .panel label.check input { width: auto; }
  .notation-list { display: flex; flex-direction: column; gap: 2px; max-height: 220px; overflow-y: auto; margin: 4px 0; }
  .notation-list button { display: flex; gap: 8px; align-items: baseline; text-align: left; padding: 2px 6px; font-size: 12px; }
  .notation-list button code { flex: none; font-size: 11px; color: var(--accent); }
  .notation-list button span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--muted); }
  .panel .row.tags { flex-wrap: wrap; align-items: center; }
  .panel select { background: var(--bg); color: var(--fg); border: 1px solid var(--border); border-radius: 6px; padding: 6px; font: inherit; width: 100%; }
  .panel textarea { resize: vertical; }
  .panel fieldset.subfigure { border: 1px solid var(--border); border-radius: 6px; padding: 4px 8px 8px; margin: 0; display: flex; flex-direction: column; gap: 6px; }
  .panel fieldset.subfigure legend { font-size: 12px; color: var(--muted); padding: 0 4px; }
  .panel .definitions textarea { width: 100%; box-sizing: border-box; }
  .panel p.hint { font-size: 12px; color: var(--muted); margin: 4px 0; }
  .panel textarea.source, .panel code { font-family: ui-monospace, "Cascadia Mono", Menlo, Consolas, monospace; font-size: 12.5px; }
  .panel code { background: var(--bg); padding: 0 3px; border-radius: 3px; }
  .row { display: flex; gap: 6px; align-items: flex-end; flex-wrap: wrap; }
  .row .file { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; align-self: center; font-size: 12.5px; }
  .short { max-width: 76px; }
  .muted { color: var(--muted); font-size: 12px; margin: 0; line-height: 1.45; }
  .error-text { color: #ff8f8f; font-size: 12px; margin: 0; white-space: pre-wrap; }
  .grid { display: grid; gap: 3px; }
  .grid input { padding: 4px 5px; font-size: 12.5px; min-width: 0; }
  .grid input.head { font-weight: 600; }
  .grid input.picked { outline: 2px solid var(--accent); outline-offset: -1px; }
  .author { display: flex; flex-direction: column; gap: 4px; padding: 6px; border: 1px solid var(--border); border-radius: 6px; }

  footer { grid-area: foot; padding: 2px 12px; border-top: 1px solid var(--border); color: var(--muted); font-size: 12px; min-height: 26px; display: flex; align-items: center; gap: 12px; }
  .status { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .status.bad { color: #ff8f8f; }
  .template-error { color: #ff8f8f; white-space: pre-wrap; font-size: 0.85em; }
  .zoom { display: inline-flex; gap: 3px; }
  .zoom button { padding: 1px 8px; min-height: 22px; font-size: 12px; }
  .zoom button.icon { width: 24px; height: 22px; }

  .completion { position: fixed; z-index: 50; min-width: 220px; max-width: 420px; background: var(--panel); border: 1px solid var(--border); border-radius: 8px; padding: 4px; box-shadow: 0 8px 24px rgba(0,0,0,0.45); display: flex; flex-direction: column; }
  .completion button { display: flex; gap: 12px; align-items: baseline; text-align: left; border: none; background: none; padding: 4px 8px; border-radius: 5px; font-size: 13px; }
  .completion button.on { background: var(--accent); color: white; }
  .completion .what { color: var(--muted); font-size: 11px; }
  .completion button.on .what { color: white; }

  .modal { position: fixed; inset: 0; background: rgba(0,0,0,0.6); display: flex; align-items: center; justify-content: center; z-index: 60; }
  .dialog.imported { width: 520px; max-height: 80vh; }
  .dialog.imported ul { margin: 0; padding-left: 18px; overflow-y: auto; font-size: 13px; }
  .dialog.imported li { margin-bottom: 6px; overflow-wrap: anywhere; }
  .dialog.imported .path { font-family: ui-monospace, monospace; font-size: 12px; overflow-wrap: anywhere; }
  .break-mark { stroke: #6b7bb8; stroke-width: 0.6; stroke-dasharray: 3 2; }
  .break-label { fill: #6b7bb8; font: 6px system-ui, sans-serif; text-anchor: middle; paint-order: stroke; stroke: white; stroke-width: 2px; }
  footer .count { background: none; border: none; color: inherit; font: inherit; padding: 0 4px; cursor: pointer; }
  footer .count:hover { text-decoration: underline; }
  footer .tracking { background: none; border: 1px solid currentColor; border-radius: 3px; color: #b3261e; font: inherit; font-size: 0.85em; padding: 0 5px; margin-right: 8px; cursor: pointer; }
  .dialog.word-count { width: 420px; }
  .word-count table { border-collapse: collapse; font-size: 13px; width: 100%; }
  .word-count th { text-align: left; font-weight: normal; color: var(--muted, inherit); padding: 3px 0; }
  .word-count td { text-align: right; padding: 3px 0; font-variant-numeric: tabular-nums; }
  .word-count thead th { text-align: right; font-size: 12px; }
  .word-count tr.total { border-top: 1px solid var(--border); font-weight: 600; }
  .word-count tr.selection { font-weight: 600; border-bottom: 1px solid var(--border); }
  .word-count .hint, .word-count .figures { font-size: 12px; opacity: 0.8; }
  .dialog { background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 16px; width: 360px; display: flex; flex-direction: column; gap: 12px; }
  .dialog h3 { margin: 0; font-size: 14px; text-transform: none; letter-spacing: 0; color: var(--fg); }
  .dialog p { margin: 0; }
</style>
