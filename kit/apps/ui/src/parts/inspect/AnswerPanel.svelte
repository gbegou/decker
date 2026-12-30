<!--
  The panel of an answer space: what is drawn there, its size, and the points of the question.
-->
<script lang="ts">
  import { usualSize } from "../../document/insert";
  import { keptFields } from "../../document/kept.svelte";
  import type { AnswerForm } from "../../wire/AnswerForm";
  import type { AnswerSpace } from "../../wire/AnswerSpace";
  import type { Block } from "../../wire/Block";
  import { say } from "../../words/words";

  interface Props {
    answer: AnswerSpace;
    /** Changes the block: `change` gets a copy to modify. */
    onchange: (change: (copy: Block) => void) => void;
  }
  let { answer, onchange }: Props = $props();
  const kept = keptFields();
  const FORMS = ["Lines", "Blank", "Box", "Squares", "None"] as const satisfies readonly AnswerForm[];
  const inLines = $derived(answer.form === "Lines");

  /** Changes the space. */
  function change(changes: Partial<AnswerSpace>): void {
    onchange((copy) => {
      if (copy.kind.type === "Answer") Object.assign(copy.kind.value, changes);
    });
  }

  /** Changes the form. A height stays; one counted in lines is no height, and starts at the usual one. */
  function choose(form: AnswerForm): void {
    const keeps = !inLines && answer.form !== "None" && form !== "Lines" && form !== "None";
    change({ form, size: keeps ? answer.size : usualSize(form) });
  }

  /** The number typed in a field; `null` for none. A comma is a decimal point too. */
  function numberOf(typed: string): number | null {
    const number = Number.parseFloat(typed.replace(",", "."));
    return Number.isFinite(number) && number > 0 ? number : null;
  }

  /** Takes a size: whole lines, or centimeters. What is no size is not taken, and the field shows the size again. */
  function resize(typed: string): boolean | void {
    const size = numberOf(typed);
    if (size === null) return false;
    change({ size: Math.min(inLines ? Math.max(Math.round(size), 1) : size, 100) });
  }
</script>

<h2>{say("inspector.answer")}</h2>
<label>
  <span>{say("answer.form")}</span>
  <select data-field="answer-form" value={answer.form} onchange={(event) => choose(event.currentTarget.value as AnswerForm)}>
    {#each FORMS as form}<option value={form}>{say(`answer.${form}`)}</option>{/each}
  </select>
</label>
{#if answer.form !== "None"}
  <label>
    <span>{say(inLines ? "answer.lines" : "answer.height")}</span>
    <input data-field="answer-size" inputmode="decimal" autocomplete="off" {@attach kept(() => String(answer.size), resize)} />
  </label>
{/if}
<label>
  <span>{say("answer.points")}</span>
  <input
    data-field="answer-points"
    inputmode="decimal"
    autocomplete="off"
    {@attach kept(() => (answer.points === null ? "" : String(answer.points)), (typed) => change({ points: numberOf(typed) }))}
  />
</label>
