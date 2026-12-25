<!--
  The menu of a word in a text of a presentation (right click in a text being typed, the menu
  key at the caret, or a right click on a misspelled word in the speaker notes). For a misspelled
  word it starts with up to six suggestions, then ignoring it in this presentation and adding
  it to the dictionary. In the text of an element it ends with the usual commands and the
  language of the selection.

  The suggestions are asked of the session when the menu opens, once, not while typing.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import type { CommandId, Registry } from "../../commands/registry";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { slidePlace } from "../../slides/spell.svelte";
  import type { SlideSite } from "../../wire/SlideSite";
  import type { Suggestion } from "../../wire/Suggestion";
  import { say } from "../../words/words";
  import ContextMenu, { type Line } from "../ContextMenu.svelte";
  import { spellLines } from "../spellLines";

  interface Props {
    presentation: OpenPresentation;
    commands: Registry;
    /** Which text the word is in, and where in it. */
    site: SlideSite;
    offset: number;
    /** Whether the usual commands (cut, copy, paste, language) follow: not in the notes field, which has its own. */
    usual: boolean;
    /** Commands added when the text is a cell's (rows, columns, merging); `|` draws a line. */
    cellItems?: readonly (CommandId | "|")[];
    /** Where the menu opens, in pixels from the top left of the window. */
    x: number;
    y: number;
    /** Called when the menu closes. */
    onclose: () => void;
  }
  let { presentation, commands, site: openedAt, offset: openedOffset, usual, cellItems = [], x, y, onclose }: Props = $props();

  // Where the word is, as it was when the menu opened: the menu closes before a line is
  // run, and its owner forgets the place then.
  const site = untrack(() => openedAt);
  const offset = untrack(() => openedOffset);

  /** The word under the menu and its suggestions; `null` when there is none or it is right. */
  let found: Suggestion | null = $state(null);
  /** Whether the session has answered: the menu shows once it has, so that it does not jump. */
  let ready = $state(false);

  // Asked once, when the menu opens. A reply that takes too long is not waited for.
  $effect(() => {
    const late = setTimeout(() => (ready = true), 600);
    void presentation.spell.suggest(slidePlace(site, offset)).then((answer) => {
      clearTimeout(late);
      if (answer?.misspelt) found = answer;
      ready = true;
    });
    return () => clearTimeout(late);
  });

  /** Says why something was refused. */
  function refuse(error: unknown): void {
    presentation.refused = String(error instanceof Error ? error.message : error);
  }

  /** The lines of the menu. */
  const lines = $derived.by((): Line[] => {
    const replace = (word: string) => presentation.spell.replace(slidePlace(site, offset), word);
    const list = spellLines({ spell: presentation.spell, found, replace, refuse, scope: "spell.ignorePresentation" });
    if (!usual) return list;
    const common = (id: "cut" | "copy" | "paste", rule: boolean): Line => {
      const command = commands.get(id);
      return { label: commands.name(id), name: id, rule, enabled: command.enabled?.() !== false, run: () => commands.choose(id) };
    };
    list.push(common("cut", list.length > 0), common("copy", false), common("paste", false));
    const language = commands.get("languageSelection");
    list.push({ label: commands.name("languageSelection"), name: "language", rule: true, run: language.run });
    list.push({ label: commands.name("showInSource"), name: "showInSource", rule: false, run: () => commands.choose("showInSource") });
    if (site.type === "Element" && site.value.part.type === "Cell") {
      cellItems.forEach((id, rank) => {
        if (id === "|") return;
        const command = commands.get(id);
        const rule = rank === 0 || cellItems[rank - 1] === "|";
        list.push({ label: commands.name(id), name: id, rule, enabled: command.enabled?.() !== false, run: () => commands.choose(id) });
      });
    }
    return list;
  });
</script>

{#if ready}
  <ContextMenu {lines} {x} {y} label={say("spell.menu")} {onclose} />
{/if}
