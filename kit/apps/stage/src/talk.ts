// "Present" in decker Stage: decker Talk presents the presentation being edited, with the
// presenter's view and the audience's window, unsaved changes included, then Stage shows the
// slide the talk stopped at.
//
// In the app, Stage starts the Talk program installed beside it, whose windows work on
// Stage's own session through a pipe (kit/crates/decker/src/apps/present.rs). In a browser (development,
// tests) Talk is another page: it is opened in a new tab, on the same `decker serve`, and
// follows the session there (`?follow=3&from=12`). Either way Talk tells the session where it
// stopped (`Presented`), and `onPresented` shows that slide here.

import type { Backend } from "$ui/backend/backend";
import type { OpenPresentation } from "$ui/slides/open.svelte";
import type { SlideId } from "$ui/wire/SlideId";
import { invoke } from "@tauri-apps/api/core";
import { say } from "$ui/words/words";

/** Whether the page runs inside the app. */
const inApp = (): boolean => "__TAURI_INTERNALS__" in window;

/**
 * The address of Talk's page in a browser: given in this page's address (`?talk=…`), else
 * where Talk's development server listens.
 */
export function talkPage(query: URLSearchParams): string {
  return query.get("talk") ?? "http://localhost:1422/";
}

/** The address of Talk's page presenting a session of `decker serve` on a port, from a slide. */
export function talkAddress(page: string, port: string, session: number, slide: SlideId | null): string {
  const query = new URLSearchParams({ serve: port, follow: String(session) });
  if (slide !== null) query.set("from", String(slide));
  return `${page}${page.includes("?") ? "&" : "?"}${query.toString()}`;
}

/**
 * Starts decker Talk on the presentation, from a slide (`null`: from the first). Gives `null`
 * once Talk is started, or why it could not be (Talk is not installed beside Stage, the
 * browser refused the tab).
 */
export async function presentWithTalk(presentation: OpenPresentation, slide: SlideId | null): Promise<string | null> {
  if (inApp()) {
    try {
      await invoke("present_with_talk", { session: presentation.session, slide });
      return null;
    } catch (error) {
      return String(error);
    }
  }
  const query = new URLSearchParams(location.search);
  const opened = window.open(talkAddress(talkPage(query), query.get("serve") ?? "4780", presentation.session, slide), "decker-talk");
  return opened ? null : say("talk.blocked");
}

/** Shows the slide a talk given by decker Talk stopped at, when Talk says so. Gives what stops listening. */
export function onPresented(backend: Backend, presentation: OpenPresentation): () => void {
  return backend.listen((push) => {
    if (push.session !== presentation.session || push.event.type !== "Window") return;
    const request = push.event.value;
    if (request.type !== "Presented") return;
    // The editor shows slides as the talk has them again, whatever Talk presented.
    void presentation.presentEdition(null);
    if (request.value.slide !== null) presentation.show(request.value.slide);
  });
}
