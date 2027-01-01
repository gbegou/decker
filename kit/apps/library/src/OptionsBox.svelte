<!--
  The person's choices about their libraries: what they look for in a paper (their research
  profile, read by an assistant they connect), how the citation keys are made, where attached
  files are kept, and whether DOIs may be looked up.
-->
<script lang="ts">
  import Icon from "$ui/icons/Icon.svelte";
  import { libraryOptions } from "$ui/library/open.svelte";
  import { dialog } from "$ui/parts/dialog";
  import LanguageField from "$ui/parts/LanguageField.svelte";
  import type { KeyClash } from "$ui/wire/KeyClash";
  import type { ManagerOptions } from "$ui/wire/ManagerOptions";
  import type { LibraryKind } from "$ui/wire/LibraryKind";
  import { say, told } from "$ui/words/words";
  import type { LibraryBackend } from "./backend";
  import FileRuleFields from "./FileRuleFields.svelte";

  interface Props {
    backend: LibraryBackend;
    options: ManagerOptions;
    kind: LibraryKind;
    /** Called when the box closes, with what was saved, if anything. */
    ondone: (options: ManagerOptions | null) => void;
  }
  let { backend, options, kind, ondone }: Props = $props();

  // The box starts from the options as they are; they are then the person's to change.
  // svelte-ignore state_referenced_locally
  let profile = $state(structuredClone(options.profile));
  // svelte-ignore state_referenced_locally
  let rule = $state(structuredClone(options.key_rule));
  // svelte-ignore state_referenced_locally
  let files = $state(structuredClone(options.file_rule));
  // svelte-ignore state_referenced_locally
  let mayLookUp = $state(options.may_look_up);
  let failed = $state("");

  const CLASHES: KeyClash[] = ["TitleWord", "Letter"];
  /** The ready-made pattern that is chosen; empty for one of the person's own. */
  const known = $derived(options.key_patterns.some(([pattern]) => pattern === rule.pattern.trim()) ? rule.pattern.trim() : "");

  async function save(): Promise<void> {
    try {
      const focus = profile.focus.filter((one) => one.keyword.trim() !== "" && one.text.trim() !== "");
      await libraryOptions(backend, { type: "SetProfile", value: { text: profile.text, focus: $state.snapshot(focus) } });
      await libraryOptions(backend, { type: "SetKeyRule", value: { ...$state.snapshot(rule), pattern: rule.pattern.trim() } });
      const { folder, name, subfolder } = files;
      await libraryOptions(backend, { type: "SetFileRule", value: { ...$state.snapshot(files), folder: folder.trim(), name: name.trim(), subfolder: subfolder.trim() } });
      ondone(await libraryOptions(backend, { type: "AllowLookUp", value: { allowed: mayLookUp } }));
    } catch (error) {
      failed = error instanceof Error ? error.message : String(error);
    }
  }
</script>

<div class="veil" role="presentation">
  <div role="dialog" tabindex="-1" aria-label={say("manager.options")} use:dialog={() => ondone(null)}>
  <form class="dialog box" onsubmit={(event) => (event.preventDefault(), void save())}>
    <h2>{say("manager.options")}</h2>
    <section>
      <h3><label for="profile">{say("manager.profile")}</label></h3>
      <p class="hint">{say("manager.profileHint")}</p>
      <textarea id="profile" rows="4" bind:value={profile.text}></textarea>
      <h3>{say("manager.focus")}</h3>
      <p class="hint">{say("manager.focusHint")}</p>
      {#each profile.focus as one, rank (rank)}
        <div class="focus">
          <input bind:value={one.keyword} aria-label={say("manager.focusKeyword")} placeholder={say("manager.focusKeyword")} />
          <input bind:value={one.text} aria-label={say("manager.focusText")} placeholder={say("manager.focusText")} />
          <button type="button" class="quiet icon" aria-label={say("manager.removeFocus")} data-tip={say("manager.removeFocus")} onclick={() => profile.focus.splice(rank, 1)}><Icon name="close" /></button>
        </div>
      {/each}
      <button type="button" class="add" onclick={() => profile.focus.push({ keyword: "", text: "" })}>{say("manager.addFocus")}</button>
    </section>
    {#if kind === "Bibliography"}
      <section>
        <h3><label for="pattern">{say("manager.keyPattern")}</label></h3>
        <select aria-label={say("manager.keyPatterns")} value={known} onchange={(event) => (rule.pattern = event.currentTarget.value || rule.pattern)}>
          {#each options.key_patterns as [pattern, example] (pattern)}<option value={pattern}>{example}</option>{/each}
          <option value="">{say("manager.keyPattern.own")}</option>
        </select>
        <input id="pattern" class="code" bind:value={rule.pattern} spellcheck="false" />
        <p class="hint">{say("manager.keyPatternHint", { parts: options.key_parts.map((part) => `[${part}]`).join(" ") })}</p>
        <label class="line">{say("manager.keyClash")}
          <select bind:value={rule.clash}>
            {#each CLASHES as clash (clash)}<option value={clash}>{say(`manager.keyClash.${clash}`)}</option>{/each}
          </select>
        </label>
        <p class="hint">{say("manager.keyClashHint")}</p>
      </section>
      <FileRuleFields {backend} {options} bind:rule={files} />
      <section>
        <h3>{say("manager.network")}</h3>
        <label class="check"><input type="checkbox" bind:checked={mayLookUp} />{say("manager.networkAllow")}</label>
        <p class="hint">{say("manager.networkHint")}</p>
      </section>
    {/if}
    <section><LanguageField /></section>
    {#if failed}<p class="failed" role="alert">{told(failed)}</p>{/if}
    <div class="actions form-end">
      <button type="button" onclick={() => ondone(null)}>{say("manager.cancel")}</button>
      <button type="submit" class="main">{say("settings.done")}</button>
    </div>
  </form>
  </div>
</div>

<style>
  [role="dialog"] {
    max-width: 100%;
    outline: none;
  }
  .box {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    width: 640px;
    max-width: 100%;
    max-height: 88vh;
    overflow: auto;
    padding: 20px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .focus {
    display: flex;
    gap: var(--space-3);
  }
  .focus input:first-child {
    flex: 1;
  }
  .focus input:nth-child(2) {
    flex: 2.5;
  }
  .add {
    align-self: flex-start;
  }
  .check {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .line {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .code {
    font-family: var(--mono);
  }
  .failed {
    color: var(--error);
  }
</style>
