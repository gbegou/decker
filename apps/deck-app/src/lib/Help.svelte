<script lang="ts">
  let { onclose }: { onclose: () => void } = $props();
  const sections: [string, [string, string][]][] = [
    ["Deck", [
      ["File menu", "Everything about the deck as a file: new, open, save, insert slides from another deck, export"],
      ["New · Open file… · Open .deck folder… (Ctrl+N · Ctrl+O)", "Start a deck; import a PowerPoint file or open a single-file deck (.deckz); open a deck folder"],
      ["New document · Open document…", "Start or open a written document (a report, an article): the editor of its pages takes the place of the slides"],
      ["Save · Save as… (Ctrl+S · Ctrl+Shift+S)", "Write the deck folder (deck.json + assets/), or a single .deckz file when saved under that extension"],
      ["Export PowerPoint… · Export PDF…", "PowerPoint file; PDF with bookmarks for sections and slides"],
    ]],
    ["Slides", [
      ["Click a thumbnail", "Go to that slide"],
      ["Right-click between or below thumbnails", "New slide, new plan slide, new section or new subsection there (a section starts with a new slide)"],
      ["Ctrl+click · Shift+click a thumbnail", "Pick several slides; right-click one of them to give them all a layout"],
      ["Right-click a thumbnail", "Layout of the slide (or of the picked slides); new slide or plan slide after, duplicate, delete, start or remove a section or subsection"],
      ["Drag a thumbnail · Ctrl+Up / Ctrl+Down", "Reorder slides; sections travel with their first slide"],
      ["Page Up / Page Down", "Previous or next slide"],
      ["File ▸ Insert slides from deck…", "Copy slides from another deck, with their images, layouts and themes"],
      ["Section headers", "Click a header to rename it, clear the name to remove it; start one from the thumbnail menus"],
      ["★ next to a slide number", "The slide has animation"],
    ]],
    ["Elements", [
      ["Right-click an element", "Cut, copy, paste, duplicate, delete, order, group, rename, appear or disappear on the next click"],
      ["Ctrl+D · T · R", "Duplicate the selection; add a text box; add a rectangle"],
      ["Click · Shift+click", "Select; add to the selection; drag to move; corner or side handles to resize (Shift: keep proportions); Delete to remove"],
      ["Handles of a multi-selection's dashed box", "Resize all the selected elements together"],
      ["File ▸ Export Typst…", "The deck as a Typst project: a folder with main.typ (one page per slide), images, fonts, notations"],
      ["Manage notations… (Slide tab)", "Create and edit notations, acronyms, abbreviations and styles (Typst and LaTeX, per language), their groups and languages; search, insert, export"],
      ["LaTeX · Export… (notation manager)", "Import a LaTeX preamble's commands, nomenclature and acronyms; export the notations as LaTeX (nomencl and acro, or glossaries), Typst or the notation file"],
      ["Notations (Slide tab)", "Import a notation file (.toml); click an entry to insert it: a notation as $name$, an acronym as @name; language, tags, + Nomenclature, + Acronyms"],
      ["Typst (Slide tab)", "Notations every formula starts with; import a .typ module of yours; import a .bib bibliography, its citation style, + References"],
      ["Edit bibliography… (Slide tab, Typst)", "The .bib file's entries: search, add, edit by type, paste BibTeX, automatic keys, cite, delete; written to the file at once"],
      ["@key in a text", "Cites the bibliography's entry key (numbered in order of first citation across the deck)"],
      ["Shrink text on overflow (side panel)", "Text too tall for its box is drawn smaller until it fits; its sizes stay as set"],
      ["Drag on the empty slide", "A rubber band: selects every element it touches"],
      ["Round handle above the selection", "Rotates the element (Shift: steps of 15°; it catches at 0, 90, 180, 270); double-click to reset. At a later click it makes a rotation step"],
      ["Drag", "Moves the whole selection; edges and centers snap to the slide and to other elements, with a guide line (hold Alt to move freely)"],
      ["Arrange bar", "Align to the selection (or to the slide for one element), distribute with equal gaps, mirror, bring forward or send back, stroke color and width"],
      ["Group · Ungroup (Ctrl+G · Ctrl+Shift+G)", "Several elements become one, moved, resized and animated together"],
      ["Table", "A table with a header row; double-click a cell to type in it (Tab: next cell); rows, columns, widths and fills in the panel, the rules in the arrange bar"],
      ["Shape", "A rectangle, an ellipse, a line or an arrow in the theme's accent color; the style bar sets fill and outline; Mirror in the arrange bar turns a line or an arrow around"],
      ["Shape ▸ Freehand · Bézier path", "Drag to draw freehand; or click corners and drag curves; end on the first point to close it into a shape (Enter: leave it open)"],
      ["Double-click a path", "Edit its points: drag points and handles (Alt: break a smooth point), double-click a point for corner / curve, Delete removes it, Escape ends"],
      ["Text · Figure", "A text box; a Typst figure (CeTZ plots and drawings) edited as source"],
      ["Ctrl+Z · Ctrl+Y (or Ctrl+Shift+Z)", "Undo and redo any edit of the deck; a run of typing in one box is one step"],
      ["Ctrl+C · Ctrl+X · Ctrl+V", "Copy or cut the selected elements; paste them (also into another deck or slide, images shared within a deck, copied across decks), a clipboard image, or text into the box being edited"],
      ["Drop a file · Video…", "Drop image, video or GIF files on the canvas where they should go, or pick a clip"],
      ["Playback (panel)", "A video or GIF plays when it appears or on its play button, looping or once; sound off by default"],
      ["Double-click a text", "Edit in place: type, Backspace/Delete, arrows, Home/End, Shift+arrows to select, Ctrl+A"],
      ["Ctrl+Left/Right · Ctrl+Home/End · Ctrl+Backspace/Delete (editing)", "By word: move (Shift selects); to the start or end of the text; delete the word before or after"],
      ["Mouse in a text being edited", "Click places the caret, drag selects, double-click selects a word, triple-click a paragraph"],
      ["Enter · Escape (or a click outside)", "New paragraph · finish editing"],
      ["Alt+=", "Inline formula: types $$ with the caret inside (while editing text)"],
      ["Ctrl+B · Ctrl+I", "Bold · italic (selection, or the whole box when not editing)"],
      ["Style bar", "Size, color, font, alignment of the paragraphs, bullets; vertical alignment (top, middle, bottom), fill and outline of boxes and shapes; plan colors"],
      ["Image panel", "Crop to a shape; percentage cut from each edge"],
      ["Animations tab", "The timeline: one row per click; drag an entry to another click, or between two for a click of its own. Then the selected element's steps: appear or disappear on click, move steps (drag the element while viewing the step), rotation, fill, text color (+ Text color), timing"],
      ["Element tab ▸ name", "A name for the selected element, shown in the timeline and kept in PowerPoint"],
      ["The panel buttons · Notes", "Collapse the side panel or the slides (drag the slides' edge to resize them); fold the notes under the slide: more room for the slide"],
      ["Element · Slide · Animations (side panel)", "The selection's settings; the slide's (section, layout, theme, fonts and colors, macros); the timeline"],
      ["Fit · 100% · − + (status bar) · Ctrl+0 · Ctrl+- · Ctrl++", "Zoom: fit the slide in the window, actual size, out, in"],
      ["All · the arrows under the slide", "Every element shown, for editing (the default) · the slide at each click"],
      ["on click · with previous · after previous (timeline)", "When an effect starts: a click of its own, with the effect before it, or when that one has ended; the first effect of a slide can start with the slide"],
      ["Arrows · Shift+arrows · Ctrl+A · Tab · Escape", "Move the selection by 1 or 10 points; select everything; next element; deselect"],
      ["● after File", "Unsaved changes: New, Open and closing the window ask whether to save"],
    ]],
    ["Layouts", [
      ["Slides | Design (header)", "The design view, like PowerPoint's slide master: themes and their layouts on the left, edited on the canvas; right-click for new layouts and themes, rename (or double-click), save, load, delete"],
      ["Layout selector (Slide tab) · Layout ▸ (thumbnail menu)", "The slide's layout, grouped by theme; ◆ the theme itself, used as a layout"],
      ["theme · ↺ · ⇪ (placeholder style)", "The value comes from the theme; set by the layout: back to the theme's, or make it the theme's"],
      ["Reset to theme · hide the theme's elements", "Drop all of a layout's overrides; leave out the theme's logo, footer…"],
      ["Select a placeholder", "Its default text style in the panel: size, bold, color, font, alignment, bullets, vertical alignment, and a prefix drawn before the slide's text ({{ }} allowed)"],
      ["Double-click a placeholder (design view)", "Rename it in place; slides that fill it follow"],
      ["Click a variable (design view panel)", "Insert it into the prefix or the text being edited; otherwise copy it"],
      ["Placeholder (design view)", "A title, subtitle or body slot of the layout or theme; slides using it get a box for it"],
      ["Double-click to add… (empty placeholder)", "A prompt shown only in the editor; double-click the box and type"],
      ["{{section}} {{subsection}} {{slide}} {{slides}} {{title}} {{deck}} {{date}}", "Variables in layout texts, filled per slide"],
      ["Fonts and colors (panel)", "Default font, size, text color, accent and palette of the slide's theme, of the theme or of the layout under edit; fonts/ in the deck adds fonts"],
    ]],
    ["Macros", [
      ["Macros (panel) · Run script…", "Python scripts in the deck's scripts/ folder, or any .py file, run against the open deck with the decker package; the result is one undo step"],
    ]],
    ["Presenting", [
      ["P (presenter window) · Pointer button", "Mirror the mouse over the current slide as a red dot on the audience window"],
      ["D · C (presenter window) · Pen button", "Draw on the current slide, shown to the audience; C or leaving the slide erases it"],
      ["Present ▾ · Shift+F5 · F5 · Esc", "From this slide · from the first: fullscreen on the projector, presenter view on the laptop · end"],
      ["Right / Down / Space / Enter / click · Left / Up / Backspace", "Next · previous step or slide"],
      ["Home · End", "First · last slide"],
      ["B · W", "Black · white screen (write on the whiteboard)"],
    ]],
    ["Everywhere", [
      ["F1 · ?", "This help"],
    ]],
  ];
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<div class="modal" onclick={onclose}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div class="dialog" onclick={(e) => e.stopPropagation()}>
    <div class="head"><h2>Commands and keys</h2><button onclick={onclose}>Close</button></div>
    <div class="columns">
      {#each sections as [title, rows]}
        <section>
          <h3>{title}</h3>
          <table><tbody>
            {#each rows as [key, what]}
              <tr><td class="key">{key}</td><td>{what}</td></tr>
            {/each}
          </tbody></table>
        </section>
      {/each}
    </div>
  </div>
</div>

<style>
  .modal { position: fixed; inset: 0; background: rgba(0,0,0,0.6); display: flex; align-items: center; justify-content: center; z-index: 10; }
  .dialog { background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 16px 20px; width: min(1100px, 94vw); max-height: 90vh; overflow-y: auto; }
  .head { display: flex; justify-content: space-between; align-items: center; }
  h2 { margin: 0 0 8px; font-size: 16px; }
  h3 { margin: 12px 0 4px; font-size: 12px; color: var(--muted); text-transform: uppercase; }
  .columns { columns: 2; column-gap: 28px; }
  section { break-inside: avoid; }
  table { border-collapse: collapse; width: 100%; font-size: 13px; }
  td { padding: 3px 6px 3px 0; vertical-align: top; }
  .key { white-space: nowrap; color: var(--fg); font-weight: 500; width: 46%; }
</style>
