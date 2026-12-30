<!--
  A source of what is open, in a code editor: the text of its file (Markdown for a document),
  which can be edited, or what the Typst or LaTeX export writes, which can only be read.
  SourcePanel.svelte puts it under the switch between them.

  This is another view of the same session as the pages. What is typed here is sent to
  the session, which reads it and changes the document to match (as one step that can
  be undone); the pages follow. What is done in the pages comes back here as new text.

  Which side wins: the one the person is working in. While the keyboard is in this
  editor its text is never replaced under the fingers; when it leaves, the text is
  read again from the session, which also tidies it (one sentence per line…).

  The text of what the cursor of the pages is in is marked, and kept in view; a click in the
  text takes the pages there. The session says where everything is (document/sourcePlaces.ts).

  The editor is CodeMirror (https://codemirror.net).
-->
<script lang="ts">
  import { difference, fileOf, placeAt, placeOf, sameThing, type SourceThing } from "../document/sourcePlaces";
  import type { Unsent } from "../document/unsent";
  import { markdown } from "@codemirror/lang-markdown";
  import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
  import { EditorState, Prec, StateEffect, StateField } from "@codemirror/state";
  import { Decoration, keymap, type DecorationSet } from "@codemirror/view";
  import { tags } from "@lezer/highlight";
  import { EditorView, basicSetup } from "codemirror";
  import { onDestroy, onMount, untrack } from "svelte";
  import type { SourceForm } from "../wire/SourceForm";
  import type { SourcePlace } from "../wire/SourcePlace";
  import type { SourceView } from "../wire/SourceView";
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
    /** How many times it was read again from its files. */
    readings: number;
    /** One of its sources as it is now; `null` while there is none. */
    sourceView(form: SourceForm): Promise<SourceView | null>;
    /** The edition the window shows; `null` for everything. The source of an export is of that one. */
    readonly seen: string | null;
    /** Makes it what this source describes. */
    setSource(text: string): void;
    /** Where this editor says how to send what it holds back. */
    readonly unsent: Unsent;
  }

  interface Props {
    document: Sourced;
    /** Whether the source is Markdown, colored as such (a document's); else plain text. */
    markdown?: boolean;
    /** What the editor is called, for a screen reader. */
    title?: keyof Words;
    /** Which source. Another one is another editor. */
    form?: SourceForm;
    /** What the cursor of the pages is in: its text is marked and in view. */
    followed?: SourceThing | null;
    /** Grows each time the person asks to be shown the text of it ("Show in source"). */
    sought?: number;
    /** Called with what was clicked in the text. */
    ongo?: (thing: SourceThing) => void;
    /** Says which file what the cursor is in is kept in; `null` when there is one file. */
    onfile?: (file: string | null) => void;
  }
  let { document, markdown: isMarkdown = true, title = "source.title", form = "Decker", followed = null, sought = 0, ongo, onfile }: Props = $props();

  /** How long after the last key the text is sent, in milliseconds. */
  const PAUSE = 300;
  /** How long after a change on the pages the source of an export is written again: it is written whole. */
  const EXPORT_PAUSE = 500;

  /** Whether the text can be edited. */
  const editable = $derived(form === "Decker");

  /** The colors of the source: names of `theme.css`, so that they follow the dark theme. */
  const COLORS = HighlightStyle.define([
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
  /** Where everything is in the text. */
  let places: SourcePlace[] = [];
  /** The files the text is kept in, and where everything was when it was read. */
  let kept: Pick<SourceView, "files" | "places"> = { files: [], places: [] };
  /** Which reading of the file the text is of. */
  let read = 0;
  /** What was just clicked in the text: the pages go there, and the text stays where it is. */
  let went: SourceThing | null = null;

  /** Says which lines are marked, from one place to another. */
  const marked = StateEffect.define<{ from: number; to: number } | null>();
  /** The lines marked: those of what the cursor of the pages is in. */
  const marks = StateField.define<DecorationSet>({
    create: () => Decoration.none,
    update(before, change) {
      let now = before.map(change.changes);
      for (const effect of change.effects) {
        if (!effect.is(marked)) continue;
        const lines = [];
        if (effect.value) {
          const { doc } = change.state;
          const last = doc.lineAt(effect.value.to).number;
          for (let at = doc.lineAt(effect.value.from).number; at <= last; at++) {
            lines.push(Decoration.line({ class: "cm-followed" }).range(doc.line(at).from));
          }
        }
        now = Decoration.set(lines);
      }
      return now;
    },
    provide: (field) => EditorView.decorations.from(field),
  });

  /** The keys that would open a search bar of the editor's own under the text: the window has one, for all it shows. */
  const NO_SECOND_SEARCH = ["Mod-f", "F3", "Shift-F3", "Mod-g", "Shift-Mod-g", "Mod-Alt-g"].map((key) => ({ key, run: () => true }));

  /** The whole text, for the clipboard. */
  export function text(): string {
    return view?.state.doc.toString() ?? "";
  }

  /** Marks the text of what the cursor of the pages is in, and brings its start in view (`show`). */
  function mark(show: boolean): void {
    if (!view) return;
    onfile?.(fileOf(kept, followed));
    const place = placeOf(places, followed);
    const length = view.state.doc.length;
    const at = place && { from: Math.min(place.start, length), to: Math.min(place.end, length) };
    const effects: StateEffect<unknown>[] = [marked.of(at)];
    if (show && at) effects.push(EditorView.scrollIntoView(at.from, { y: "nearest", yMargin: 48 }));
    view.dispatch({ effects });
  }

  /** Goes on the pages to what is at the caret of this editor, after a click. */
  function go(): void {
    const at = view?.state.selection.main;
    if (!at?.empty || !ongo) return;
    const place = placeAt(places, at.head);
    if (!place) return;
    went = place;
    ongo(place);
  }

  /** Sends the text now, if some was typed since it was last sent. */
  function send(): void {
    if (waiting === undefined || !view) return;
    clearTimeout(waiting);
    waiting = undefined;
    document.setSource(view.state.doc.toString());
    document.unsent.noted();
  }

  /** Puts the text of the session in the editor, unless it is the same already. */
  async function fill(): Promise<void> {
    const found = await document.sourceView(form);
    if (!view || !found) return;
    kept = found;
    onfile?.(fileOf(kept, followed));
    const changes = difference(view.state.doc.toString(), found.text);
    // Never under the fingers: the places of a text being typed move with it instead.
    // Someone else's version is shown all the same: what is typed next would undo it.
    const isOthers = document.readings !== read;
    if (changes && editable && (waiting !== undefined || (view.hasFocus && !isOthers))) return;
    read = document.readings;
    if (changes) {
      filling = true;
      view.dispatch({ changes });
      filling = false;
    }
    places = found.places;
    // The same text read again leaves the person where they scrolled to.
    mark(Boolean(changes) && !view.hasFocus);
  }

  onMount(() => {
    view = new EditorView({
      parent: place,
      extensions: [
        Prec.highest(keymap.of(NO_SECOND_SEARCH)),
        basicSetup,
        syntaxHighlighting(COLORS),
        isMarkdown && editable ? markdown() : [],
        // The keyboard still goes in it, to select and to copy.
        editable ? [] : EditorState.readOnly.of(true),
        marks,
        EditorView.domEventHandlers({
          // The editor moves its caret first.
          mouseup: () => void setTimeout(go),
        }),
        EditorView.lineWrapping,
        EditorView.contentAttributes.of({ "aria-label": say(title) }),
        // Called after every change of the editor's state.
        EditorView.updateListener.of((update) => {
          if (update.docChanged && !filling) {
            const moved = (at: number, side: 1 | -1) => update.changes.mapPos(at, side);
            places = places.map((place) => ({ ...place, start: moved(place.start, -1), end: moved(place.end, 1) }));
            clearTimeout(waiting);
            waiting = setTimeout(send, PAUSE);
            // Known at once, so that "Save" is offered before the text is sent.
            document.modified = true;
            document.unsent.noted();
          }
          // The keyboard left: what was typed is sent, and the text is read again.
          if (update.focusChanged && !update.view.hasFocus) {
            send();
            void fill();
          }
        }),
      ],
    });
    // It opens at what the pages show.
    void fill().then(() => {
      const place = placeOf(places, followed);
      if (!view || !place) return;
      const at = Math.min(place.start, view.state.doc.length);
      view.dispatch({ selection: { anchor: at }, effects: EditorView.scrollIntoView(at, { y: "start", yMargin: 48 }) });
    });
    // A save asked while the text waits for a pause takes the text as it is.
    released = document.unsent.hold(send, () => waiting !== undefined);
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
    void document.seen;
    const timer = setTimeout(() => void fill(), editable ? 0 : EXPORT_PAUSE);
    return () => clearTimeout(timer);
  });

  /** What the text followed last. */
  let last: SourceThing | null = null;

  // The cursor of the pages moved: the text follows it, but for a move that came from the text.
  // What the pages show is said again when the cursor did not move (after a save, when a
  // dictionary comes): the text then stays where the person scrolled it.
  $effect(() => {
    const thing = followed;
    untrack(() => {
      mark(!sameThing(thing, last) && !sameThing(thing, went));
      last = thing;
      went = null;
    });
  });

  // "Show in source": the text is shown, also when it was marked already.
  $effect(() => {
    if (sought > 0) untrack(() => mark(true));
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
  .source :global(.cm-followed) {
    background: var(--accent-soft);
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
