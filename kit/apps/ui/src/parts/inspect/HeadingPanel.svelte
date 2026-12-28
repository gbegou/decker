<!--
  The panel of the heading the caret is in: whether it takes a number, whether the
  appendices start there, the language of its section, and, for a chapter, the file it is kept in.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import type { Block } from "../../wire/Block";
  import type { Heading } from "../../wire/Heading";
  import { say } from "../../words/words";
  import LanguageSelect from "../LanguageSelect.svelte";

  interface Props {
    heading: Heading;
    /** Whether its file stays as it is: the chapter is open alone. */
    fixed: boolean;
    /** Changes the block: `change` gets a copy to modify. */
    onchange: (change: (copy: Block) => void) => void;
    /** Keeps the chapter in a file of its own, or in the main file. */
    onkeep: (inFile: boolean) => void;
    /** Gives another name to its file. */
    onrename: (file: string) => void;
  }
  let { heading, fixed, onchange, onkeep, onrename }: Props = $props();
  const kept = keptFields();

  /** Changes a switch of the heading. */
  function set(field: "numbered" | "appendix", on: boolean): void {
    onchange((copy) => {
      if (copy.kind.type === "Heading") copy.kind.value[field] = on;
    });
  }

  /** Changes the language of the section. */
  function speak(tag: string | null): void {
    onchange((copy) => {
      if (copy.kind.type === "Heading") copy.kind.value.section_language = tag;
    });
  }
</script>

<h2>{say("inspector.heading")}</h2>
<label class="check">
  <input type="checkbox" checked={heading.numbered} onchange={(event) => set("numbered", event.currentTarget.checked)} />
  <span>{say("heading.numbered")}</span>
</label>
<label class="check">
  <input type="checkbox" checked={heading.appendix} onchange={(event) => set("appendix", event.currentTarget.checked)} />
  <span>{say("heading.appendix")}</span>
</label>
<LanguageSelect label={say("heading.language")} help={say("heading.language.help")} value={heading.section_language} inherit onchoose={speak} />
{#if heading.level === 1 && !fixed}
  <label class="check">
    <input type="checkbox" data-field="ownFile" checked={heading.file !== null} data-tip={say("heading.ownFile.help")} onchange={(event) => onkeep(event.currentTarget.checked)} />
    <span>{say("heading.ownFile")}</span>
  </label>
{/if}
{#if heading.file !== null && !fixed}
  <label>
    <span>{say("heading.file")}</span>
    <input
      data-field="chapterFile"
      spellcheck="false"
      autocapitalize="off"
      {@attach kept(() => heading.file, (typed, _, field) => {
        const name = typed.trim();
        // The name there is, until the session has taken the new one: it can refuse it.
        field.value = heading.file ?? "";
        if (name && name !== heading.file) onrename(name);
        return false;
      })}
    />
  </label>
{/if}
