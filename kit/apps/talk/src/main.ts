// Where a window of decker Talk starts: it puts the app in the page.

import { mount } from "svelte";
import "$ui/theme.css";
import App from "./App.svelte";
import { chooseBackend, chooseWindows } from "./backend";

const target = document.getElementById("app");
if (!target) throw new Error("the page has no #app element");

mount(App, { target, props: { backend: chooseBackend(), windows: chooseWindows() } });
