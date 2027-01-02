// Where decker Write's window starts: it puts the app in the page, or, when the address asks
// for a manager's window (`?panel=notations&session=3`), that panel on the session it names.

import { mount } from "svelte";
import "$ui/theme.css";
import { nameKeys } from "$ui/commands/keyNames";
import PanelWindow from "$ui/parts/PanelWindow.svelte";
import { panelRequestOf, windowLabel } from "$ui/panels/panels";
import { isAlone } from "$ui/panels/documents";
import { startDiagnosis } from "$ui/diagnosis/diagnosis.svelte";
import DiagnosisLayer from "$ui/parts/diagnosis/DiagnosisLayer.svelte";
import Tooltips from "$ui/tooltip/Tooltips.svelte";
import { followLanguage, startLanguage } from "$ui/words/language.svelte";
import App from "./App.svelte";
import { chooseBackend, chooseDocumentWindows, choosePanelWindows } from "./backend";

// Before anything listens to the keyboard.
nameKeys();
const target = document.getElementById("app");
if (!target) throw new Error("the page has no #app element");

const panel = panelRequestOf(location.search);
const windows = choosePanelWindows();
// The language comes first: everything drawn has words.
await startLanguage();
const backend = chooseBackend();
// What this window does and what goes wrong in it is watched before anything else is made.
const diagnosis = startDiagnosis(backend, panel ? windowLabel(panel.panel, panel.session) : "main");
void followLanguage(backend);
mount(DiagnosisLayer, { target, props: { diagnosis, first: !panel && !isAlone(location.search) } });
mount(Tooltips, { target });
if (panel) mount(PanelWindow, { target, props: { backend, request: panel, windows } });
else mount(App, { target, props: { backend, windows, documents: chooseDocumentWindows() } });
