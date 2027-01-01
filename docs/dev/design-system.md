# The look of the apps

How decker Write, Stage, Talk and Library get their look, and what to use when you add a panel, a
dialog or a button. You need no CSS beyond what is here for an ordinary panel.

| File (in `kit/apps/ui/src`) | Holds |
|---|---|
| `theme.css` | the colors, distances, sizes: one name for each ("design tokens") |
| `controls.css` | how buttons, fields, menus, cards and dialogs look |
| `icons/icons.ts` | the drawings of the icons |
| `icons/commands.ts` | which icon a command has |
| `parts/` | whole pieces: `StartScreen`, `Toolbar`, `ContextMenu`… |

## The one rule

**A component never has a color of its own.** It writes `var(--panel)`, not `#f6f7f9`. The
dark theme then works by itself. `theme.test.ts` fails if a component names a token that does
not exist or writes a color, and if a text would be too pale on its background (WCAG AA:
4.5 to 1 for text, 3 to 1 for the edge of a field) in either theme.

## Colors

| Use | Name |
|---|---|
| behind pages and slides | `--desk` |
| bars and side panels | `--panel` |
| what lies on a panel: menus, dialogs, cards | `--surface` |
| inside a box to type in | `--field` |
| a line between areas; around a button; around a field | `--line`; `--line-button`; `--line-strong` |
| text; secondary text (labels, hints) | `--ink`; `--ink-soft` |
| links, what is on, what is chosen | `--accent`, on `--accent-soft` |
| the main button | `--accent-fill`, with `--accent-ink` on it |
| under the pointer; pressed | `--hover`; `--pressed` |
| an error, a warning | `--error` on `--error-soft`; `--warning` on `--warning-soft` |
| what is drawn **on a page or a slide** | `--paper-…`: a page stays white in the dark theme |

The accent means "this is on" or "press this": never decoration. One dialog or panel has one
main button.

## Distances and sizes

Distances are `--space-1` to `--space-7`: 2, 4, 6, 8, 12, 16, 24 px. A label and its field are
4 apart, two controls 6 or 8, two groups 12, the gutter of a panel 12.
Text: `--text-small` (12) for labels and hints, `--text` (13) for the rest, `--text-title`
(15) for a dialog. A control is `--control` (28 px) high in a bar or a dialog,
`--control-small` (24 px) in a panel.

## Controls

Plain HTML looks right without a class: `<button>`, `<input>`, `<select>`, `<textarea>`,
`<fieldset>`. The classes say what is not ordinary:

| Class | On | Is |
|---|---|---|
| `main` | button | the one thing to press |
| `quiet` | button | no box until the pointer is on it |
| `icon` | button | square, for an icon; **needs** `aria-label`, and `data-tip` (below) |
| `link` | button | looks like a link |
| `row-button` | button | as wide as its list |
| `pane`, `pane-title`, `pane-body` | a side panel | its column, its heading, its content |
| `segments` | around buttons with `aria-pressed` | two or three views, one shown |
| `card`, `chip`, `badge`, `badge warn` | | an entry of a list; a removable word; a mark |
| `menu-box` | | a menu, a list of suggestions |
| `veil`, `dialog`, `actions` | | the shade, the box, its buttons at the right |
| `question`, `toast`, `failure`, `hint` | | a question of the app, news, an error, help |

Everything in `controls.css` is inside `:where(…)`, which makes it weaker than any rule of a
component: write the exception in the component's `<style>`, without `!important`.

What is off limits is pale, except a checkbox or a radio button: the browser draws it gray, and
paler it could not be seen. Its words are in `--ink-soft` instead.

## A new panel

```svelte
<section class="pane" aria-label={say("mine.title")}>
  <h2 class="pane-title">{say("mine.title")}</h2>
  <div class="pane-body">
    <label>{say("mine.name")} <input bind:value={name} /></label>
    <button class="icon quiet" data-tip={say("mine.delete")} aria-label={say("mine.delete")} onclick={remove}>
      <Icon name="trash" />
    </button>
  </div>
</section>
```

Then look at it in both themes and in a small window: add a step to the walk (below).

## Icons

They are drawn in this repository, not taken from a set: lines 1.35 px wide on a square of 16,
with room of at least 1 px at the edges, and the color of the text around them. To add one,
write its path in `icons.ts` (copy a close one), and for a command name it in `commands.ts`.
A command that no drawing would make clear keeps its words. No letters, emoji or arrows from
the font as icons: they change from one computer to the next.

## Fields and boxes

- A title, an address, a list of keywords: `WrappedField.svelte`, a field that goes on over a few lines, so that all of it
  can be read. Enter still sends it.
- A length or a number: two on a line (`short` or `number` in the lists of `fields.ts`).
- The buttons of a box that scrolls stay at its foot: `class="actions form-end"`. In a box over the window the main button
  is the last, at the right; in a form of a panel it is the first, at the left (`class="actions start"`).
- A box that is only to be read gives the keyboard to its Close button: `data-first`.
- Buttons go to a second line whole, with `flex-wrap`; their words do not break.

## Tooltips

A control says its name and its shortcut with `data-tip="Bold (Ctrl+B)"`, a second line for an
explanation; what they say is in the [wording rules](wording.md). Never `title`, which shows the
browser's own box, late and not for the keyboard: a test refuses it, except on an `<option>`.

`Tooltips.svelte` is mounted once in each window and listens to the whole page, so a new control needs
nothing else. The tooltip shows half a second after the pointer comes, at once when another has just
gone, and for a control that the keyboard comes to. A press, a key or scrolling takes it away. It goes
under its control, or beside an entry of a menu, and never outside the window. A control with only an
icon still needs its `aria-label`.

## Movement

`--quick` for a color that changes, `--slow` for something that appears. Nothing else moves.
Who asked the system for less movement gets none.

## Looking at everything

```sh
cd kit && cargo build -p decker && cd apps
node looks/walk.mjs /tmp/looks --views light,dark,small --contrast
```

This opens the four apps, goes through their menus, panels and dialogs, and writes a picture
of each step in the folder given (never one of the repository). `--apps stage` and
`--only menus` make it shorter. Compare with the pictures of the day before. The views `laptop` and
`laptopdark` are the smallest window (1024 × 640), `desk` and `deskdark` a large one, `zoomed` a screen
enlarged to 200 %, and in `long` every word of the interface is as long as a German one. `--measure` lists
what is cut, runs out of its button, lies on another control or is too small to hit, and `--way` what the
Tab key meets without a ring or out of sight. Both lists are to be judged: a name of a person's own that
ends in "…" is no fault.

## What is printed

The look of documents is in `kit/crates/decker-typeset/template/decker.typ`, the ready-made
layouts in `kit/crates/decker-layout/layouts/`. The look of a new presentation is in
`kit/crates/decker-session/src/slides/starter.rs`. Both use only the fonts decker carries: Libertinus Serif for
papers, Fira Sans for slides (what goes with it, formulas and space between lines, is in `template/slides.typ`,
`in-font`).
