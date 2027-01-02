// Where a window of decker Talk starts: it puts the app in the page.

import { mount } from "svelte";
import "$ui/theme.css";
import { nameKeys } from "$ui/commands/keyNames";
import { followLanguage, startLanguage } from "$ui/words/language.svelte";
import App from "./App.svelte";
import { chooseBackend, chooseWindows } from "./backend";
import { startDiagnosis } from "$ui/diagnosis/diagnosis.svelte";
import DiagnosisLayer from "$ui/parts/diagnosis/DiagnosisLayer.svelte";
import Tooltips from "$ui/tooltip/Tooltips.svelte";
import { speakOfSlides } from "$ui/words/words";

// Before anything listens to the keyboard.
nameKeys();
speakOfSlides();
const target = document.getElementById("app");
if (!target) throw new Error("the page has no #app element");

// The language comes first: everything drawn has words.
await startLanguage();
const backend = chooseBackend();
const audience = new URLSearchParams(location.search).has("audience");
// What this window does and what goes wrong in it is watched before anything else is made. The
// audience's window is watched too, but shows nothing of it.
const diagnosis = startDiagnosis(backend, audience ? "audience" : "main");
void followLanguage(backend);
if (!audience) mount(DiagnosisLayer, { target, props: { diagnosis, first: true } });
// The window the audience sees shows the slides and nothing else.
if (!audience) mount(Tooltips, { target });
mount(App, { target, props: { backend, windows: chooseWindows() } });
