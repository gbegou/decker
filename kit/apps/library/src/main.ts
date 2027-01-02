// Where a window of decker Library starts.

import { mount } from "svelte";
import "$ui/theme.css";
import { nameKeys } from "$ui/commands/keyNames";
import { startDiagnosis } from "$ui/diagnosis/diagnosis.svelte";
import DiagnosisLayer from "$ui/parts/diagnosis/DiagnosisLayer.svelte";
import Tooltips from "$ui/tooltip/Tooltips.svelte";
import { followLanguage, startLanguage } from "$ui/words/language.svelte";
import App from "./App.svelte";
import { chooseBackend } from "./backend";

// Before anything listens to the keyboard.
nameKeys();
const target = document.getElementById("app");
if (!target) throw new Error("the page has no #app element");

// The language comes first: everything drawn has words.
await startLanguage();
const backend = chooseBackend();
// What this window does and what goes wrong in it is watched before anything else is made.
const diagnosis = startDiagnosis(backend, "library");
void followLanguage(backend);
mount(DiagnosisLayer, { target, props: { diagnosis, first: true } });
mount(Tooltips, { target });
mount(App, { target, props: { backend } });
