<!--
  A panel drawn from a description: groups of fields, each showing one value of an
  object (see document/fields.ts). When the person changes a field, `onchange` gets a
  copy of the object with the new value.
-->
<script lang="ts" generics="T">
  import { colorOf, decimalOf, GREY, type Group, hexOf, type Rgb, valueAt, withValue } from "../../document/fields";
  import { say } from "../../words/words";

  interface Props {
    /** The object the fields show. */
    of: T;
    /** The fields. */
    groups: Group[];
    onchange: (changed: T) => void;
  }
  let { of, groups, onchange }: Props = $props();

  /** A line as a stroke field shows it: a colour and a width. */
  type Line = { color: Rgb; width: number };
</script>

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
        <label>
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
        <label>
          <span>{say(field.words)}</span>
          <input
            type="number"
            step="any"
            data-field={field.path}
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
            placeholder={field.hint ? say(field.hint) : ""}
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
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin: 0;
    padding: 0;
    border: 0;
    min-width: 0;
  }
  legend {
    padding: 0;
    margin-bottom: 4px;
    font-weight: 600;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  label.check {
    flex-direction: row;
    align-items: center;
  }
  label > span {
    color: var(--ink-soft);
  }
  /* A colour: its box to tick and its colour on one line. */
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
    height: 24px;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: none;
  }
  input.width {
    width: 56px;
  }
  input:not([type]),
  input[type="number"],
  select {
    height: 26px;
    padding: 0 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: #1d2230;
    font: inherit;
  }
  /* Code is read in a font of even widths, and the box grows down only. */
  textarea.code {
    padding: 4px 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: #1d2230;
    font: 12px/1.4 ui-monospace, "Cascadia Mono", Menlo, monospace;
    resize: vertical;
    tab-size: 2;
  }
</style>
