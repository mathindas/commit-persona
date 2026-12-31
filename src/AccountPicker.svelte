<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import Plus from "@lucide/svelte/icons/plus";
  import Search from "@lucide/svelte/icons/search";
  import X from "@lucide/svelte/icons/x";
  import Avatar from "./Avatar.svelte";
  import { accountUsername, type Choices, type PickAccount } from "./domain";
  let {
    choices,
    current,
    dismiss,
    choose,
  }: {
    choices: Choices;
    current: number | null;
    dismiss: () => void;
    choose: (account: Parameters<PickAccount>[1]) => void;
  } = $props();
  let query = $state("");
  const listId = $props.id();
  let highlighted = $state(-1);
  let input = $state<HTMLInputElement>();
  const entries = $derived([
    ...choices.profiles.map((p) => ({
      key: "saved:" + p.id,
      account: p,
      name: p.label,
      detail: p.email,
      handle: accountUsername(p),
      extra: [p.name, "@" + accountUsername(p), p.preference?.host].join(" "),
      saved: true,
      selected: current === p.id,
    })),
    ...choices.github.map((user) => ({
      key: "github:" + user,
      account: user,
      name: "@" + user,
      handle: "",
      detail: "GitHub · Complete your name and email",
      extra: "",
      saved: false,
      selected: false,
    })),
    ...choices.local.map((id) => ({
      key: "local:" + JSON.stringify([id.name, id.email]),
      account: id,
      name: id.name || id.username || id.source,
      handle: id.username || "",
      detail: [id.email, id.source].filter(Boolean).join(" · "),
      extra: id.username || "",
      saved: false,
      selected: false,
    })),
  ]);
  const visible = $derived(
    entries.filter((e) =>
      (e.name + " " + e.detail + " " + e.extra)
        .toLowerCase()
        .includes(query.trim().toLowerCase()),
    ),
  );
  function navigate(e: KeyboardEvent) {
    if (e.isComposing || !visible.length) return;
    if (e.key === "Enter") {
      e.preventDefault();
      const option =
        visible[highlighted] ??
        visible.find((entry) => entry.selected) ??
        visible[0];
      choose(option.account);
    } else if (["ArrowDown", "ArrowUp"].includes(e.key)) {
      e.preventDefault();
      const n = visible.length;
      highlighted =
        e.key === "ArrowDown"
          ? (highlighted + 1) % n
          : highlighted <= 0
            ? n - 1
            : highlighted - 1;
      document
        .getElementById(listId + "-" + highlighted)
        ?.scrollIntoView({ block: "nearest" });
    }
  }
</script>

<div class="account-options">
  {#if entries.length}
    <div class="picker-search">
      <Search />
      <input
        type="text"
        role="combobox"
        aria-expanded="true"
        aria-autocomplete="list"
        aria-controls={listId}
        aria-activedescendant={visible[highlighted]
          ? listId + "-" + highlighted
          : undefined}
        aria-label="Search accounts"
        placeholder="Find by name, username or email"
        bind:value={query}
        bind:this={input}
        oninput={() => (highlighted = -1)}
        onkeydown={navigate}
      />
      {#if query}<button
          class="icon"
          type="button"
          aria-label="Clear search"
          onclick={() => {
            query = "";
            highlighted = -1;
            input?.focus();
          }}><X /></button
        >
      {:else}<button
          class="icon"
          type="button"
          aria-label="Close account list"
          onclick={dismiss}><X /></button
        >{/if}
    </div>
    <div class="option-list" role="listbox" id={listId} aria-label="Accounts">
      {#each visible as option, i (option.key)}
        {#if i === 0 || option.saved !== visible[i - 1].saved}
          <div class="option-group" role="presentation">
            {option.saved ? "Saved accounts" : "On this computer"}
          </div>
        {/if}
        <button
          type="button"
          id={listId + "-" + i}
          role="option"
          tabindex="-1"
          class={["option", { highlighted: highlighted === i }]}
          aria-selected={option.selected}
          aria-current={option.selected ? "true" : undefined}
          onpointermove={() => (highlighted = -1)}
          onclick={() => choose(option.account)}
        >
          <Avatar account={option.account} />
          <span class="grow">
            <strong>{option.name}</strong>
            {#if option.handle && option.handle !== option.name && option.handle !== option.detail}
              <span class="picker-handle"
                >{option.handle.includes("@") ? "" : "@"}{option.handle}</span
              >
            {/if}
            <small>{option.detail}</small>
          </span>
          {#if option.selected}<Check />{/if}
        </button>
      {/each}
    </div>
    {#if !visible.length}<p class="picker-empty" role="status">
        No matching accounts
      </p>{/if}
  {:else}
    <div class="picker-empty">Add your first account to use it here.</div>
  {/if}
  <button type="button" class="option new-account" onclick={() => choose(null)}
    ><Plus />Add new account</button
  >
</div>
