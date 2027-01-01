<!--
  A panel drawn from a description: groups of fields, each showing one value of an
  object (see document/fields.ts). When the person changes a field, `onchange` gets a
  copy of the object with the new value.
-->
<script lang="ts" generics="T">
  import type { Snippet } from "svelte";
  import { keptFields } from "../../document/kept.svelte";
  import { decimalOf, GREY, type Group, isOffered, type Rgb, roundedTo, valueAt, withValue } from "../../document/fields";
  import { differs } from "../../document/folds";
  import { fonts, isMissing, notCopied } from "../../document/fonts.svelte";
  import { PALETTE_SIZE, providedColors, WHITE } from "../../slides/colors";
  import type { Dash } from "../../wire/Dash";
  import type { Paint } from "../../wire/Paint";
  import { say } from "../../words/words";
  import Icon from "../../icons/Icon.svelte";
  import ColorField from "../ColorField.svelte";
  import BlendField from "./BlendField.svelte";

  interface Props {
    /** The object the fields show. */
    of: T;
    /** The fields. */
    groups: Group[];
    onchange: (changed: T) => void;
    /** An object of the same fields, whose values are used where those of `of` are empty: said in gray. */
    fallback?: object | null;
    /**
     * Lets the groups fold: the titles of the open ones, what to do when one is opened or folded, and an object with
     * the usual values, if it is known: a folded group that says something else has a mark.
     */
    folds?: { open: readonly string[]; usual: object | null; onfold: (title: string, open: boolean) => void };
    /** Drawn over the fields of each open group, which is told its title. */
    over?: Snippet<[string]>;
    /** Copies a font for formulas of the computer into the document, then does `chosen`; not done when it cannot be copied. */
    ontake?: (family: string, chosen: () => void) => void;
  }
  let { of, groups, onchange, fallback = null, folds, ontake, over }: Props = $props();
  /** The font of the computer chosen last, once copied: said under its field while it is the one. */
  let copied: string | null = $state(null);
  const kept = keptFields();

  /** What is used where the field at a path is empty, if it is known. */
  function unset(path: string): string {
    const value = fallback ? valueAt(fallback, path) : null;
    return value === null || value === undefined ? "" : String(value);
  }

  /** A number with two decimals at most, or as many as its field says; empty for none. */
  const rounded = (value: unknown, digits?: number): number | string => (value === null || value === undefined ? "" : roundedTo(Number(value), digits));

  /** What the list of fonts is called, for the fields that offer it: several panels can be shown. */
  const unique = $props.id();

  /** A line as a stroke field shows it: a color, a width, and whether it is dashed. */
  type Line = { color: Paint; width: number; dash: Dash };
  const DASHES: Dash[] = ["solid", "dashed", "dotted", "dash-dotted"];

  /** The rows of a field of code: enough for what it holds, up to `LONGEST`, where it scrolls. */
  const LONGEST = 24;
  const rowsFor = (code: string, least: number): number => Math.max(least, Math.min(code.split("\n").length, LONGEST));

  /** What a color starts with when its box is ticked: the accent of the theme, or a gray where there is none. */
  const themed = providedColors();
  const first = (own: boolean | undefined): Paint => (own || !themed() ? GREY : "accent");
  /** What a background starts with: that of the theme, or white paper. Ticking the box alone changes next to nothing. */
  const firstBackground = (own: boolean | undefined): Paint => (own || !themed() ? WHITE : "background");
</script>

{#if groups.some((group) => group.fields.some((field) => field.kind === "font"))}
  <datalist id="{unique}-fonts">
    {#each fonts.names as name}<option value={name}></option>{/each}
  </datalist>
  <datalist id="{unique}-math">
    {#each fonts.math as name}<option value={name}></option>{/each}
    {#each fonts.mathFolder as name}<option value={name} label={say("fields.fontInFolder")}></option>{/each}
    {#each ontake ? notCopied() : [] as name}<option value={name} label={say("fields.fontOnComputer")}></option>{/each}
  </datalist>
{/if}
<!-- A group whose fields all do nothing now does not show. -->
{#each groups.filter((group) => group.fields.some((field) => isOffered(field, of))) as group (`${group.title} ${group.fields[0]?.path}`)}
  {@const open = !folds || folds.open.includes(group.title)}
  <fieldset data-group={group.title}>
    <legend>
      {#if folds}
        <button type="button" class="fold" aria-expanded={open} onclick={() => folds.onfold(group.title, !open)}>
          <Icon name={open ? "unfolded" : "folded"} size={14} />
          <span>{say(group.title)}</span>
          {#if !open && folds.usual && differs(group, of, folds.usual)}
            <span class="changed" role="img" data-changed data-tip={say("layout.changed")} aria-label={say("layout.changed")}></span>
          {/if}
        </button>
      {:else}{say(group.title)}{/if}
    </legend>
    {#if open}{@render over?.(group.title)}{/if}
    {#each open ? group.fields.filter((field) => isOffered(field, of)) : [] as field (`${field.path} ${field.words}`)}
      {@const value = valueAt(of, field.path)}
      {#if field.kind === "check"}
        <label class="check">
          <input
            type="checkbox"
            data-field={field.path}
            checked={value === true}
            onchange={(event) => onchange(withValue(of, field.path, event.currentTarget.checked))}
          />
          <span>{say(field.words)}</span>
        </label>
      {:else if field.kind === "choice"}
        <label>
          <span>{say(field.words)}</span>
          <select
            data-field={field.path}
            value={String(value)}
            onchange={(event) => {
              // The value of a `<select>` is a text: the choice says what it stands for.
              const chosen = field.choices.find((choice) => String(choice.value) === event.currentTarget.value);
              if (chosen) onchange(withValue(of, field.path, chosen.value));
            }}
          >
            {#each field.choices as choice}
              <option value={String(choice.value)}>{say(choice.words)}</option>
            {/each}
          </select>
        </label>
      {:else if field.kind === "number"}
        <label class="half">
          <span>{say(field.words)}</span>
          <input
            type="number"
            min={field.min}
            max={field.max}
            {@attach kept(() => Number(valueAt(of, field.path)), (text) => {
              const typed = decimalOf(text, field);
              if (typeof typed !== "number") return false;
              onchange(withValue(of, field.path, Math.round(typed)));
              return String(Math.round(typed));
            })}
          />
        </label>
      {:else if field.kind === "decimal"}
        <label class="half">
          <span>{say(field.words)}</span>
          <input
            type="number"
            step="any"
            data-field={field.path}
            placeholder={unset(field.path)}
            {@attach kept(() => rounded(valueAt(of, field.path), field.digits), (text) => {
              const typed = decimalOf(text, field);
              if (typed === undefined) return false;
              onchange(withValue(of, field.path, typed));
              return String(typed ?? "");
            })}
          />
        </label>
      {:else if field.kind === "color"}
        {@const color = value as Paint | null}
        <div class="color">
          <label class="check">
            <input
              type="checkbox"
              data-field={field.path}
              checked={color !== null}
              onchange={(event) => onchange(withValue(of, field.path, event.currentTarget.checked ? (field.path === "background" ? firstBackground : first)(field.own) : null))}
            />
            <span>{say(field.words)}</span>
          </label>
          {#if color && field.blends}
            <BlendField value={color} label={say(field.words)} own={field.own} clears={field.clears} onchange={(chosen) => onchange(withValue(of, field.path, chosen))} />
          {:else if color}
            <ColorField value={color} label={say(field.words)} own={field.own} onchange={(chosen) => onchange(withValue(of, field.path, chosen))} />
          {/if}
        </div>
      {:else if field.kind === "stroke"}
        {@const line = value as Line | null}
        <div class="color">
          <label class="check">
            <input
              type="checkbox"
              data-field={field.path}
              checked={line !== null}
              onchange={(event) =>
                onchange(withValue(of, field.path, event.currentTarget.checked ? { color: first(false), width: 1, dash: "solid" } : null))}
            />
            <span>{say(field.words)}</span>
          </label>
          {#if line}
            <ColorField value={line.color} label={say(field.words)} clears onchange={(color) => onchange(withValue(of, field.path, { ...line, color }))} />
            <input
              type="number"
              class="width"
              step="any"
              min="0"
              aria-label={say("fields.lineWidth")}
              {@attach kept(() => line.width, (text) => {
                const width = decimalOf(text, { min: 0 });
                if (typeof width !== "number") return false;
                onchange(withValue(of, field.path, { ...line, width }));
                return String(width);
              })}
            />
            <select
              class="dash"
              data-dash
              aria-label={say("fields.dash")}
              value={line.dash}
              onchange={(event) => onchange(withValue(of, field.path, { ...line, dash: event.currentTarget.value as Dash }))}
            >
              {#each DASHES as dash}
                <option value={dash}>{say(`dash.${dash}`)}</option>
              {/each}
            </select>
          {/if}
        </div>
      {:else if field.kind === "palette"}
        {@const palette = value as Rgb[]}
        <div class="palette" role="group" aria-label={say(field.words)} data-field={field.path}>
          <span>{say(field.words)}</span>
          {#each palette as color, rank}
            <ColorField
              value={color}
              label={say(`color.color${(rank + 1) as 1 | 2 | 3 | 4 | 5}`)}
              own
              onchange={(chosen) => onchange(withValue(of, field.path, palette.with(rank, chosen as Rgb)))}
            />
          {/each}
          <!-- The last one goes: taking another away would give its slides the color after it. -->
          <button type="button" data-add-color disabled={palette.length >= PALETTE_SIZE} onclick={() => onchange(withValue(of, field.path, [...palette, GREY]))}>
            {say("fields.addColor")}
          </button>
          <button type="button" data-remove-color disabled={palette.length === 0} onclick={() => onchange(withValue(of, field.path, palette.slice(0, -1)))}>
            {say("fields.removeColor")}
          </button>
        </div>
      {:else if field.kind === "code"}
        <label>
          <span>{say(field.words)}</span>
          <textarea
            class="code"
            rows={rowsFor(String(value ?? ""), field.rows)}
            spellcheck="false"
            data-field={field.path}
            {@attach kept(() => String(valueAt(of, field.path) ?? ""), (text) => onchange(withValue(of, field.path, text)))}
          ></textarea>
        </label>
      {:else}
        <label class:half={field.kind === "text" && field.short}>
          <span>{say(field.words)}</span>
          <input
            data-field={field.path}
            list={field.kind === "font" ? `${unique}-${field.math ? "math" : "fonts"}` : undefined}
            placeholder={unset(field.path) || (field.hint ? say(field.hint) : "")}
            spellcheck="false"
            {@attach kept(() => String(valueAt(of, field.path) ?? ""), (text) => {
              const typed = text.trim();
              const taken = field.kind === "font" && field.math && ontake && notCopied().find((name) => name.toLowerCase() === typed.toLowerCase());
              if (taken) {
                ontake?.(taken, () => {
                  copied = taken;
                  onchange(withValue(of, field.path, taken));
                });
                return false;
              }
              onchange(withValue(of, field.path, typed === "" && field.nullable ? null : typed));
              return typed;
            })}
          />
          {#if field.kind === "font" && field.math && copied !== null && value === copied}
            <span class="missing" data-copied-font>{say("fields.fontCopied")}</span>
          {:else if field.kind === "font" && isMissing(value)}<span class="missing" data-missing-font>{say("fields.fontMissing")}</span>{/if}
        </label>
      {/if}
    {/each}
  </fieldset>
{/each}

<style>
  .fold {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    justify-content: flex-start;
    width: 100%;
    padding: 4px 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: start;
  }
  legend:has(.fold) {
    width: 100%;
    margin-bottom: var(--space-2);
  }
  /* Folded, the titles are a list. */
  legend:has([aria-expanded="false"]) {
    margin-bottom: 0;
  }
  /* A folded group that says something else than the template. */
  .changed {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
  }
  .missing {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  fieldset {
    display: grid;
    grid-template-columns: 1fr 1fr;
    align-items: end;
    gap: 8px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  label.check {
    flex-direction: row;
    align-items: center;
    gap: var(--space-3);
  }
  label > span {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  /* A color: its box to tick and its color on one line. */
  .color,
  .palette {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
  }
  .palette > span {
    flex-basis: 100%;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  /* Its two buttons share a line. */
  .palette button {
    flex: 1 1 40%;
  }
  .color .check {
    flex: 1;
  }
  /* The width and the style of a line share a row, under its colors. */
  input.width {
    flex: 0 0 64px;
  }
  select.dash {
    flex: 1 1 140px;
  }
  fieldset > * {
    grid-column: 1 / -1;
    min-width: 0;
  }
  /* Numbers and lengths are short: two of them share a line, as left and top do. */
  fieldset > .half {
    grid-column: auto;
  }
  label.check > span {
    color: var(--ink);
    font-size: inherit;
  }
  textarea.code {
    tab-size: 2;
  }
  /* A number alone keeps the whole line, for the length of its words. */
  fieldset > .half:not(.half + .half):not(:has(+ .half)) {
    grid-column: 1 / -1;
  }
</style>
