// The menus of decker Stage: every command of the app is in one of these.
//
// A command is named by its id (commands.ts); `|` is a line between two groups. The manual's
// page of keys is written in this order (kit/apps/manual/keys.mjs).

import { DIAGNOSIS_ITEMS } from "$ui/diagnosis/commands";
import type { Macros } from "$ui/macros/macros.svelte";
import type { Menu } from "$ui/parts/Menus.svelte";
import { TABLE_MENU } from "./tableCommands";

/** The menu bar of a presentation; the menu of macros lists those of the presentation too. */
export function menusOf(macros: Macros): Menu[] {
  return [
    {
      title: "menu.file",
      items: [
        "newPresentation", "newFromLayouts", "openPresentation", "openFolder", "closeFile", "importPowerPoint", "save", "saveAs", "saveAsFolder", "toggleVersions", "|",
        "exportPdf", "exportPowerPoint", "exportPng", "exportSvg", "exportTypst", "|", "presentTalk", "presentTalkHere", "present", "|", "settings", "quit",
      ],
    },
    {
      title: "menu.edit",
      items: [
        "undo", "redo", "repeatLast", "|", "cut", "copy", "paste", "pastePlain", "duplicate", "deleteSelection", "|",
        "copyStyle", "pasteStyle", "|", "find", "selectAllElements", "selectSameKind", "|", "palette",
      ],
    },
    {
      title: "menu.insert",
      items: [
        "insertTextBox", "insertPicture", "insertLibraryPicture", "insertVideo", "insertSlideTable", "insertFormulaBox", "insertCitation", "addBibEntries", "openBibliography", "openNotations", "newNotation", "|",
        "insertRectangle", "insertEllipse", "insertLine", "insertArrow", "|",
        "insertTriangle", "insertDiamond", "insertPentagon", "insertHexagon", "insertStar", "insertCallout", "insertBlockArrow", "|",
        "insertFreehand", "insertPath", "|",
        "insertTypstFigure", "insertChart", "insertPlot", "insertCodeListing", "|",
        "insertOutline", "insertReferences", "insertCredits", "insertSymbolList", "|",
        "insertSlideNumber", "insertDateField", "insertFooterField", "shareRepeated",
      ],
    },
    {
      title: "menu.format",
      items: [
        "bold", "italic", "underline", "strike", "code", "|",
        "superscript", "subscript", "smallCaps", "|",
        "highlight", "textColor", "|",
        "link", "openLink", "removeLink", "|",
        "clearStyle",
      ],
    },
    {
      title: "menu.slide",
      items: [
        "newSlide", "newOutlineSlide", "newSectionSlide", "newReferencesSlide", "newCreditsSlide", "newSymbolsSlide", "slidesFrom", "duplicateSlide", "deleteSlide", "|",
        "onlyInTalk", "onlyInHandout", "slideDraft", "onlyIn", "|",
        "editLayouts", "newLayout", "newTheme", "deleteDesign", "|", "applyLayouts", "saveLayouts",
      ],
    },
    { title: "menu.table", items: ["insertSlideTable", "|", ...TABLE_MENU], names: { insertSlideTable: "insertTable.inMenu" } },
    {
      title: "menu.arrange",
      items: [
        "bringToFront", "bringForward", "sendBackward", "sendToBack", "|", "groupElements", "ungroupElements", "|",
        "alignLeft", "alignCenter", "alignRight", "alignTop", "alignMiddle", "alignBottom", "|",
        "distributeHorizontally", "distributeVertically", "alignToSlide", "|",
        "rotateRight", "rotateLeft", "flipHorizontal", "flipVertical", "|", "editPoints", "|", "appearNext", "|", "lockElements", "hideElements",
      ],
    },
    // As in decker Write: the same names, in the same order.
    { title: "menu.review", items: ["nextMisspelt", "previousMisspelt", "toggleSpelling", "languageSelection", "languageTextBox", "languagePresentation"] },
    {
      title: "menu.view",
      items: [
        "toggleSorter", "toggleNotes", "toggleInspector", "properties", "toggleSlideSource", "toggleReview", "toggleNotations", "toggleVersions", "toggleProblems", "|",
        "toggleSnapping", "toggleGrid", "viewEdition", "|",
        "nextClick", "previousClick", "|",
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
