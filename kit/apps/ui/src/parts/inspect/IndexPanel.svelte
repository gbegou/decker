<!--
  The panel of an index mark: the entry the page of the mark is listed under, with
  its sub-entries after a `!`.
-->
<script lang="ts">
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

  let field: HTMLInputElement | undefined = $state();

  /** Gives the keyboard to the field of the entry, its words selected to type over. */
  export function focus(): void {
    field?.focus();
    field?.select();
  }

  /** Sends the entry typed; an empty field keeps the entry as it was. */
  function send(typed: string): void {
    const changed = entryOf(typed);
    if (changed.length > 0 && entryText(changed) !== entryText(entry)) onchange(changed);
  }

  function keyDown(event: KeyboardEvent & { currentTarget: HTMLInputElement }): void {
    if (event.key !== "Enter") return;
    event.preventDefault();
    send(event.currentTarget.value);
    ondone();
  }
</script>

<h2>{say("inspector.index")}</h2>
<label>
  <span>{say("index.entry")}</span>
  <input
    bind:this={field}
    value={entryText(entry)}
    placeholder={say("index.entryHint")}
    onkeydown={keyDown}
    onchange={(event) => send(event.currentTarget.value)}
  />
</label>
