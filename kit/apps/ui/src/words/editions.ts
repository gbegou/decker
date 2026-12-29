// The words about the editions of a document: the panel, the export boxes, the view.
// Part of the English table (en.ts); each text says what it is (kinds.ts).

import { command, example, explain, heading, help, hint, label, option, status, type Table } from "./kinds";

export const editions = {
  "edition.title": heading("Editions"),
  "edition.edition": label("Edition"),
  "edition.name": label("Name"),
  "edition.nameHint": example("Teacher copy"),
  "edition.shows": label("Shows tags"),
  "edition.values": label("Values file"),
  "edition.default": hint("Used unless you choose another when you export."),
  "edition.add": command("Add edition"),
  "edition.remove": command("Remove edition"),
  "edition.makeFirst": command("Make default"),
  "edition.everything": option("Everything"),
  "edition.untagged": option("Without tagged blocks"),
  "edition.everythingHint": hint("Leaves nothing out."),
  "edition.untaggedHint": hint("Leaves out solutions and blocks with tags."),
  "edition.showsOnly": hint("Shows the blocks tagged {tags}, and leaves out the other tags."),
  "edition.none": status("This document has no editions yet. Add one in Document and layout."),
  "edition.exportHint": hint("This document has several editions. Choose the one to export."),
  "edition.export": command("Export…"),
  "only.label": label("Only in"),
  "only.every": example("Every edition"),
  "only.differs": example("Different tags"),
  "only.hint": explain("Tags such as teacher. Only the editions that show one of them have this block."),
  "viewEdition": command("Edition…"),
  "viewEdition.help": help("Choose an edition to dim what it leaves out."),
  "onlyIn": command("Only in…"),
  "onlyIn.help": help("Choose which editions the selected blocks are in."),
} satisfies Table;
