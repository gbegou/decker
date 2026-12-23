<!--
  The two fields a shared place may ask for: a user name and an access token.

  Git hosts (GitHub, GitLab) give access tokens in their settings; a token stands for
  a password. What is typed here is kept for as long as the app runs, never written
  anywhere.
-->
<script lang="ts">
  import type { Access } from "../wire/Access";
  import { say } from "../words/words";

  interface Props {
    /** The key being typed. */
    key: Access;
  }
  let { key = $bindable() }: Props = $props();
</script>

<p class="soft" role="alert">{say("sharing.needsKey")}</p>
<input bind:value={key.name} aria-label={say("sharing.user")} placeholder={say("sharing.user")} autocomplete="username" />
<input
  bind:value={key.secret}
  type="password"
  aria-label={say("sharing.token")}
  placeholder={say("sharing.token")}
  autocomplete="current-password"
/>

<style>
  .soft {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
</style>
