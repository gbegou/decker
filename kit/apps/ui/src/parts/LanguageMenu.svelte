<!--
  The list of languages to choose from: the languages in use, "No proofing", "Same as
  around it", and the common ones. It is opened by the Format menu, the command palette and
  the status bar, in Write and in Stage; what choosing does is the caller's (`onpick`), as
  is where the languages in use come from (`languages`).
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { choices, type Choice } from "../document/languages";
  import type { LanguageUse } from "../wire/LanguageUse";
  import { say } from "../words/words";
  import ContextMenu, { type Line } from "./ContextMenu.svelte";

  interface Props {
    /** Asks which languages are in use, and which have a dictionary. */
    languages: () => Promise<LanguageUse[]>;
    /** The language set now for what the list is for, which is ticked; `null` when none is: it is the same as around it. */
    chosen: string | null;
    /** Called with the tag chosen; `null` clears the language ("same as around it"). */
    onpick: (tag: string | null) => void;
    /** Whether "Same as document" is offered: not for the language of the whole. */
    inherit?: boolean;
    /** Where the list opens, in pixels from the top left of the window. */
    x: number;
    y: number;
    /** Called when the list closes. */
    onclose: () => void;
  }
  let { languages, chosen, onpick, inherit = true, x, y, onclose }: Props = $props();

  /** What the list is for, as it was when it opened: closing the list resets the window's own. */
  const pick = untrack(() => onpick);
  const now = untrack(() => chosen);

  /** What the choices are, once the session has said which languages are in use. */
  let list = $state<Choice[] | null>(null);

  // Asked once, when the list opens.
  $effect(() => {
    void languages().then((used) => (list = choices(used).filter((choice) => inherit || choice.tag !== null)));
  });

  const lines = $derived(
    (list ?? []).map(
      (choice): Line => ({
        label: choice.label,
        note: choice.note,
        rule: choice.common || choice.tag === "zxx",
        ticked: choice.tag === now,
        name: choice.tag ?? "same",
        run: () => pick(choice.tag),
      }),
    ),
  );
</script>

{#if list}
  <ContextMenu {lines} {x} {y} label={say("language.title")} {onclose} />
{/if}
