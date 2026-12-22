// Where a window of decker Talk starts: it puts the app in the page.

import { mount } from "svelte";
import "$ui/theme.css";
import App from "./App.svelte";
import { chooseBackend, chooseWindows } from "./backend";
import { reportTo, watchPage } from "$ui/backend/report";

const target = document.getElementById("app");
if (!target) throw new Error("the page has no #app element");

const backend = chooseBackend();
// What goes wrong in this window is kept and written to the log (see $ui/backend/report).
reportTo(backend);
watchPage(window);
mount(App, { target, props: { backend, windows: chooseWindows() } });
