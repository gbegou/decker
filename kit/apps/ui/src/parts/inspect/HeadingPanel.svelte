<!--
  The panel of the heading the caret is in: whether it takes a number, whether the
  appendices start there.
-->
<script lang="ts">
  import type { Block } from "../../wire/Block";
  import type { Heading } from "../../wire/Heading";
  import { say } from "../../words/words";

  interface Props {
    heading: Heading;
    /** Changes the block: `change` gets a copy to modify. */
    onchange: (change: (copy: Block) => void) => void;
  }
  let { heading, onchange }: Props = $props();

  /** Changes a switch of the heading. */
  function set(field: "numbered" | "appendix", on: boolean): void {
    onchange((copy) => {
      if (copy.kind.type === "Heading") copy.kind.value[field] = on;
    });
  }
</script>

<h2>{say("inspector.heading")}</h2>
<label class="check">
  <input type="checkbox" checked={heading.numbered} onchange={(event) => set("numbered", event.currentTarget.checked)} />
  <span>{say("heading.numbered")}</span>
</label>
<label class="check">
  <input type="checkbox" checked={heading.appendix} onchange={(event) => set("appendix", event.currentTarget.checked)} />
  <span>{say("heading.appendix")}</span>
</label>
