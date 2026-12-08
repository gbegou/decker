<!--
  The document as source: its Markdown, with Typst formulas, in a code editor.

  This is another view of the same session as the pages. What is typed here is sent to
  the session, which reads it and changes the document to match (as one step that can
  be undone); the pages follow. What is done in the pages comes back here as new text.

  Which side wins: the one the person is working in. While the keyboard is in this
  editor its text is never replaced under the fingers; when it leaves, the text is
  read again from the session, which also tidies it (one sentence per line…).

  The editor is CodeMirror (https://codemirror.net).
-->
<script lang="ts">
  import { markdown } from "@codemirror/lang-markdown";
  import { EditorView, basicSetup } from "codemirror";
  import { onDestroy, onMount } from "svelte";
  import type { OpenDocument } from "../document/open.svelte";
  import { say } from "../words/words";

  interface Props {
    document: OpenDocument;
  }
  let { document }: Props = $props();

  /** How long after the last key the text is sent, in milliseconds. */
  const PAUSE = 300;

  let place: HTMLDivElement | undefined = $state();
  let view: EditorView | undefined;
  /** The timer that sends the text after a pause, when one is running. */
  let waiting: ReturnType<typeof setTimeout> | undefined;
  /** Whether this component is putting text in the editor itself (not the person). */
  let filling = false;

  /** Sends the text now, if some was typed since it was last sent. */
  function send(): void {
    if (waiting === undefined || !view) return;
    clearTimeout(waiting);
    waiting = undefined;
    document.setSource(view.state.doc.toString());
  }

  /** Puts the text of the session in the editor, unless it is the same already. */
  async function fill(): Promise<void> {
    const text = await document.source();
    if (!view || text === view.state.doc.toString()) return;
    filling = true;
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });
    filling = false;
  }

  onMount(() => {
    view = new EditorView({
      parent: place,
      extensions: [
        basicSetup,
        markdown(),
        EditorView.lineWrapping,
        EditorView.contentAttributes.of({ "aria-label": say("source.title") }),
        // Called after every change of the editor's state.
        EditorView.updateListener.of((update) => {
          if (update.docChanged && !filling) {
            clearTimeout(waiting);
            waiting = setTimeout(send, PAUSE);
            // Known at once, so that "Save" is offered before the text is sent.
            document.modified = true;
          }
          // The keyboard left: what was typed is sent, and the text is read again.
          if (update.focusChanged && !update.view.hasFocus) {
            send();
            void fill();
          }
        }),
      ],
    });
    void fill();
    // A save asked while the text waits for a pause takes the text as it is.
    document.holdsUnsent(send);
  });

  onDestroy(() => {
    document.holdsUnsent(null);
    send();
    view?.destroy();
  });

  // After a change made elsewhere (in the pages, by undo), the text is read again.
  $effect(() => {
    // Reading `revision` is what makes this run again when the document changes.
    void document.revision;
    if (view && !view.hasFocus) void fill();
  });
</script>

<div class="source" bind:this={place}></div>

<style>
  .source {
    height: 100%;
    overflow: hidden;
    background: var(--paper);
    color: #1d2230;
  }
  /* CodeMirror builds its own elements: `:global` lets these rules reach them. */
  .source :global(.cm-editor) {
    height: 100%;
    font-size: 13px;
  }
  .source :global(.cm-scroller) {
    font-family: ui-monospace, "SF Mono", Menlo, Consolas, monospace;
    line-height: 1.5;
  }
  .source :global(.cm-editor.cm-focused) {
    outline: none;
  }
</style>
