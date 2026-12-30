<!--
  The Source panel (View, Source): what decker keeps, and what it would export.

  At its top a switch chooses the text: that of the file, which can be edited, or the Typst
  or the LaTeX an export writes, which are read and copied. A presentation has no LaTeX. A Typst
  project has its own source only, and no switch.
-->
<script lang="ts">
  import type { ComponentProps } from "svelte";
  import { EVERYTHING, editionName, isChoice } from "../document/editions.svelte";
  import type { Edition } from "../wire/Edition";
  import type { ExportFormat } from "../wire/ExportFormat";
  import type { SourceForm } from "../wire/SourceForm";
  import type { Words } from "../words/en";
  import { say } from "../words/words";
  import Source from "./Source.svelte";

  type EditorProps = ComponentProps<typeof Source>;
  interface Props extends Omit<EditorProps, "document" | "form"> {
    document: EditorProps["document"] & {
      /** Puts a text on the clipboard. */
      copyText(text: string): Promise<void>;
      /** The editions it can be made in; empty without a choice. */
      editions(format: ExportFormat): Promise<Edition[]>;
    };
    /** Whether the texts of the exports can be shown too. */
    forms?: boolean;
    /** Whether LaTeX is one of them: a presentation is not exported to it. */
    latex?: boolean;
  }
  let { document, forms = true, latex = true, ...rest }: Props = $props();

  /** The texts there are, with their names. */
  const FORMS: [SourceForm, keyof Words][] = [["Decker", "source.file"], ["Typst", "source.typst"], ["Latex", "source.latex"]];

  let form: SourceForm = $state("Decker");
  let editor: Source | undefined = $state();
  /** The file that what the cursor is in is kept in; `null` when there is one file. */
  let file: string | null = $state(null);

  let editions = $state.raw<Edition[]>([]);
  $effect(() => {
    void document.revision;
    void document.editions("TypstProject").then((found) => (editions = found));
  });
  /** The edition the text is of: that of the pages for an export, and all of them for the file. */
  const shown = $derived(form === "Decker" ? undefined : editions.find((one) => one.id === (document.seen ?? EVERYTHING)));
  /** The words for it; none when there is one edition only. */
  const edition = $derived(!isChoice(editions) ? null : shown ? say("source.edition", { name: editionName(shown, !latex) }) : say("source.whole"));
</script>

<div class="panel">
  {#if forms}
    <div class="head">
      <div class="segments" role="group" aria-label={say("source.form")}>
        {#each FORMS.filter(([one]) => latex || one !== "Latex") as [one, name] (one)}
          <button type="button" aria-pressed={form === one} onclick={() => (form = one)}>{say(name)}</button>
        {/each}
      </div>
      <button type="button" onclick={() => editor && void document.copyText(editor.text())}>{say("source.copy")}</button>
    </div>
    {#if form !== "Decker"}
      <p>{say("source.readOnly")}</p>
    {/if}
    {#if edition !== null}
      <p data-source-edition>{edition}</p>
    {/if}
    {#if file !== null}
      <p data-source-file>{say("source.keptIn", { file })}</p>
    {/if}
  {/if}
  <div class="text">
    <!-- An editor for each: what is typed in one is sent when it goes. -->
    {#key form}
      <Source bind:this={editor} {document} {form} {...rest} onfile={(name) => (file = name)} />
    {/key}
  </div>
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--panel);
  }
  .head {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 10px;
  }
  p {
    flex: none;
    margin: 0;
    padding: 0 12px 8px;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .text {
    flex: 1;
    min-height: 0;
  }
</style>
