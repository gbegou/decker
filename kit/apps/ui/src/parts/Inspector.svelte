<!--
  The panel of what is selected: a formula in a line, an equation, a citation, a
  reference, a figure, the table the caret is in. It shows the fields of the thing and changes it as they are edited.

  Which panel shows is decided by the selection the session describes
  (`document.shown`): an atom of a text, or a block selected as a whole. For a block
  the panel asks the session for the block as it is now.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { keptFields, provideUnsent } from "../document/kept.svelte";
  import type { OpenDocument } from "../document/open.svelte";
  import { THEOREMS } from "../document/shapes";
  import { cellOf } from "../document/tables";
  import { FIELD_PATIENCE } from "../document/order";
  import { followCaption, showCaption, withChange } from "../document/pictureInfo";
  import type { Block } from "../wire/Block";
  import type { Column } from "../wire/Column";
  import type { Figure } from "../wire/Figure";
  import type { LabelHints } from "../wire/LabelHints";
  import type { PictureChange } from "../wire/PictureChange";
  import type { PictureInfo } from "../wire/PictureInfo";
  import { say } from "../words/words";
  import { hasPanel } from "../document/atoms";
  import { plainOf, textOf } from "../document/plain";
  import type { BibEntryRow } from "../wire/BibEntryRow";
  import AnswerPanel from "./inspect/AnswerPanel.svelte";
  import AtomPanel from "./inspect/AtomPanel.svelte";
  import FigurePanel from "./inspect/FigurePanel.svelte";
  import EquationNumber from "./inspect/EquationNumber.svelte";
  import Formula from "./inspect/Formula.svelte";
  import HeadingPanel from "./inspect/HeadingPanel.svelte";
  import ItemPanel from "./inspect/ItemPanel.svelte";
  import OnlyIn from "./inspect/OnlyIn.svelte";
  import LabelField from "./inspect/LabelField.svelte";
  import TablePanel from "./inspect/TablePanel.svelte";
  import RawPanel from "./inspect/RawPanel.svelte";
  import Spoken from "./inspect/Spoken.svelte";

  interface Props {
    document: OpenDocument;
    /** Called when the person is done in a field: the keyboard goes back to the pages. */
    onwent?: () => void;
    /** Opens a drawing of a figure on the canvas; without it, drawings have no button. */
    ondrawing?: (source: string) => void;
    /** Asks for a picture and makes it part of the document; gives its path. */
    onaddpicture?: () => Promise<string | null>;
  }
  let { document, onwent, ondrawing, onaddpicture }: Props = $props();
  provideUnsent(() => document.unsent);
  const kept = keptFields();

  const atom = $derived(document.shown?.atom ?? null);
  const selection = $derived(document.shown?.selection ?? null);
  /** The cell of a table the caret is in, if it is in one. */
  const cell = $derived(cellOf(selection));
  /** The kinds that carry the name of a person. */
  const NAMED: readonly string[] = ["theorem", "lemma", "proposition", "corollary"];
  /** Whether the caret is in the words of a theorem, which has a panel. */
  const inTheorem = $derived(document.shown?.shape?.type === "Theorem");
  /** Whether the caret is in a heading or a list item, which have panels. */
  const inTitleOrItem = $derived(document.shown?.shape?.type === "Heading" || document.shown?.shape?.type === "Item");
  /** The id of the block the panel is about: one selected as a whole, or the table or
      the figure the caret is in (in a cell, in a caption). Ordinary text has no panel:
      its block is not asked for at every letter typed. */
  const blockId = $derived(
    selection?.type === "Block"
      ? selection.value
      : selection?.type === "Text" && (selection.value.focus.part.type !== "Body" || inTheorem || inTitleOrItem)
        ? selection.value.focus.block
        : null,
  );

  /** The selected block, as the session last gave it. */
  let block: Block | null = $state(null);
  /** The labels decker would give it; `null` until they are known. */
  let hints: LabelHints | null = $state(null);
  // Asked again when another block is selected, after every change, and when a change is
  // refused: the fields then show again what there is.
  $effect(() => {
    void document.revision;
    void document.refused;
    const [asked, id] = [changes, blockId];
    if (id === null) [block, hints] = [null, null];
    else {
      void document.block(id).then((found) => {
        // An answer asked for before the last change made here shows the block as it
        // was before it: it is dropped, and the answer that follows the change is
        // awaited (see `changeBlock`). So is an answer about a block the caret left
        // meanwhile: the panel would go on showing it.
        if (asked === changes && id === blockId) block = found;
      });
      void document.labelHints(id).then((found) => {
        if (id === blockId) hints = found;
      });
    }
  });

  /** What is known of the pictures of the document, read while a figure is selected; `null` until then. */
  let pictures: PictureInfo[] | null = $state(null);
  /** The changes of them made in this panel, in order. */
  const pictureChanges: PictureChange[] = [];
  const inFigure = $derived((block as Block | null)?.kind.type === "Figure");
  $effect(() => {
    void document.revision;
    void document.refused;
    if (!inFigure) return;
    // The changes made here after this was asked are not in the answer: they are made on it.
    const asked = pictureChanges.length;
    void document.whole().then((whole) => {
      pictures = pictureChanges.slice(asked).reduce(withChange, whole?.meta.pictures ?? []);
    });
  });

  /** How many changes of a block were made in this panel. */
  let changes = 0;

  /** The field of the formula, to give it the keyboard. */
  let formula: Formula | undefined = $state();

  /** The field of the code of a block of code, to give it the keyboard. */
  let codeField: HTMLTextAreaElement | undefined = $state();
  /** The points of the exercise the caret is in, in the edition viewed, else in the one the document prints by itself. */
  const exercisePoints = $derived(document.shown?.exercise_points[document.edition.chosen ?? ""]);

  /** The panel of raw Typst, and that of a formula, a citation or an index mark in a line. */
  let rawPanel: RawPanel | undefined = $state();
  let atomPanel: AtomPanel | undefined = $state();

  /** Whether a panel with a field to give the keyboard to shows, and is about what is selected now. */
  const hasField = (): boolean =>
    Boolean(atomPanel || ((formula || codeField || rawPanel) && block !== null && block.id === blockId));

  /** Whether the keyboard is wanted in the panel as soon as its field is there. */
  let wanted = false;
  /** Called when the keyboard that was wanted is there. */
  let taken: () => void = () => {};

  /**
   * Gives the keyboard to the field of the formula, now or as soon as it shows (the
   * panel of something just inserted appears a moment after it is asked for). Resolves when
   * it has it, or after a moment without a field.
   */
  export function focusSoon(): Promise<void> {
    wanted = true;
    const there = new Promise<void>((resolve) => {
      taken = resolve;
      setTimeout(resolve, FIELD_PATIENCE);
    });
    if (hasField()) take();
    return there;
  }

  /** Gives the keyboard to the field of the editions, once it is drawn. */
  export async function focusOnly(): Promise<void> {
    await tick();
    const field = section?.querySelector<HTMLInputElement>("[data-field=only]");
    field?.focus();
    field?.select();
  }

  /** The panel's element, to give the keyboard to its first field. */
  let section: HTMLElement | undefined = $state();

  /** The label whose field is wanted: its block, and the rank of the panel of the figure it names. */
  let wantedLabel = $state<{ block: Block["id"]; panel: number | null } | null>(null);

  /** Gives the keyboard to the field of a label, once the panel shows its block. */
  export function focusLabel(id: Block["id"], panel: number | null): void {
    wantedLabel = { block: id, panel };
  }
  // The fields are there once the block is drawn; those of the panels of a figure come first or
  // last, but always in their order, each called so.
  $effect(() => {
    if (!wantedLabel || !section || block?.id !== wantedLabel.block) return;
    const fields = [...section.querySelectorAll<HTMLInputElement>("[data-field=label]")];
    const panels = fields.filter((field) => field.closest("[data-figure-panel]"));
    const field = wantedLabel.panel === null ? fields.find((one) => !panels.includes(one)) : panels[wantedLabel.panel];
    wantedLabel = null;
    field?.focus();
    field?.select();
  });

  function take(): void {
    wanted = false;
    formula?.focus();
    codeField?.focus();
    rawPanel?.focus();
    atomPanel?.focus();
    taken();
  }

  // Runs when the field of the formula appears.
  $effect(() => {
    if (hasField() && wanted) take();
  });

  /** What can complete the name being typed in a formula: the notations. */
  const names = (typed: string) => document.complete(typed, true);
  /** Reads a formula written in LaTeX. */
  const latex = async (source: string) => (await document.readLatex(source))?.source ?? null;

  /** Enter in any field of one line: it is done, and the keyboard goes back to the pages. */
  function doneOnEnter(event: KeyboardEvent): void {
    const field = event.target;
    if (event.key !== "Enter" || event.defaultPrevented || !(field instanceof HTMLInputElement) || field.type === "checkbox") return;
    event.preventDefault();
    // Leaving the field is what sends it.
    field.blur();
    onwent?.();
  }

  /** The formula, the citation in the line is done: the caret goes after it, and one types on. */
  function atomDone(): void {
    document.input({ type: "Key", value: { key: "Right", extend: false, word: false } });
    onwent?.();
  }

  /** Changes fields of the selected block: `change` gets a copy to modify. */
  function changeBlock(change: (copy: Block) => void): void {
    if (!block) return;
    // A deep copy: the block shown must not change before the session says so.
    const copy = structuredClone($state.snapshot(block)) as Block;
    change(copy);
    const before = block;
    // Shown at once, without waiting for the session to say so: a second change made
    // right after the first (two fields filled one after the other) must start from
    // the first, not from the block as it was.
    block = copy;
    changes += 1;
    if (JSON.stringify(copy.kind) !== JSON.stringify(before.kind)) {
      document.run({ type: "ChangeBlock", value: { block: copy.id, kind: copy.kind } });
    }
    if (JSON.stringify(copy.attrs) !== JSON.stringify(before.attrs)) {
      document.run({ type: "ChangeAttrs", value: { block: copy.id, attrs: copy.attrs } });
    }
  }

  /** Shows the block at once as the session will have it: the next change starts from it. */
  function shownNow(change: (copy: Block) => void): void {
    if (!block) return;
    const copy = structuredClone($state.snapshot(block)) as Block;
    change(copy);
    block = copy;
    changes += 1;
  }

  /** The same for a figure. */
  function figureNow(change: (figure: Figure) => void): void {
    shownNow((copy) => {
      if (copy.kind.type === "Figure") change(copy.kind.value);
    });
  }

  /** Changes a column of the table: it is sent whole, so the alignment chosen right after the width keeps the width. */
  function changeColumn(rank: number, change: Partial<Column>): void {
    let to: Column | undefined;
    shownNow((copy) => {
      if (copy.kind.type !== "Table") return;
      to = copy.kind.value.columns[rank];
      if (to) Object.assign(to, change);
    });
    if (block && to) document.run({ type: "SetColumn", value: { block: block.id, column: rank, to } });
  }

  /** Changes what is known of a picture: its caption, its credit. */
  function changeInfo(change: PictureChange): void {
    figureNow((figure) => followCaption(figure, pictures, change));
    pictures = withChange(pictures ?? [], change);
    pictureChanges.push(change);
    document.run({ type: "SetPictureInfo", value: change });
  }

  /** Shows the caption of a picture of the figure, or not. */
  function showCaptionOf(picture: number, shown: boolean): void {
    if (!block) return;
    const id = block.id;
    figureNow((figure) => showCaption(figure, pictures, picture, shown));
    document.run({ type: "ShowPictureCaption", value: { block: id, picture, shown } });
  }

  /** Changes the label of the block, or of a panel of a figure (`picture`, its rank). */
  function setLabel(label: string | null, picture: number | null = null): void {
    if (!block) return;
    // Shown at once, as in `changeBlock`, for a change made right after this one.
    const copy = structuredClone($state.snapshot(block)) as Block;
    const panel = copy.kind.type === "Figure" && picture !== null ? copy.kind.value.pictures[picture] : undefined;
    if (panel) panel.label = label;
    else copy.attrs.label = label;
    block = copy;
    changes += 1;
    // A refusal said before is over: the same one, said again, must be seen as new.
    document.refused = null;
    document.run({ type: "SetLabel", value: { block: copy.id, picture, label } });
  }
</script>

{#snippet labelField(of: Block)}
  <LabelField label={of.attrs.label} hint={hints?.block} onchange={(label) => setLabel(label)} />
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section class="pane inspector" aria-label={say("inspector.title")} bind:this={section} tabindex="-1" onkeydown={doneOnEnter}>
  {#if atom && hasPanel(atom)}
    <AtomPanel
      bind:this={atomPanel}
      {atom}
      onchange={(kind) => document.input({ type: "SetAtom", value: kind })}
      ondone={atomDone}
      {names}
      {latex}
      examples={(reference) => document.formSamples(reference)}
      library={{ summaries: (keys) => document.summaries(keys), draw: (symbols) => document.drawSymbols(symbols) }}
    />
  {:else if block?.kind.type === "Raw"}
    <RawPanel
      bind:this={rawPanel}
      raw={block.kind.value}
      problems={document.diagnostics.filter((problem) => problem.place.type === "Block" && problem.place.value === blockId)}
      onchange={(raw) =>
        changeBlock((copy) => {
          if (copy.kind.type === "Raw") copy.kind.value = raw;
        })}
      onundo={() => document.input({ type: "Undo" })}
      onredo={() => document.input({ type: "Redo" })}
    />
  {:else if block?.kind.type === "Equation"}
    {@const equation = block.kind.value}
    <h2>{say("inspector.equation")}</h2>
    <Formula
      bind:this={formula}
      source={equation.source}
      onchange={(source) =>
        changeBlock((copy) => {
          if (copy.kind.type === "Equation") copy.kind.value.source = source;
        })}
      {names}
      ondone={() => onwent?.()}
    />
    {@render labelField(block)}
    <EquationNumber {equation} onchange={changeBlock} />
    <Spoken
      alt={equation.alt}
      source={equation.source}
      spoken={(source) => document.sayFormula(source)}
      onchange={(alt) =>
        changeBlock((copy) => {
          if (copy.kind.type === "Equation") copy.kind.value.alt = alt;
        })}
    />
  {:else if block?.kind.type === "Table"}
    <TablePanel {document} {block} table={block.kind.value} {cell} onchange={changeBlock} oncolumn={changeColumn} {onwent}>
      {@render labelField(block)}
    </TablePanel>
  {:else if block?.kind.type === "Heading"}
    {@const chapter = block.id}
    <HeadingPanel
      heading={block.kind.value}
      onchange={changeBlock}
      fixed={document.chapter !== null}
      onkeep={(inFile) => document.keepChapters(inFile, [chapter])}
      onrename={(file) => document.run({ type: "RenameChapterFile", value: { chapter, file } })}
    />
    {@render labelField(block)}
  {:else if block?.kind.type === "ListItem"}
    <ItemPanel item={block.kind.value} onchange={changeBlock} />
  {:else if block?.kind.type === "Answer"}
    <AnswerPanel answer={block.kind.value} onchange={changeBlock} />
  {:else if block?.kind.type === "Code"}
    {@const code = block.kind.value}
    <h2>{say("inspector.code")}</h2>
    <label>
      <span>{say("code.language")}</span>
      <input
        placeholder={say("code.languageHint")}
        spellcheck="false"
        {@attach kept(() => code.language, (typed) =>
          changeBlock((copy) => {
            if (copy.kind.type === "Code") copy.kind.value.language = typed.trim();
          }),
        )}
      />
    </label>
    <!-- Before the code, which is long: with two panels open, what is under it is out of sight. -->
    <label>
      <span>{say("code.caption")}</span>
      {#if plainOf(code.caption) === null}
        <span class="empty">{say("code.captionOnPages")}</span>
      {:else}
        <input
          data-field="caption"
          {@attach kept(() => plainOf(code.caption) ?? "", (typed) =>
            changeBlock((copy) => {
              if (copy.kind.type === "Code") copy.kind.value.caption = textOf(typed.trim());
            }),
          )}
        />
      {/if}
    </label>
    {@render labelField(block)}
    <label>
      <span>{say("code.source")}</span>
      <!-- Tab in the code would leave the field; code is indented with spaces here. -->
      <textarea
        bind:this={codeField}
        class="code"
        rows="12"
        spellcheck="false"
        {@attach kept(() => code.source, (typed) =>
          changeBlock((copy) => {
            if (copy.kind.type === "Code") copy.kind.value.source = typed;
          }),
        )}
      ></textarea>
    </label>
  {:else if block?.kind.type === "Theorem"}
    {@const theorem = block.kind.value}
    {@const known = THEOREMS.find((kind) => kind === theorem.kind)}
    <h2>{known ? say(`shape.${known}`) : theorem.kind}</h2>
    <label>
      <span>{say("theorem.kind")}</span>
      <select
        value={theorem.kind}
        onchange={(event) => {
          changeBlock((copy) => {
            if (copy.kind.type !== "Theorem") return;
            copy.kind.value.kind = event.currentTarget.value;
            // A kind chosen here is one the document knows.
            copy.kind.value.undeclared = false;
          });
          onwent?.();
        }}
      >
        {#each THEOREMS as kind}
          <option value={kind}>{say(`shape.${kind}`)}</option>
        {/each}
        <!-- A kind of one's own, written in the source, is kept as it is. -->
        {#if !known}
          <option value={theorem.kind}>{theorem.kind}</option>
        {/if}
      </select>
    </label>
    <label>
      <span>{say("theorem.name")}</span>
      <input
        placeholder={NAMED.includes(theorem.kind) ? say("theorem.nameHint") : theorem.kind === "solution" ? say("theorem.solutionHint") : ""}
        {@attach kept(() => theorem.name, (typed) =>
          changeBlock((copy) => {
            if (copy.kind.type === "Theorem") copy.kind.value.name = typed.trim();
          }),
        )}
      />
    </label>
    {@render labelField(block)}
  {:else if block?.kind.type === "Figure"}
    <FigurePanel
      {block}
      figure={block.kind.value}
      onchange={changeBlock}
      {hints}
      onlabel={setLabel}
      {pictures}
      oninfo={changeInfo}
      oncaption={showCaptionOf}
      calls={document}
      {ondrawing}
      {onaddpicture}
    >
      {@render labelField(block)}
    </FigurePanel>
  {:else}
    <h2>{say("inspector.title")}</h2>
    <p class="empty">{say("inspector.empty")}</p>
  {/if}
  {#if exercisePoints !== undefined}
    <p class="empty" data-exercise-points>{say("answer.exercise", { count: exercisePoints })}</p>
  {/if}
  {#if document.shown && document.shown.selection.type !== "Nothing"}
    <OnlyIn {document} />
  {/if}
</section>

<style>
  .inspector {
    gap: 10px;
    padding: 0 12px 16px;
    overflow: auto;
  }
  .inspector :global(h2) {
    margin: 0;
    padding: 9px 0 1px;
  }
  .inspector > :global(h2:first-child) {
    /* As wide as the panel, so that nothing shows beside it. */
    margin: 0 -12px;
    padding-inline: 12px;
    position: sticky;
    top: 0;
    z-index: 1;
    background: var(--panel);
  }
  .inspector :global(label) {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .inspector :global(label.check) {
    flex-direction: row;
    align-items: center;
    gap: var(--space-3);
  }
  .inspector :global(label > span) {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .empty {
    margin: 0;
    color: var(--ink-soft);
  }
  .inspector :global(label.check > span) {
    color: var(--ink);
    font-size: inherit;
  }
  .inspector :global(textarea.code:not(.wraps)) {
    white-space: pre;
  }
</style>
