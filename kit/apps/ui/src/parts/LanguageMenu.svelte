<!--
  The list of languages to choose from, for the selected words or for the paragraph: the
  languages the document uses, "No proofing", "Same as document", and the common ones.
  It is opened by the Format menu, the command palette and the status bar.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { languageChange, type LanguageTarget } from "../document/languageChoice";
  import { choices, type Choice } from "../document/languages";
  import type { OpenDocument } from "../document/open.svelte";
  import { say } from "../words/words";
  import ContextMenu, { type Line } from "./ContextMenu.svelte";

  interface Props {
    document: OpenDocument;
    /** What the language is for. */
    target: LanguageTarget;
    /** Where the list opens, in pixels from the top left of the window. */
    x: number;
    y: number;
    /** Called when the list closes. */
    onclose: () => void;
  }
  let { document, target, x, y, onclose }: Props = $props();

  /** What the list is for, as it was when it opened: closing the list resets the window's own. */
  const chosenFor = untrack(() => target);

  /** What the choices are, once the session has said which languages the document uses. */
  let list = $state<Choice[] | null>(null);

  // Asked once, when the list opens.
  $effect(() => {
    void document.spell.languages().then((used) => (list = choices(used)));
  });

  /** Sets the language, for the selection or the paragraph. */
  function choose(tag: string | null): void {
    const change = languageChange(chosenFor, tag, document.shown?.selection);
    if (change === null) return;
    if ("input" in change) document.input(change.input);
    else document.run(change.command);
  }

  const lines = $derived(
    (list ?? []).map(
      (choice): Line => ({
        label: choice.label,
        note: choice.note,
        rule: choice.common || choice.tag === "zxx",
        name: choice.tag ?? "same",
        run: () => choose(choice.tag),
      }),
    ),
  );
</script>

{#if list}
  <ContextMenu {lines} {x} {y} label={say("language.title")} {onclose} />
{/if}
