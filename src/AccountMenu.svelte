<script lang="ts">
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import UserRound from "@lucide/svelte/icons/user-round";
  import ChevronsUpDown from "@lucide/svelte/icons/chevrons-up-down";
  import Avatar from "./Avatar.svelte";
  import Popover from "./Popover.svelte";
  import AccountPicker from "./AccountPicker.svelte";
  import type { Choices, PickAccount } from "./domain";
  let {
    choices,
    ids,
    current = null,
    title,
    expandedIdentity = false,
    disabled = false,
    pick,
  }: {
    choices: Choices;
    ids: number[];
    current?: number | null;
    title: string;
    expandedIdentity?: boolean;
    disabled?: boolean;
    pick: PickAccount;
  } = $props();
  const selected = $derived(choices.profiles.find((p) => p.id === current));
</script>

<Popover
  kind="picker"
  {disabled}
  {title}
  description={selected ? selected.label + " · " + selected.email : title}
>
  {#snippet trigger()}
    {#if selected}
      <Avatar account={selected} /><span class="grow"
        ><strong class="truncate">{selected.label}</strong><small
          class="truncate"
          >{expandedIdentity && selected.name !== selected.label
            ? selected.name + " · "
            : ""}{selected.email}</small
        ></span
      >
    {:else}
      <span class="account-placeholder"><UserRound /></span><span class="grow"
        >{ids.length > 1 ? "Assign account" : "Select account"}</span
      >
    {/if}
    {#if expandedIdentity}<span class="swap">Change</span><ChevronsUpDown
      />{:else}<ChevronDown />{/if}
  {/snippet}
  {#snippet children(dismiss)}
    <AccountPicker
      {choices}
      {dismiss}
      {current}
      choose={(account) => {
        dismiss();
        pick(ids, account);
      }}
    />
  {/snippet}
</Popover>
