<!--
  The status bar of a text document: the usual bar, with the language at the caret, the
  spelling switch, and the notice of a language that has no dictionary.

  What the language at the caret is takes three answers (the words', the paragraph's, the
  document's). They are asked a moment after the caret stopped, not at each key.
-->
<script lang="ts">
  import { languageAt } from "../document/languageChoice";
  import { languageName } from "../document/languages";
  import type { OpenDocument } from "../document/open.svelte";
  import StatusBar from "./StatusBar.svelte";
  import { propertiesOf } from "../document/properties";
  import { say } from "../words/words";

  interface Props {
    document: OpenDocument;
    counts: { name: string; text: string }[];
    zoom: number;
    /** Called when the language is clicked: where to open the list, in pixels. */
    onchoose: (x: number, y: number) => void;
    /** Whether the panel of properties shows: the status bar offers it only when it does not. */
    inspector?: boolean;
    /** Whether the document records edits as tracked changes, and how many it has. */
    tracking?: boolean;
    changes?: number;
    /** Opens the list of the changes. */
    onreview?: () => void;
    /** Opens the problems; `null` while they show. */
    onproblems?: (() => void) | null;
    /** Opens the panel of properties with the keyboard in it. */
    onproperties?: () => void;
  }
  let { document, counts, zoom, onchoose, inspector = true, tracking = false, changes = 0, onreview, onproblems = null, onproperties }: Props = $props();

  /** What the caret is in that has properties, offered while the panel is closed. */
  const properties = $derived.by(() => {
    const name = inspector || !onproperties ? null : propertiesOf(document.shown);
    if (!name || !onproperties) return null;
    const text = name === "inspector.title" ? say("properties.any") : say("properties.of", { what: say(name) });
    return { text, help: say("properties.chip"), open: onproperties };
  });

  /** What is said of tracked changes: that they are recorded, and how many wait for a decision. */
  const review = $derived.by(() => {
    if (!onreview || (!tracking && changes === 0)) return null;
    const text = !tracking ? say("status.changes", { count: changes }) : changes === 0 ? say("status.tracking") : say("status.trackingCount", { count: changes });
    return { text, help: say("status.changes.help"), open: onreview };
  });

  /** The language of the paragraph the caret is in, `null` when it has none of its own. */
  let paragraph: string | null = $state(null);
  /** The language of the document. */
  let whole = $state("en");

  // Asked again a moment after the caret or the text changed.
  $effect(() => {
    void document.revision;
    const selection = document.shown?.selection;
    const block = selection?.type === "Text" ? selection.value.focus.block : selection?.type === "Block" ? selection.value : null;
    const timer = setTimeout(() => {
      void Promise.all([block === null ? null : document.block(block), document.spell.languages()]).then(([found, used]) => {
        paragraph = found?.attrs.language ?? null;
        whole = used.find((language) => language.document)?.tag ?? "en";
      });
    }, 250);
    return () => clearTimeout(timer);
  });

  const name = $derived(languageName(languageAt(document.shown?.style.language, paragraph, whole)));
</script>

<StatusBar
  {properties}
  {review}
  {document}
  {onproblems}
  numbers={document.oldNumbers ? () => document.updateNumbers() : null}
  {counts}
  {zoom}
  language={{
    name,
    choose: (button) => {
      const box = button.getBoundingClientRect();
      onchoose(box.left, box.top);
    },
    spelling: document.spell.on,
    toggle: () => document.spell.setOn(!document.spell.on),
    missing: document.spell.noDictionary.map((tag) => ({ tag, name: languageName(tag) })),
    folder: document.spell.folder,
    dismiss: (tag) => document.spell.dismiss(tag),
    notice: document.spell.notice,
  }}
/>
