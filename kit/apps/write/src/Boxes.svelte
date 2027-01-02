<!--
  What opens over the window of a document and closes again: the menu of a place on the pages,
  the list of languages, the box of the PDF export, the keyboard shortcuts, the commands.

  Each is open while the window's own state says so (`view`, and the two places); when one
  closes, the keyboard goes back to the pages (`onback`).
-->
<script lang="ts">
  import type { Registry } from "$ui/commands/registry";
  import { languageChange, languageSet, type LanguageTarget } from "$ui/document/languageChoice";
  import type { OpenDocument } from "$ui/document/open.svelte";
  import { documentPdf } from "$ui/document/pdfSubject";
  import { EVERYTHING } from "$ui/document/editions.svelte";
  import type { Macros } from "$ui/macros/macros.svelte";
  import { say } from "$ui/words/words";
  import EditionMenu from "$ui/parts/EditionMenu.svelte";
  import Help from "$ui/parts/Help.svelte";
  import LanguageMenu from "$ui/parts/LanguageMenu.svelte";
  import type { Menu } from "$ui/parts/Menus.svelte";
  import PageMenu from "$ui/parts/PageMenu.svelte";
  import Palette from "$ui/parts/Palette.svelte";
  import type { Place } from "$ui/commands/search";
  import PdfDialog from "$ui/parts/PdfDialog.svelte";
  import type { FileWork } from "$ui/session/fileWork.svelte";
  import type { Window } from "./commands";

  /** Where a menu opens, in pixels from the top left of the window. */
  interface Point {
    x: number;
    y: number;
  }
  interface Props {
    document: OpenDocument;
    commands: Registry;
    /** What the person set in the window: it says which boxes are open. */
    view: Window;
    menus: Menu[];
    /** The macros, which the palette runs too. */
    macros: Macros;
    /** The settings of the document, which the palette goes to. */
    settings: Place[];
    /** Writes the PDF. */
    work: FileWork;
    /** Where the menu of a place on the pages is open, `null` when it is closed. */
    pageMenu: Point | null;
    /** Where the list of languages opens when the status bar asked; `null`: near the top. */
    languagePlace: Point | null;
    /** Gives the keyboard back to the pages. */
    onback: () => void;
  }
  let { document, commands, view = $bindable(), menus, macros, settings, work, pageMenu = $bindable(), languagePlace = $bindable(), onback }: Props = $props();

  /** What choosing a language does for what the list was opened for: the selection or the paragraph. */
  function languagePicked(target: LanguageTarget): (tag: string | null) => void {
    return (tag) => {
      const change = languageChange(target, tag, document.shown?.selection);
      if (change === null) return;
      if ("input" in change) document.input(change.input);
      else document.run(change.command);
    };
  }
</script>

{#if pageMenu}
  <PageMenu
    {document}
    {commands}
    x={pageMenu.x}
    y={pageMenu.y}
    onclose={() => {
      pageMenu = null;
      onback();
    }}
  />
{/if}
{#if view.language}
  <LanguageMenu
    languages={() => document.spell.languages()}
    chosen={languageSet(view.language, document.shown?.style.language, document.shown?.language)}
    onpick={languagePicked(view.language)}
    x={languagePlace?.x ?? window.innerWidth / 2 - 100}
    y={languagePlace?.y ?? 120}
    onclose={() => {
      view.language = null;
      languagePlace = null;
      onback();
    }}
  />
{/if}
{#if view.editions}
  <EditionMenu
    find={() => document.editions()}
    chosen={document.edition.chosen ?? EVERYTHING}
    onchoose={(id) => document.edition.choose(id)}
    onnone={() => (document.told = say("edition.none"))}
    x={window.innerWidth / 2 - 100}
    y={120}
    onclose={() => {
      view.editions = false;
      onback();
    }}
  />
{/if}
{#if view.pdf}
  <PdfDialog
    subject={documentPdf(document)}
    onexport={(choices, _, keep) => {
      view.pdf = false;
      onback();
      void work.exportWith(`${choices.chapter ? document.partName : document.name}.pdf`, async (path) => {
        await keep();
        return (await document.exportPdf(path, choices)).map((one) => one.message);
      });
    }}
    oneach={(copies, choices, _, keep) => {
      view.pdf = false;
      onback();
      // Each has the values that are its own.
      const write = (path: string, edition: string) => document.exportPdf(path, { ...choices, edition: edition || null, values: null });
      void work.exportEach(`${choices.chapter ? document.partName : document.name}.pdf`, copies, write, keep);
    }}
    onclose={() => {
      view.pdf = false;
      onback();
    }}
  />
{/if}
{#if view.help}
  <Help
    {commands}
    {menus}
    onclose={() => {
      view.help = false;
      onback();
    }}
  />
{/if}
{#if view.palette}
  <Palette
    {commands}
    places={[...settings, ...macros.places()]}
    onclose={() => {
      view.palette = false;
      onback();
    }}
  />
{/if}
