// Every word the person reads in the apps, in English.
//
// Components never hold a sentence of their own: they take it from here, by name, with `say`
// (words.ts). The words are in one file for each part of the apps; each text says what it is
// (kinds.ts), and docs/dev/wording.md says how it must then be written. `npm run words:check`
// checks it.

import { bibliography } from "./bibliography";
import { diagnosis } from "./diagnosis";
import { editing } from "./editing";
import { editions } from "./editions";
import { files } from "./files";
import { inspect } from "./inspect";
import { layout } from "./layout";
import { library } from "./library";
import { macros } from "./macros";
import { notations } from "./notations";
import { pdf } from "./pdf";
import { presentation } from "./presentation";
import { review } from "./review";
import { slides } from "./slides";
import { spelling } from "./spelling";
import { stage } from "./stage";
import { talk } from "./talk";
import { write } from "./write";

/** The whole table, by name. No name may be in two files: words.test.ts checks it. */
export const en = {
  ...editing,
  ...write,
  ...layout,
  ...spelling,
  ...review,
  ...stage,
  ...inspect,
  ...slides,
  ...talk,
  ...macros,
  ...notations,
  ...bibliography,
  ...library,
  ...diagnosis,
  ...files,
  ...presentation,
  ...pdf,
  ...editions,
};

/** The files of the table, by the part of the apps they are for: for the check and its lists. */
export const parts = { editing, write, layout, spelling, review, stage, inspect, slides, talk, macros, notations, bibliography, library, diagnosis, files, presentation, pdf, editions };

/** The name of a text. */
export type Name = keyof typeof en;

/**
 * The words of a language: a text for every name. Another language is another table with this
 * type, so that the compiler says which names are missing; its kinds are those of the English.
 */
export type Words = Record<Name, string>;
