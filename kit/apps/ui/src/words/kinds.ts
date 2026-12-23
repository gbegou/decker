// What each text of the interface is: a label, a command, a hint…
//
// Every entry of the table says its kind by the function that makes it:
//
//   "inspect.x": label("Left (pt)"),
//   "deleteSlide": command("Delete slide"),
//
// The kind decides which rules of docs/dev/wording.md the text must follow; the check
// (`npm run words:check`, rules.ts) reads it. It also tells a translator what they translate:
// a command and a heading with the same English words are not always the same in French.

/** What a text is on the screen. */
export type Kind =
  /** The name of a panel, a group, a menu, a dialog. */
  | "heading"
  /** What stands beside a field or a tick box, or names it for a screen reader. */
  | "label"
  /** What can be chosen in a list or a row of choices. */
  | "option"
  /** What a menu item, a button or a line of the palette does. */
  | "command"
  /** What a command does, in a sentence, for the list of commands of the manual. */
  | "help"
  /** The same for a command whose name does not tell enough: it is also the second line of its tooltip. */
  | "explain"
  /** A sentence under a field, a list or a heading: what to do, what will happen. */
  | "hint"
  /** The grey text of an empty field: an example of what goes there, or what empty means. */
  | "example"
  /** What is so, or has just happened: the status bar, the marks of a list, the news. */
  | "status"
  /** What could not be done, why, and what to do next. */
  | "error"
  /** What is asked before something is done. */
  | "question"
  /** What an empty list or panel says. */
  | "empty"
  /** A proper name, or a word printed as it is ("decker Write", "et al."). */
  | "name";

/** A text of the interface and what it is. */
export interface Text {
  /** What it is on the screen. */
  readonly kind: Kind;
  /** The words, with their `{holes}` (see `say` in words.ts). */
  readonly text: string;
}

/** The function that makes the texts of a kind. */
const of =
  (kind: Kind) =>
  (text: string): Text => ({ kind, text });

export const heading = of("heading");
export const label = of("label");
export const option = of("option");
export const command = of("command");
export const help = of("help");
export const explain = of("explain");
export const hint = of("hint");
export const example = of("example");
export const status = of("status");
export const error = of("error");
export const question = of("question");
export const empty = of("empty");
export const name = of("name");

/** A part of the table: every entry must say its kind, so a bare string does not compile. */
export type Table = Readonly<Record<string, Text>>;
