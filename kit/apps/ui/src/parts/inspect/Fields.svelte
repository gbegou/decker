<!--
  A panel drawn from a description: groups of fields, each showing one value of an
  object (see document/fields.ts). When the person changes a field, `onchange` gets a
  copy of the object with the new value.
-->
<script lang="ts" generics="T">
  import { colorOf, decimalOf, GREY, type Group, hexOf, type Rgb, valueAt, withValue } from "../../document/fields";
  import { fonts } from "../../document/fonts.svelte";
  import { say } from "../../words/words";

  interface Props {
    /** The object the fields show. */
    of: T;
    /** The fields. */
    groups: Group[];
    onchange: (changed: T) => void;
    /** An object of the same fields, whose values are used where those of `of` are empty: said in gray. */
    fallback?: object | null;
  }
  let { of, groups, onchange, fallback = null }: Props = $props();

  /** What is used where the field at a path is empty, if it is known. */
  function unset(path: string): string {
    const value = fallback ? valueAt(fallback, path) : null;
    return value === null || value === undefined ? "" : String(value);
  }

  /** What the list of fonts is called, for the fields that offer it: several panels can be shown. */
  const unique = $props.id();

  /** A line as a stroke field shows it: a color and a width. */
  type Line = { color: Rgb; width: number };
</script>

{#if groups.some((group) => group.fields.some((field) => field.kind === "font"))}
  <datalist id="{unique}-fonts">
    {#each fonts.names as name}<option value={name}></option>{/each}
  </datalist>
{/if}
{#each groups as group}
  <fieldset>
    <legend>{say(group.title)}</legend>
    {#each group.fields as field}
      {@const value = valueAt(of, field.path)}
      {#if field.kind === "check"}
        <label class="check">
          <input
            type="checkbox"
            checked={value === true}
            onchange={(event) => onchange(withValue(of, field.path, event.currentTarget.checked))}
          />
          <span>{say(field.words)}</span>
        </label>
      {:else if field.kind === "choice"}
        <label>
          <span>{say(field.words)}</span>
          <select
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
            value={Number(value)}
            onchange={(event) => {
              const typed = event.currentTarget.valueAsNumber;
              if (Number.isFinite(typed)) {
                onchange(withValue(of, field.path, Math.min(Math.max(Math.round(typed), field.min), field.max)));
              }
            }}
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
            value={value === null || value === undefined ? "" : Math.round(Number(value) * 100) / 100}
            onchange={(event) => {
              const typed = decimalOf(event.currentTarget.value, field);
              if (typed !== undefined) onchange(withValue(of, field.path, typed));
            }}
          />
        </label>
      {:else if field.kind === "color"}
        {@const color = value as Rgb | null}
        <div class="color">
          <label class="check">
            <input
              type="checkbox"
              data-field={field.path}
              checked={color !== null}
              onchange={(event) => onchange(withValue(of, field.path, event.currentTarget.checked ? GREY : null))}
            />
            <span>{say(field.words)}</span>
          </label>
          {#if color}
            <input
              type="color"
              aria-label={say("fields.color")}
              value={hexOf(color)}
              onchange={(event) => onchange(withValue(of, field.path, colorOf(event.currentTarget.value) ?? color))}
            />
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
                onchange(withValue(of, field.path, event.currentTarget.checked ? { color: GREY, width: 1 } : null))}
            />
            <span>{say(field.words)}</span>
          </label>
          {#if line}
            <input
              type="color"
              aria-label={say("fields.color")}
              value={hexOf(line.color)}
              onchange={(event) =>
                onchange(withValue(of, field.path, { ...line, color: colorOf(event.currentTarget.value) ?? line.color }))}
            />
            <input
              type="number"
              class="width"
              step="any"
              min="0"
              aria-label={say("fields.lineWidth")}
              value={line.width}
              onchange={(event) => {
                const width = decimalOf(event.currentTarget.value, { min: 0 });
                if (typeof width === "number") onchange(withValue(of, field.path, { ...line, width }));
              }}
            />
          {/if}
        </div>
      {:else if field.kind === "code"}
        <label>
          <span>{say(field.words)}</span>
          <textarea
            class="code"
            rows={field.rows}
            spellcheck="false"
            data-field={field.path}
            value={String(value ?? "")}
            onchange={(event) => onchange(withValue(of, field.path, event.currentTarget.value))}
          ></textarea>
        </label>
      {:else}
        <label>
          <span>{say(field.words)}</span>
          <input
            value={String(value ?? "")}
            data-field={field.path}
            list={field.kind === "font" ? `${unique}-fonts` : undefined}
            placeholder={unset(field.path) || (field.hint ? say(field.hint) : "")}
            spellcheck="false"
            onchange={(event) => {
              const typed = event.currentTarget.value.trim();
              onchange(withValue(of, field.path, typed === "" && field.nullable ? null : typed));
            }}
          />
        </label>
      {/if}
    {/each}
  </fieldset>
{/each}

<style>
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
    gap: 8px;
  }
  label > span {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  /* A color: its box to tick and its color on one line. */
  .color {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .color .check {
    flex: 1;
  }
  input[type="color"] {
    width: 36px;
  }
  input.width {
    width: 56px;
  }
  fieldset > * {
    grid-column: 1 / -1;
    min-width: 0;
  }
  /* Numbers are short: two of them share a line, as left and top do. */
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
