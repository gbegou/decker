// The menus of decker Write: every command of the app is in one of these.
//
// A command is named by its id (commands.ts); `|` is a line between two groups. The manual's
// page of keys is written in this order (kit/apps/manual/keys.mjs).

import { DIAGNOSIS_ITEMS } from "$ui/diagnosis/commands";
import type { Macros } from "$ui/macros/macros.svelte";
import type { Menu } from "$ui/parts/Menus.svelte";
import type { CommandId } from "$ui/commands/registry";
import { TABLE_MENU } from "./commands";

/** The menus of a Typst project: it is edited as source, so most commands are not for it. */
export const PROJECT_MENUS: Menu[] = [
  { title: "menu.file", items: ["newDocument", "newExam", "open", "openFolder", "closeFile", "importFile", "save", "saveAs", "saveAsFolder", "|", "exportPdf", "|", "settings", "quit"] },
  { title: "menu.view", items: ["toggleProblems", "|", "zoomIn", "zoomOut", "zoomReset"] },
  { title: "menu.help", items: DIAGNOSIS_ITEMS },
];

/** What is of the whole document, and not in the menus of a chapter that is open alone. */
const OF_WHOLE: readonly (CommandId | "|")[] = ["saveAs", "saveAsFolder", "exportPandoc", "mergeWord", "numbersOnDemand", "chaptersInFiles", "openChapter", "trackChanges"];

/** The menu bar of a chapter that is open alone: that of a document, with the way to the whole. */
export function chapterMenus(macros: Macros, create?: (template: string) => void): Menu[] {
  const without = (menu: Menu): Menu => {
    const items = menu.items.filter((item) => !OF_WHOLE.includes(item));
    // No two lines in a row, where a whole group went.
    return { ...menu, items: items.filter((item, rank) => item !== "|" || (rank > 0 && items[rank - 1] !== "|")) };
  };
  const [file, ...others] = documentMenus(macros, create).map(without);
  return file ? [{ ...file, items: ["openMain", ...file.items] }, ...others] : others;
}

/**
 * The menu bar of a document; the menu of macros lists those of the document too. `create` makes a document from a
 * template of an extension.
 */
export function documentMenus(macros: Macros, create: (template: string) => void = () => {}): Menu[] {
  return [
    { title: "menu.file", items: ["newDocument", "newExam", "open", "openFolder", "closeFile", "importFile", "save", "saveAs", "saveAsFolder", "toggleVersions", "|", "exportPdf", "exportTypst", "exportLatex", "exportWord", "exportPandoc", "|", "mergeWord", "|", "settings", "quit"], under: { newExam: () => macros.templates(create) } },
    { title: "menu.edit", items: ["undo", "redo", "|", "cut", "copy", "paste", "pastePlain", "pasteSource", "|", "find", "selectAll", "|", "updateNumbers", "numbersOnDemand", "|", "chaptersInFiles", "openChapter", "|", "palette"] },
    {
      title: "menu.insert",
      items: [
        "insertFormula", "insertEquation", "insertCitation", "addBibEntries", "openBibliography", "openNotations", "insertNote", "|",
        "insertFigure", "insertLibraryPicture", "insertDrawing", "editDrawing", "insertTable", "insertCode", "insertRaw", "|",
        "insertPageBreak", "insertAppendix", "insertAnswer", "insertPoints", "insertExercisePoints", "insertQuestions", "|",
        "insertContents", "insertFigureList", "insertTableList", "insertIndex", "insertIndexEntry",
        "insertSymbolList", "insertAcronymList", "insertCreditList", "|", "newBibEntry", "newNotation",
      ],
    },
    {
      title: "menu.format",
      items: [
        "chooseShape", "paragraph", "heading1", "heading2", "heading3", "bulletList", "numberList", "|",
        "bold", "italic", "underline", "strike", "code", "|",
        "superscript", "subscript", "smallCaps", "|",
        "highlight", "textColor", "|",
        "link", "openLink", "removeLink", "|",
        "charStyle", "clearCharStyle", "|",
        "onlyIn", "|",
        "clearStyle",
      ],
    },
    {
      title: "menu.table",
      items: ["insertTable", "|", ...TABLE_MENU],
      names: { insertTable: "insertTable.inMenu" },
    },
    { title: "menu.review", items: ["trackChanges", "nextChange", "previousChange", "|", "addComment", "|", "acceptAll", "rejectAll", "|", "nextMisspelt", "previousMisspelt", "toggleSpelling", "languageSelection", "languageParagraph"] },
    {
      title: "menu.view",
      items: [
        "toggleOutline", "toggleSource", "toggleInspector", "properties", "toggleDocument", "toggleReview", "toggleBibliography", "toggleNotations", "toggleVersions", "toggleProblems",
        "|",
        "showLabels", "viewEdition", "|",
        "nextPane", "previousPane", "|",
        "zoomIn", "zoomOut", "zoomReset",
      ],
    },
    {
      title: "menu.macros",
      items: ["newMacro", "openMacroFolder", "stopMacro", "toggleMacros", "macroInterpreter"],
      more: () => macros.entries(),
      onopen: () => void macros.refresh(),
    },
    { title: "menu.help", items: ["help", "|", ...DIAGNOSIS_ITEMS] },
  ];
}
