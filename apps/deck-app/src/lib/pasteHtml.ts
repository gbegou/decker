// Formatted text copied in another program (a word processor, a browser, a
// spreadsheet), read from the clipboard's HTML as the blocks of a written
// document: paragraphs, headings, list items and tables, with bold and italic.

export interface PastedRun { text: string; bold?: boolean; italic?: boolean }
export type Pasted =
  | { kind: "paragraph"; runs: PastedRun[] }
  | { kind: "heading"; level: number; runs: PastedRun[] }
  | { kind: "list_item"; level: number; ordered: boolean; runs: PastedRun[] }
  | { kind: "table"; rows: string[][]; header: boolean };

type Shape = { kind: "paragraph" } | { kind: "heading"; level: number } | { kind: "list_item"; level: number; ordered: boolean };
interface Style { bold: boolean; italic: boolean; pre: boolean }

const SKIPPED = new Set(["style", "script", "head", "title", "meta", "link", "template", "noscript", "svg", "img", "picture", "video", "audio", "iframe", "object", "button", "select", "textarea", "input"]);
const BLOCKS = new Set(["p", "div", "section", "article", "aside", "main", "nav", "blockquote", "pre", "li", "ul", "ol", "dl", "dt", "dd", "header", "footer", "figure", "figcaption", "address", "hr", "tr", "td", "th", "table", "caption", "center", "form", "fieldset"]);

/** One line of text, its spaces collapsed. */
function flat(text: string): string {
  return text.replace(/[ \t\r\n\f]+/g, " ").trim();
}

/** The blocks of an HTML fragment; none when it holds no text. */
export function htmlBlocks(html: string): Pasted[] {
  const doc = new DOMParser().parseFromString(html, "text/html");
  const out: Pasted[] = [];
  let runs: PastedRun[] = [];
  let shape: Shape = { kind: "paragraph" };

  const flush = () => {
    // Spaces at the ends of a block are not text.
    while (runs.length && !runs[0].text.replace(/^[ \n]+/, "")) runs.shift();
    if (runs.length) runs[0].text = runs[0].text.replace(/^[ \n]+/, "");
    while (runs.length && !runs[runs.length - 1].text.replace(/[ \n]+$/, "")) runs.pop();
    if (runs.length) runs[runs.length - 1].text = runs[runs.length - 1].text.replace(/[ \n]+$/, "");
    if (runs.some((r) => r.text.replace(/[\s ]/g, ""))) out.push({ ...shape, runs } as Pasted);
    runs = [];
    shape = { kind: "paragraph" };
  };
  const push = (text: string, style: Style) => {
    if (!text) return;
    const last = runs[runs.length - 1];
    if (!style.pre && text.startsWith(" ") && (!last || last.text.endsWith(" "))) text = text.slice(1);
    if (!text) return;
    if (last && !!last.bold === style.bold && !!last.italic === style.italic) last.text += text;
    else runs.push({ text, bold: style.bold, italic: style.italic });
  };

  const table = (el: HTMLTableElement, style: Style, depth: number, ordered: boolean) => {
    const rows = [...el.rows].map((row) => [...row.cells].map((cell) => flat(cell.textContent ?? "")));
    const cells = rows.reduce((n, row) => n + row.length, 0);
    if (cells <= 1) {
      // A table of one cell is there for the layout: its content is the text.
      for (const child of el.querySelectorAll(":scope > tbody > tr > td, :scope > tr > td, :scope > tbody > tr > th")) walk(child, style, depth, ordered);
      return;
    }
    if (!rows.some((row) => row.some((cell) => cell))) return;
    const first = el.rows[0];
    const header = !!first && (first.parentElement?.tagName === "THEAD" || [...first.cells].every((c) => c.tagName === "TH"));
    out.push({ kind: "table", rows: rows.filter((row) => row.length), header });
  };

  const walk = (node: Node, style: Style, depth: number, ordered: boolean) => {
    if (node.nodeType === Node.TEXT_NODE) {
      const text = node.nodeValue ?? "";
      if (style.pre) {
        text.replace(/\r\n?/g, "\n").split("\n").forEach((line, i) => { if (i) flush(); push(line, style); });
      } else push(text.replace(/[ \t\r\n\f]+/g, " "), style);
      return;
    }
    if (node.nodeType !== Node.ELEMENT_NODE) return;
    const el = node as HTMLElement;
    const tag = el.tagName.toLowerCase();
    if (SKIPPED.has(tag)) return;
    const css = (el.getAttribute("style") ?? "").toLowerCase();
    // What a word processor writes before a list item, for programs without lists.
    if (/mso-list:\s*ignore/.test(css) || /display:\s*none/.test(css)) return;
    if (tag === "br") { flush(); return; }
    if (tag === "table") { flush(); table(el as HTMLTableElement, style, depth, ordered); return; }

    const next: Style = { ...style };
    const weight = /font-weight:\s*([a-z0-9]+)/.exec(css)?.[1];
    if (tag === "b" || tag === "strong") next.bold = true;
    if (weight) next.bold = weight === "bold" || weight === "bolder" || Number(weight) >= 600;
    if (tag === "i" || tag === "em" || tag === "cite" || tag === "var") next.italic = true;
    const slant = /font-style:\s*([a-z]+)/.exec(css)?.[1];
    if (slant) next.italic = slant === "italic" || slant === "oblique";
    if (tag === "pre" || /white-space:\s*pre/.test(css)) next.pre = true;

    const heading = /^h([1-6])$/.exec(tag);
    const block = BLOCKS.has(tag) || !!heading;
    if (block) flush();
    if (heading) {
      shape = { kind: "heading", level: Number(heading[1]) };
      next.bold = false;
    } else if (tag === "li") {
      shape = { kind: "list_item", level: Math.max(0, depth - 1), ordered };
    } else if (tag === "p" && /mso-list:/.test(css)) {
      // A list item as a word processor writes it: a paragraph with its level.
      const level = Number(/level(\d+)/.exec(css)?.[1] ?? "1");
      const marker = flat(el.querySelector("[style*='mso-list:Ignore' i], [style*='mso-list: Ignore' i]")?.textContent ?? "");
      shape = { kind: "list_item", level: Math.max(0, level - 1), ordered: /^(\d+|[a-z]|[ivxlc]+)[.)]/i.test(marker) };
    }
    const lists = tag === "ul" || tag === "ol";
    for (const child of el.childNodes) {
      walk(child, next, lists ? depth + 1 : depth, lists ? tag === "ol" : ordered);
    }
    if (block) flush();
  };

  walk(doc.body, { bold: false, italic: false, pre: false }, 0, false);
  flush();
  return out;
}
