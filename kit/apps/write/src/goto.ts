// Going to the next misspelled word or tracked change, and back; to a block clicked in the source.
//
// F7 and Shift+F7 in decker Write: select the next (or previous) misspelled word and open its
// menu at it, with the suggestions, as Word and LibreOffice do with their spelling pane but
// without leaving the page.
//
// The session finds the word (`Call::NextMisspelt`), in the document's order and going round
// at the ends; the window selects it like any other selection and then opens the same menu a
// right click on the word opens. Kept out of Editor.svelte, which is long already.

import type { OpenDocument } from "$ui/document/open.svelte";
import { thingOfDocument } from "$ui/document/sourcePlaces";
import type { Block } from "$ui/wire/Block";
import type { BlockId } from "$ui/wire/BlockId";
import type { Selection } from "$ui/wire/Selection";
import type { Position } from "$ui/wire/Position";
import { selectionOf } from "$ui/document/review";
import { say } from "$ui/words/words";
import { tick } from "svelte";

/** What the search needs from the window: its pages, and its menu of a place. */
export interface MisspeltWindow {
  /** Closes the menu of a place if it is open: it is opened again at the new word. */
  closeMenu: () => void;
  /** Scrolls the caret into view and gives the keyboard to the pages. */
  reveal: () => void;
  /** Opens the menu of the place of the caret. */
  menuAtCaret: () => void;
}

/**
 * Selects the misspelled word after the selection (`forward`) or before it and opens its menu.
 * The caret is put at the start of the word (the selection runs backwards over it) so that
 * the menu opens under its first letter. Going round the end of the document, or finding
 * nothing, is said in the status bar. Gives whether the menu opens, for the keys pressed meanwhile
 * (`InOrder.until`): Enter takes the first suggestion, and is not typed over the word.
 */
export async function gotoMisspelt(document: OpenDocument, window: MisspeltWindow, forward: boolean): Promise<true | "perhaps"> {
  window.closeMenu();
  const found = await document.spell.next(forward);
  if (!found) {
    document.spell.say(say("spell.noMistakes"));
    return "perhaps";
  }
  document.spell.say(found.wrapped ? say(forward ? "spell.wrappedStart" : "spell.wrappedEnd") : null);
  const wanted = { anchor: found.end, focus: found.start };
  document.order.part(() => document.input({ type: "Select", value: { type: "Text", value: wanted } }));
  // The next description of the selection may still be the one of an earlier move (a click
  // just before F7): wait for the one that has the word selected.
  if (!(await selected(document, wanted))) return "perhaps";
  // The caret moved: let the pages draw it, then scroll it into view before measuring it.
  await tick();
  window.reveal();
  window.menuAtCaret();
  return true;
}

/**
 * Selects the tracked change after the selection (`forward`) or before it. Going round the end of
 * the document is said in the status bar, as for misspelled words.
 */
export async function gotoChange(document: OpenDocument, forward: boolean): Promise<void> {
  const found = await document.nextChange(forward);
  const selection = found && selectionOf(found.scope);
  if (!selection) return;
  document.spell.say(found.wrapped ? say(forward ? "spell.wrappedStart" : "spell.wrappedEnd") : null);
  document.input({ type: "Select", value: selection });
}

/** The kinds of block that are a text to type in; the others are selected whole. */
const TEXTS: readonly Block["kind"]["type"][] = ["Paragraph", "Heading", "ListItem", "Theorem", "Quote", "Styled"];

/** Puts the caret at the start of a block, or selects the block when it is not a text. */
export async function gotoBlock(document: OpenDocument, id: BlockId | null): Promise<void> {
  if (id === null || thingOfDocument(document.shown?.selection)?.block === id) return;
  // A find gone to meanwhile comes after it, or this would take the person away from there.
  await document.order.inTurn(async (send) => {
    const block = await document.block(id);
    if (!block) return;
    const at: Position = { block: id, part: { type: "Body" }, offset: 0 };
    const caret: Selection = { type: "Text", value: { anchor: at, focus: at } };
    send(() => document.input({ type: "Select", value: TEXTS.includes(block.kind.type) ? caret : { type: "Block", value: id } }));
  });
}

/**
 * Puts the caret where the document was left the last time. The place is asked again rather than kept
 * from the opening: its block has another id once the file was read again.
 */
export async function continueWhereLeft(document: OpenDocument): Promise<void> {
  const left = await document.leftAt();
  await gotoBlock(document, left?.block ?? null);
}

/** Whether the session's selection is `wanted`, waiting for its next descriptions up to a second and a half. */
async function selected(document: OpenDocument, wanted: { anchor: Position; focus: Position }): Promise<boolean> {
  const same = () => {
    const now = document.shown?.selection;
    return now?.type === "Text" && JSON.stringify(now.value) === JSON.stringify(wanted);
  };
  for (let tries = 0; tries < 4 && !same(); tries++) await document.nextShown();
  return same();
}
