// Reads and writes the files of translations (`languages/fr.po`), in the format of gettext, which
// Poedit, Weblate and most translators know.
//
// Of the format, only what these files use: the comments of an entry, its context (here the name of the
// text in the English table), the English, and the translation. Plurals are written in the text itself,
// `{count|page|pages}` (see `say` in words.ts), not in the way of gettext.

/** An entry of a file of translations. */
export interface Entry {
  /** The lines about it that start with `#`, as they are written. */
  comments: string[];
  /** Its name in the English table; `null` for a sentence of the Rust side, which has none. */
  name: string | null;
  /** The English it was translated from. */
  english: string;
  /** The translation; empty when there is none yet. */
  text: string;
}

/** The text between the quotes of a line of the file. */
const unquoted = (line: string): string =>
  line.slice(line.indexOf('"') + 1, line.lastIndexOf('"')).replace(/\\([\\"nt])/g, (_, sign: string) => ({ n: "\n", t: "\t" })[sign] ?? sign);

/** A text as the file writes it. */
const quoted = (text: string): string => `"${text.replace(/[\\"]/g, "\\$&").replace(/\n/g, "\\n").replace(/\t/g, "\\t")}"`;

/** The entries of a file, its header first (its English is empty). */
export function readPo(file: string): Entry[] {
  const entries: Entry[] = [];
  for (const part of file.replace(/\r\n/g, "\n").trim().split(/\n{2,}/)) {
    const entry: Entry = { comments: [], name: null, english: "", text: "" };
    let last: "name" | "english" | "text" | null = null;
    for (const line of part.split("\n")) {
      if (line.startsWith("#")) entry.comments.push(line);
      else if (line.startsWith('"') && last) entry[last] = (entry[last] ?? "") + unquoted(line);
      else {
        last = line.startsWith("msgctxt ") ? "name" : line.startsWith("msgid ") ? "english" : line.startsWith("msgstr ") ? "text" : null;
        if (last) entry[last] = unquoted(line);
      }
    }
    if (last) entries.push(entry);
  }
  return entries;
}

/** The file of these entries. */
export function writePo(entries: Entry[]): string {
  const written = entries.map(({ comments, name, english, text }) => {
    const lines = [...comments];
    if (name !== null) lines.push(`msgctxt ${quoted(name)}`);
    // The header is easier to read with a line for each of its fields.
    const header = english === "" && name === null;
    lines.push(`msgid ${quoted(english)}`);
    lines.push(header ? `msgstr ""\n${text.split(/(?<=\n)/).map(quoted).join("\n")}` : `msgstr ${quoted(text)}`);
    return lines.join("\n");
  });
  return `${written.join("\n\n")}\n`;
}
