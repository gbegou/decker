<!--
  A field of one line of text that may be long (a title, an address, the institutions of an author): it
  goes on over a few lines, so that all of it can be read. It stays one line of text: Enter is done with
  it, as in a field of one line, and sends the form it is in.
-->
<script lang="ts">
  import type { HTMLTextareaAttributes } from "svelte/elements";

  interface Props extends HTMLTextareaAttributes {
    /** The text it holds: how many lines it takes at first follows it. */
    long: string;
  }
  let { long, ...rest }: Props = $props();

  /** About how many characters a line of a side panel holds. */
  const LINE = 34;
</script>

<textarea
  data-one-line
  rows={Math.min(4, Math.ceil((long.length + 1) / LINE))}
  {...rest}
  onkeydown={(event) => {
    if (event.key !== "Enter") return;
    event.preventDefault();
    const form = event.currentTarget.form;
    if (form) form.requestSubmit();
    else event.currentTarget.blur();
  }}
></textarea>

<style>
  textarea {
    resize: none;
    padding-block: 3px;
    line-height: 1.35;
    overflow-wrap: anywhere;
    /* Where the browser knows it, as high as the text while it is typed. */
    field-sizing: content;
  }
</style>
