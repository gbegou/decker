// Drawing one page: its picture, and what a key changed over it.
//
// A page arrives as the text of an SVG picture, shown through `<img>`: that keeps it apart
// from the rest of the window (its styles and names cannot clash with ours). The browser
// takes a tenth of a second to read the picture of a full page: too long for a key. So
// after a key the session sends an *echo* (`EchoPage`): the lines that changed, as small
// pictures (**strips**), and how to cut the picture the window has around them (**pieces**:
// what is above stays, what is under moves up or down).
//
// A picture takes a moment to be read, even a small one. What is on the screen is left as it
// is until everything new is ready, then changed at once: a page never shows half a change.

import type { EchoPage } from "../wire/EchoPage";
import type { PagePiece } from "../wire/PagePiece";
import type { PageStrip } from "../wire/PageStrip";
import type { HeldPage } from "./pages";

/** What a sheet is asked to show. */
export interface Drawing {
  /** The page. Its picture is `null` when it has not come. */
  page: HeldPage;
  /** What changed since on it; `null` when it is as its picture. */
  patch: EchoPage | null;
  /** Whether the page is on the screen or near: the others are left blank, which costs nothing. */
  near: boolean;
}

/** The picture of a page, and the address the browser reads it at. */
interface Base {
  svg: string;
  address: string;
}

/** A picture on the sheet: the box that cuts it, and the image inside. */
interface Tile {
  box: HTMLDivElement;
  image: HTMLImageElement;
}

/** A length in points, as a length of the window: `--point` is the size of a point there. */
const points = (length: number): string => `calc(var(--point) * ${length})`;

/** Puts a box on the page: lengths in points from its top left corner. */
function place(style: CSSStyleDeclaration, left: number, top: number, width: number, height: number): void {
  style.left = points(left);
  style.top = points(top);
  style.width = points(width);
  style.height = points(height);
}

/** An address for an SVG picture, to give back with `URL.revokeObjectURL`. */
const addressOf = (svg: string): string => URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));

/** Draws a page inside an element, and draws it again each time something changes on it. */
export class Sheet {
  /** The pieces of the picture on the screen. Kept from one echo to the next: they are read. */
  private pieces: Tile[] = [];
  /** The strips on the screen. */
  private strips: Tile[] = [];
  /** The picture the pieces are cut from. */
  private base: Base | null = null;
  /** The one being read, to take its place. */
  private coming: Base | null = null;
  /** The number of the last drawing asked, and of the one on the screen. */
  private asked = 0;
  private drawn = 0;
  /** The number of the last drawing asked when the sheet was last cleared: those are not wanted. */
  private cleared = 0;

  constructor(private readonly host: HTMLElement) {}

  /** Shows a page. What was there stays until the new is ready. */
  async show({ page, patch, near }: Drawing): Promise<void> {
    const rank = ++this.asked;
    if (!near || page.svg === null) {
      if (!near) this.clear();
      return;
    }
    const base = this.baseOf(page.svg);
    const same = base === this.base;
    const whole: PagePiece = { left: 0, top: 0, right: page.width, bottom: page.height, down: 0 };
    const cuts = patch?.pieces ?? [whole];
    const pieces = cuts.map((_, at) => (same ? this.pieces[at] : undefined) ?? tile(base.address));
    const addresses: string[] = [];
    const strips = (patch?.strips ?? []).map((strip) => {
      addresses.push(addressOf(strip.svg));
      return tile(addresses[addresses.length - 1]!);
    });
    const fresh = [...pieces.filter((piece) => !this.pieces.includes(piece)), ...strips];
    // A picture that cannot be read is shown broken, as the browser does: the rest must come.
    await Promise.all(fresh.map((one) => one.image.decode().catch(() => {})));
    // Read, a small picture needs its address no more.
    addresses.forEach((address) => URL.revokeObjectURL(address));
    if (rank < this.drawn || rank <= this.cleared) return;
    this.drawn = rank;
    if (base !== this.base) {
      if (this.base) URL.revokeObjectURL(this.base.address);
      this.base = base;
      if (this.coming === base) this.coming = null;
    }
    this.pieces = pieces;
    this.strips = strips;
    cuts.forEach((cut, at) => put(pieces[at]!, cut, page));
    (patch?.strips ?? []).forEach((strip, at) => lay(strips[at]!, strip));
    this.host.replaceChildren(...pieces.map((one) => one.box), ...strips.map((one) => one.box));
  }

  /** The picture of the page: the one there is, the one being read, or a new one to read. */
  private baseOf(svg: string): Base {
    if (this.base?.svg === svg) return this.base;
    if (this.coming?.svg === svg) return this.coming;
    if (this.coming) URL.revokeObjectURL(this.coming.address);
    this.coming = { svg, address: addressOf(svg) };
    return this.coming;
  }

  /** Takes everything off the sheet, and gives back the memory of its pictures. */
  clear(): void {
    this.cleared = this.asked;
    for (const one of [this.base, this.coming]) if (one) URL.revokeObjectURL(one.address);
    this.base = null;
    this.coming = null;
    this.pieces = [];
    this.strips = [];
    this.host.replaceChildren();
  }
}

/** A picture in a box that cuts it. */
function tile(address: string): Tile {
  const box = document.createElement("div");
  const image = document.createElement("img");
  image.alt = "";
  image.draggable = false;
  image.decoding = "sync";
  image.src = address;
  box.append(image);
  return { box, image };
}

/** Puts a piece of the page's picture where an echo says. */
function put({ box, image }: Tile, cut: PagePiece, page: HeldPage): void {
  place(box.style, cut.left, cut.top + cut.down, cut.right - cut.left, cut.bottom - cut.top);
  place(image.style, -cut.left, -cut.top, page.width, page.height);
}

/** Puts a strip on the page. */
function lay({ box, image }: Tile, strip: PageStrip): void {
  place(box.style, strip.left, strip.top, strip.width, strip.height);
  place(image.style, 0, 0, strip.width, strip.height);
}

/** Draws a page in an element: `use:drawn={{ page, patch, near }}`. */
export function drawn(host: HTMLElement, drawing: Drawing): { update(next: Drawing): void; destroy(): void } {
  const sheet = new Sheet(host);
  void sheet.show(drawing);
  let last = drawing;
  return {
    update(next) {
      // The other pages of a document do not change with each key.
      if (next.page === last.page && next.patch === last.patch && next.near === last.near) return;
      last = next;
      void sheet.show(next);
    },
    destroy: () => sheet.clear(),
  };
}
