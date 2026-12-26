<!-- The button that opens the page of an entry on the web; with several pages it opens a small menu of them. -->
<script lang="ts">
  import type { OpenLibrary } from "$ui/library/open.svelte";
  import ContextMenu from "$ui/parts/ContextMenu.svelte";
  import type { EntryLink } from "$ui/wire/EntryLink";
  import { say } from "$ui/words/words";
  import type { Tools } from "./tools";

  interface Props {
    library: OpenLibrary;
    tools: Tools;
    links: EntryLink[];
  }
  let { library, tools, links }: Props = $props();

  /** Where the menu is, when it is open. */
  let at: { x: number; y: number } | null = $state.raw(null);

  const open = (address: string): void => void tools.run(() => library.openPage(address));

  /** What a page is called: the site it is on. */
  function site(address: string): string {
    return address.replace(/^https?:\/\/(www\.)?/i, "").split("/")[0] || address;
  }

  function press(event: MouseEvent & { currentTarget: HTMLButtonElement }): void {
    const [only, ...others] = links;
    if (!only) return;
    const box = event.currentTarget.getBoundingClientRect();
    if (others.length === 0) open(only.address);
    else at = { x: box.left, y: box.bottom };
  }
</script>

<button type="button" aria-haspopup={links.length > 1 ? "menu" : undefined} data-tip={links.length === 1 ? links[0]?.address : undefined} onclick={press}>{say("manager.openLink")}</button>
{#if at}
  <ContextMenu
    lines={links.map(({ address }) => ({ label: site(address), note: address, run: () => open(address) }))}
    x={at.x}
    y={at.y}
    label={say("manager.openLink")}
    onclose={() => (at = null)}
  />
{/if}
