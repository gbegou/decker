<!--
  The window of a panel (a manager) that has a window of its own.

  It is a second window on a session the main window opened: it attaches to it
  (`OpenDocument.follow`), shows the panel, and asks through the session for what only the main
  window can do ("show me the place I chose", "put this panel back beside the pages"). It never
  opens or closes the document: when the session is closed it closes itself.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import type { Backend } from "../backend/backend";
  import { OpenDocument } from "../document/open.svelte";
  import { detachable, setPlacement, windowTitle, type PanelRequest } from "../panels/panels";
  import { PANEL_COMPONENTS } from "../panels/registry";
  import type { PanelWindows } from "../panels/windows";
  import { nameOf } from "../settings/settings";
  import { say } from "../words/words";

  interface Props {
    backend: Backend;
    /** The panel and the session this window shows. */
    request: PanelRequest;
    windows: PanelWindows;
  }
  let { backend, request, windows }: Props = $props();

  /** The document, once this window has attached to its session. */
  let document: OpenDocument | null = $state(null);
  /** Why it could not attach (the session is not open any more). */
  let failure: string | null = $state(null);
  /** Grows when a new entry is asked for, by the address or by the main window. */
  let newRequest = $state(0);

  // `request` does not change for the life of the window.
  // svelte-ignore state_referenced_locally
  const declared = detachable(request.panel);
  // svelte-ignore state_referenced_locally
  const Panel = PANEL_COMPONENTS[request.panel];

  onMount(() => {
    let stop = () => {};
    OpenDocument.follow(backend, request.session)
      .then((followed) => {
        document = followed;
        stop = followed.onWindowRequest((asked) => {
          if (asked.type === "New" && asked.value.panel === request.panel) newRequest += 1;
        });
        if (request.create) newRequest += 1;
      })
      .catch((error: unknown) => (failure = error instanceof Error ? error.message : String(error)));
    windows.remember(request.panel, localStorage);
    return () => {
      stop();
      void document?.close();
    };
  });

  // The title says which document: the window of a document is not mistaken for another's.
  $effect(() => {
    if (document && declared) globalThis.document.title = windowTitle(say(declared.title), nameOf(document.path));
  });

  // The session was closed (the document was closed in the main window): nothing is left to show.
  $effect(() => {
    if (document?.closed) windows.closeSelf();
  });

  /** Docks the panel: the person's choice is kept, the main window is asked to show it, this one goes. */
  function dock(): void {
    setPlacement(localStorage, request.panel, "docked");
    document?.tell({ type: "Dock", value: { panel: request.panel } });
    // The request is on its way before the window goes.
    setTimeout(() => windows.closeSelf(), 50);
  }

  /** Control or Command with W closes the window, as in any window. Escape does not. */
  function keyDown(event: KeyboardEvent): void {
    if ((event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "w") {
      event.preventDefault();
      windows.closeSelf();
    }
  }
</script>

<svelte:window onkeydown={keyDown} />

<main>
  {#if document && Panel}
    <Panel
      {document}
      {newRequest}
      windowed
      onplace={dock}
      onwent={() => document?.tell({ type: "Reveal" })}
    />
  {:else if failure}
    <p class="failure" role="alert">{say("start.failed")} {failure}</p>
  {/if}
  {#if document?.closed}
    <p class="failure" role="status">{say("panel.closed")}</p>
  {/if}
</main>

<style>
  main {
    height: 100vh;
    background: var(--panel);
  }
  .failure {
    margin: 0;
    padding: 20px;
    color: var(--error);
  }
</style>
