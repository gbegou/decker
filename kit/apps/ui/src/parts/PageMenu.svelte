<!--
  The menu of a place on the pages (right click, or the menu key at the caret). For a
  misspelled word it starts with up to six suggestions, then ignoring it and adding it to the
  dictionary; for any place it ends with the usual commands.

  The suggestions are asked of the session when the menu opens, once, not while typing.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import type { Registry } from "../commands/registry";
  import type { OpenDocument } from "../document/open.svelte";
  import { documentPlace } from "../document/spell.svelte";
  import type { Position } from "../wire/Position";
  import type { Suggestion } from "../wire/Suggestion";
  import { say } from "../words/words";
  import ContextMenu, { type Line } from "./ContextMenu.svelte";
  import { spellLines } from "./spellLines";

  interface Props {
    document: OpenDocument;
    commands: Registry;
    /** Where the menu opens, in pixels from the top left of the window. */
    x: number;
    y: number;
    /** Called when the menu closes. */
    onclose: () => void;
  }
  let { document, commands, x, y, onclose }: Props = $props();

  /** The word under the menu and its suggestions; `null` when there is none or it is right. */
  let found: Suggestion | null = $state(null);
  /** Whether the session has answered: the menu shows once it has, so that it does not jump. */
  let ready = $state(false);
  /** Where the word starts: what the replacement is asked at. */
  let start = $state<Position | null>(null);

  // Asked once, when the menu opens.
  $effect(() => {
    const selection = untrack(() => document.shown?.selection);
    if (selection?.type !== "Text") {
      ready = true;
      return;
    }
    const caret = selection.value.focus;
    // A reply that takes too long is not waited for: the menu shows without suggestions.
    const late = setTimeout(() => (ready = true), 600);
    void document.spell.suggest(documentPlace(caret)).then((answer) => {
      clearTimeout(late);
      if (answer?.misspelt) {
        found = answer;
        start = { block: caret.block, part: caret.part, offset: answer.start };
      }
      ready = true;
    });
    return () => clearTimeout(late);
  });

  /** Says why something was refused. */
  function refuse(error: unknown): void {
    document.refused = String(error instanceof Error ? error.message : error);
  }

  /** The lines of the menu. */
  const lines = $derived.by((): Line[] => {
    const list: Line[] = [];
    const at = start;
    if (at) {
      const replace = (word: string) => document.spell.replace(documentPlace(at), word);
      list.push(...spellLines({ spell: document.spell, found, replace, refuse, scope: "spell.ignoreDocument" }));
    }
    const usual = (id: "cut" | "copy" | "paste", rule: boolean): Line => {
      const command = commands.get(id);
      return { label: commands.name(id), name: id, rule, enabled: command.enabled?.() !== false, run: () => commands.choose(id) };
    };
    list.push(usual("cut", list.length > 0), usual("copy", false), usual("paste", false));
    const language = commands.get("languageSelection");
    list.push({ label: commands.name("languageSelection"), name: "language", rule: true, run: language.run });
    list.push({ label: commands.name("showInSource"), name: "showInSource", rule: false, run: () => commands.choose("showInSource") });
    return list;
  });
</script>

{#if ready}
  <ContextMenu {lines} {x} {y} label={say("spell.menu")} {onclose} />
{/if}
