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
  import type { Macros } from "../macros/macros.svelte";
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
    macros?: Macros;
    /** Opens the panel of properties with the keyboard in it. */
    onproperties?: () => void;
  }
  let { document, counts, zoom, onchoose, inspector = true, tracking = false, changes = 0, onreview, onproblems = null, onproperties, macros }: Props = $props();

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

  /** The language of the document. */
  let whole = $state("en");

  // Asked again a moment after the document changed.
  $effect(() => {
    void document.revision;
    const timer = setTimeout(() => {
      void document.spell.languages().then((used) => (whole = used.find((language) => language.document)?.tag ?? "en"));
    }, 250);
    return () => clearTimeout(timer);
  });

  const name = $derived(languageName(languageAt(document.shown?.style.language, document.shown?.language, whole)));
</script>

<StatusBar
  {properties}
  {review}
  {document}
  {onproblems}
  {macros}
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
