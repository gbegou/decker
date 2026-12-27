<!--
  The panel of an index mark: the entry the page of the mark is listed under, with
  its sub-entries after a `!`.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import { entryOf, entryText } from "../../document/insert";
  import { say } from "../../words/words";

  interface Props {
    /** The entry, from the main heading to its sub-entries. */
    entry: string[];
    /** Called with the entry as typed. */
    onchange: (entry: string[]) => void;
    /** Called when the person is done (Enter). */
    ondone: () => void;
  }
  let { entry, onchange, ondone }: Props = $props();
  const kept = keptFields();

  let field: HTMLInputElement | undefined = $state();

  /** Gives the keyboard to the field of the entry, its words selected to type over. */
  export function focus(): void {
    field?.focus();
    field?.select();
  }

  /** Sends the entry typed; an empty field keeps the entry as it was. */
  function send(typed: string): boolean {
    const changed = entryOf(typed);
    if (changed.length > 0) onchange(changed);
    return changed.length > 0;
  }

  function keyDown(event: KeyboardEvent & { currentTarget: HTMLInputElement }): void {
    if (event.key !== "Enter") return;
    event.preventDefault();
    // Leaving the field is what sends it.
    event.currentTarget.blur();
    ondone();
  }
</script>

<h2>{say("inspector.index")}</h2>
<label>
  <span>{say("index.entry")}</span>
  <input
    bind:this={field}
    placeholder={say("index.entryHint")}
    onkeydown={keyDown}
    {@attach kept(() => entryText(entry), send)}
  />
</label>
