// What the texts shared by the windows say in one of slides, where they are about a
// presentation instead of a document. A text is named as the shared one, with `@slides` after:
// `say` takes it in a window that said it is of slides (`speakOfSlides` in words.ts).
// Part of the English table (en.ts); each text says what it is (kinds.ts).

import { command, error, explain, heading, help, hint, option, question, status, type Table } from "./kinds";

export const presentation = {
  "copyDiagnostics.help@slides": explain("Copy what is needed to report a problem: versions, system, last errors. No text of the presentation is included."),
  "saveDiagnostics.help@slides": explain("Save one file to send, with the diagnostics, the logs and the crash reports. No text of the presentation is included."),
  "debugMode.help@slides": explain("Write a detailed log of everything decker does, until you turn it off. No text of the presentation is included."),
  "diagnosis.lead@slides": hint("The diagnostics are on the clipboard. Paste them in your report. They contain no text of your presentation."),
  "diagnosis.notCopied@slides": error("Could not copy the diagnostics to the clipboard. Select the text below and copy it. It contains no text of your presentation."),
  "diagnosis.recordedLead@slides": hint("Save the recording as one file and send it. It contains what decker did, not the text of your presentation."),
  "diagnosis.recordedPictures@slides": hint("The recording has {count} {count|screenshot|screenshots} of decker, which show your presentation. You choose whether to include {count|it|them}."),
  "charStyle.help@slides": explain("Give the selected text a character style of the presentation (Keyword, Species)."),
  "closeFile.help@slides": help("Close the presentation and go back to the start screen."),
  "open.help@slides": help("Open another presentation."),
  "insertSymbolList.help@slides": explain("Insert the list of the notations used in the presentation."),
  "toggleVersions.help@slides": help("Show or hide the versions of the presentation, to save, compare or restore one."),
  "toggleProblems.help@slides": explain("Show or hide the errors and warnings about the presentation."),
  "openBibliography.help@slides": explain("Open your bibliography in decker Library, to cite from it in this presentation."),
  "openNotations.help@slides": explain("Open your notations in decker Library, to use them in this presentation."),
  "macros.document@slides": status("This presentation"),
  "macros.newDocument@slides": option("Presentation macros folder"),
  "macros.consentTitle@slides": question("Run a macro that came with this presentation?"),
  "macros.consentLead@slides": hint("A macro is a Python program with full access to your files, not only to this presentation. Run it only if you trust where the presentation came from. You are asked once for this folder."),
  "versions.compare.help@slides": help("Show the slides that changed since this version."),
  "versions.restore.help@slides": help("Return the presentation to this version. The current state is saved as a version first."),
  "language.same@slides": option("Same as presentation"),
  "spell.ignoreDocument@slides": command("Ignore in presentation"),
  "find.help@slides": help("Find text in the slides and the speaker notes and replace it."),
  "source.title@slides": heading("Presentation source"),
  "source.readOnly@slides": hint("Read-only: decker writes this text from the presentation."),
  "recovery.question@slides": question("decker closed before this presentation was saved. Recover the unsaved changes?"),
  "outside.reloaded@slides": status("Reloaded: the presentation changed on disk"),
} as const satisfies Table;
