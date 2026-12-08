<!--
  A panel drawn from a description: groups of fields, each showing one value of an
  object (see document/fields.ts). When the person changes a field, `onchange` gets a
  copy of the object with the new value.
-->
<script lang="ts" generics="T">
  import { type Group, valueAt, withValue } from "../../document/fields";
  import { say } from "../../words/words";

  interface Props {
    /** The object the fields show. */
    of: T;
    /** The fields. */
    groups: Group[];
    onchange: (changed: T) => void;
  }
  let { of, groups, onchange }: Props = $props();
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
      {:else}
        <label>
          <span>{say(field.words)}</span>
          <input
            value={String(value ?? "")}
            placeholder={field.hint ? say(field.hint) : ""}
            spellcheck="false"
            onchange={(event) => onchange(withValue(of, field.path, event.currentTarget.value.trim()))}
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
</style>
