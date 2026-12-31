<script lang="ts">
  import Github from "@lucide/svelte/icons/github";
  import GitBranch from "@lucide/svelte/icons/git-branch";
  import type { Profile, LocalAccount } from "./domain";
  let { account }: { account: Profile | LocalAccount | string } = $props();
  const initials = (label: string) =>
    label
      .trim()
      .split(/\s+/)
      .slice(0, 2)
      .map((s) => Array.from(s)[0])
      .join("")
      .toUpperCase();
</script>

{#if typeof account === "string"}<span
    class="avatar provider"
    aria-hidden="true"><Github /></span
  >
{:else if "id" in account}<span
    class={"avatar tone" + (account.id % 4)}
    aria-hidden="true">{initials(account.label)}</span
  >
{:else}<span class="avatar local" aria-hidden="true"><GitBranch /></span>{/if}
