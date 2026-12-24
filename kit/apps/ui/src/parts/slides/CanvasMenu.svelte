<!--
  The menu of the right button on the canvas: the commands for what is selected (cut,
  order, group, lock), or for the slide when nothing is. The commands are the app's, with
  their shortcuts shown, so that the menu teaches them.
-->
<script lang="ts">
  import type { CommandId, Registry } from "../../commands/registry";
  import { onMac, shownShortcut } from "../../commands/shortcut";
  import { say } from "../../words/words";
  import ContextMenu, { type Line } from "../ContextMenu.svelte";

  interface Props {
    commands: Registry;
    /** The commands, in order; `|` draws a line before the next. */
    items: readonly (CommandId | "|")[];
    /** Where it opens, in pixels from the top left of the window. */
    x: number;
    y: number;
    /** Called when the menu closes. */
    onclose: () => void;
  }
  let { commands, items, x, y, onclose }: Props = $props();

  const lines = $derived(
    items.flatMap((id, rank): Line[] => {
      if (id === "|") return [];
      const command = commands.get(id);
      const note = command.shortcut ? shownShortcut(command.shortcut, onMac()) : undefined;
      const [enabled, ticked] = [command.enabled?.() !== false, command.active?.() ?? false];
      return [{ label: commands.name(id), name: id, note, enabled, ticked, rule: items[rank - 1] === "|", run: () => commands.choose(id) }];
    }),
  );
</script>

<ContextMenu {lines} {x} {y} label={say("canvas.menu")} {onclose} />
