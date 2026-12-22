// Where decker Write's window starts: it puts the app in the page, or, when the address asks
// for a manager's window (`?panel=notations&session=3`), that panel on the session it names.

import { mount } from "svelte";
import "$ui/theme.css";
import PanelWindow from "$ui/parts/PanelWindow.svelte";
import { panelRequestOf } from "$ui/panels/panels";
import { reportTo, watchPage } from "$ui/backend/report";
import App from "./App.svelte";
import { chooseBackend, choosePanelWindows } from "./backend";

const target = document.getElementById("app");
if (!target) throw new Error("the page has no #app element");

const panel = panelRequestOf(location.search);
const windows = choosePanelWindows();
const backend = chooseBackend();
// What goes wrong in this window is kept and written to the log (see $ui/backend/report).
reportTo(backend);
watchPage(window);
if (panel) mount(PanelWindow, { target, props: { backend, request: panel, windows } });
else mount(App, { target, props: { backend, windows } });
