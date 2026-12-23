// Where decker Stage's window starts: it puts the app in the page.

import { mount } from "svelte";
import "$ui/theme.css";
import App from "./App.svelte";
import { chooseBackend } from "./backend";
import { startDiagnosis } from "$ui/diagnosis/diagnosis.svelte";
import DiagnosisLayer from "$ui/parts/diagnosis/DiagnosisLayer.svelte";
import Tooltips from "$ui/tooltip/Tooltips.svelte";
import { speakOfSlides } from "$ui/words/words";

speakOfSlides();
const target = document.getElementById("app");
if (!target) throw new Error("the page has no #app element");

const backend = chooseBackend();
// What this window does and what goes wrong in it is watched before anything else is made.
const diagnosis = startDiagnosis(backend, "main");
mount(DiagnosisLayer, { target, props: { diagnosis, first: true } });
mount(Tooltips, { target });
mount(App, { target, props: { backend } });
