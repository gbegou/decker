<!--
  The field of what a displayed formula says, for people who listen to the PDF. While it is
  empty it shows, in gray, the words decker makes from the formula: they do most of the time,
  and whoever wants others sees what they replace.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import { say } from "../../words/words";

  interface Props {
    /** The words of the document; empty for those decker makes. */
    alt: string;
    /** The formula. */
    source: string;
    /** Asks for the words decker makes; `null` for a formula that is not understood. */
    spoken: (source: string) => Promise<string | null>;
    /** Called with the words typed. */
    onchange: (alt: string) => void;
  }
  let { alt, source, spoken, onchange }: Props = $props();
  const kept = keptFields();

  /** The words decker makes, once known. */
  let made = $state("");

  // The answers can come out of order: only that about the last formula counts.
  let asked = 0;
  $effect(() => {
    const question = (asked += 1);
    void spoken(source).then((words) => {
      if (question === asked) made = words ?? "";
    });
  });
</script>

<label>
  <span>{say("figure.alt")}</span>
  <textarea
    rows="3"
    data-spoken
    placeholder={made || say("equation.altHint")}
    {@attach kept(() => alt, (typed) => onchange(typed.trim()))}
  ></textarea>
</label>

<style>
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  span {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
</style>
