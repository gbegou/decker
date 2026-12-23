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
  import type { Unsent } from "../document/unsent";
  import { markdown } from "@codemirror/lang-markdown";
  import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
  import { tags } from "@lezer/highlight";
  import { EditorView, basicSetup } from "codemirror";
  import { onDestroy, onMount } from "svelte";
  import type { Words } from "../words/en";
  import { say } from "../words/words";

  /**
   * What has a source: an open document (its Markdown) or an open presentation (its
   * `presentation.toml`).
   */
  interface Sourced {
    /** Whether it has changes that are not saved; set here as soon as a key is typed. */
    modified: boolean;
    /** The number of its state: the text is read again when it moves. */
    revision: number;
    /** Its source as it is now. */
    source(): Promise<string>;
    /** Makes it what this source describes. */
    setSource(text: string): void;
    /** Where this editor says how to send what it holds back. */
    readonly unsent: Unsent;
  }

  interface Props {
    document: Sourced;
    /** Whether the source is Markdown, coloured as such (a document's); else plain text. */
    markdown?: boolean;
    /** What the editor is called, for a screen reader. */
    title?: keyof Words;
    /** Where the editor opens in the text it is given: at what the window shows. Default: the start. */
    start?: (text: string) => number;
  }
  let { document, markdown: isMarkdown = true, title = "source.title", start = () => 0 }: Props = $props();

  /** How long after the last key the text is sent, in milliseconds. */
  const PAUSE = 300;

  /** The colours of the source: names of `theme.css`, so that they follow the dark theme. */
  const COLOURS = HighlightStyle.define([
    { tag: tags.heading, color: "var(--ink)", fontWeight: "600" },
    { tag: tags.strong, fontWeight: "600" },
    { tag: tags.emphasis, fontStyle: "italic" },
    { tag: [tags.link, tags.url, tags.labelName], color: "var(--accent)" },
    { tag: [tags.monospace, tags.string], color: "var(--success)" },
    { tag: [tags.keyword, tags.atom, tags.number, tags.escape], color: "var(--warning)" },
    { tag: [tags.meta, tags.comment, tags.processingInstruction, tags.quote], color: "var(--ink-soft)" },
  ]);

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
        syntaxHighlighting(COLOURS),
        isMarkdown ? markdown() : [],
        EditorView.lineWrapping,
        EditorView.contentAttributes.of({ "aria-label": say(title) }),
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
    void fill().then(() => {
      if (!view) return;
      const at = Math.min(start(view.state.doc.toString()), view.state.doc.length);
      view.dispatch({ selection: { anchor: at }, effects: EditorView.scrollIntoView(at, { y: "start", yMargin: 8 }) });
    });
    // A save asked while the text waits for a pause takes the text as it is.
    released = document.unsent.hold(send);
  });

  /** Says that this editor holds nothing any more. */
  let released: (() => void) | undefined;
  onDestroy(() => {
    released?.();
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
    background: var(--field);
    color: var(--ink);
  }
  /* CodeMirror builds its own elements: `:global` lets these rules reach them. */
  .source :global(.cm-editor) {
    height: 100%;
    font-size: 13px;
  }
  .source :global(.cm-scroller) {
    font-family: var(--mono);
    line-height: 1.55;
  }
  .source :global(.cm-editor.cm-focused) {
    outline: none;
  }
  .source :global(.cm-gutters) {
    border-right: 1px solid var(--line);
    background: var(--panel);
    color: var(--ink-soft);
  }
  .source :global(.cm-activeLine),
  .source :global(.cm-activeLineGutter) {
    background: var(--hover);
  }
  .source :global(.cm-cursor) {
    border-left-color: var(--accent);
  }
  /* The editor marks its own rule for the focused selection as stronger than any other. */
  .source :global(.cm-editor .cm-selectionBackground) {
    background: var(--accent-soft) !important;
  }
  .source :global(.cm-panels) {
    background: var(--panel);
    color: var(--ink);
  }
  .source :global(.cm-tooltip) {
    border-color: var(--line);
    background: var(--surface);
    color: var(--ink);
  }
</style>
