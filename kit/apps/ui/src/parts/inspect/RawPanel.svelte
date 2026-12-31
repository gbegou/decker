<!--
  The panel of a block of raw Typst: the Typst markup printed as it is, and what the
  LaTeX export writes in its place. A chart has its numbers in a table above.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import type { Diagnostic } from "../../wire/Diagnostic";
  import type { Raw } from "../../wire/Raw";
  import { say, told } from "../../words/words";
  import ChartTable from "../slides/ChartTable.svelte";

  interface Props {
    raw: Raw;
    /** What Typst says is wrong with it, said beside it and not only in the list of problems. */
    problems?: Diagnostic[];
    /** Called with the block as changed in a field. */
    onchange: (raw: Raw) => void;
    /** Undo and redo, for the cells of a chart. */
    onundo: () => void;
    onredo: () => void;
  }
  let { raw, problems = [], onchange, onundo, onredo }: Props = $props();
  const kept = keptFields();

  let field: HTMLTextAreaElement | undefined = $state();

  /** Gives the keyboard to the field of the Typst markup. */
  export function focus(): void {
    field?.focus();
  }
</script>

<h2>{say("inspector.raw")}</h2>
<ChartTable source={raw.typst} onchange={(typst) => onchange({ ...raw, typst })} {onundo} {onredo} />
<label>
  <span>{say("raw.typst")}</span>
  <textarea
    bind:this={field}
    class="code"
    rows="8"
    spellcheck="false"
    {@attach kept(() => raw.typst, (typst) => onchange({ ...raw, typst }))}
  ></textarea>
</label>
<label class="check" data-tip={say("raw.fromHere.help")}>
  <input
    type="checkbox"
    checked={raw.from_here}
    onchange={(event) => onchange({ ...raw, from_here: event.currentTarget.checked })}
  />
  <span>{say("raw.fromHere")}</span>
</label>
{#each problems as problem}
  <p class="problem" role="status" data-raw-problem>{told(problem.message)} {told(problem.hint ?? "")}</p>
{/each}
<label>
  <span>{say("raw.latex")}</span>
  <textarea
    class="code"
    rows="4"
    spellcheck="false"
    {@attach kept(() => raw.latex, (latex) => onchange({ ...raw, latex }))}
  ></textarea>
</label>

<style>
  .problem {
    margin: 0;
    color: var(--error);
    font-size: var(--text-small);
    overflow-wrap: anywhere;
  }
</style>
