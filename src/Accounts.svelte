<script lang="ts">
  import Github from "@lucide/svelte/icons/github";
  import More from "@lucide/svelte/icons/ellipsis";
  import UserRound from "@lucide/svelte/icons/user-round";
  import Mail from "@lucide/svelte/icons/mail";
  import Folder from "@lucide/svelte/icons/folder";
  import ArrowRight from "@lucide/svelte/icons/arrow-right";
  import Avatar from "./Avatar.svelte";
  import Popover from "./Popover.svelte";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import Pencil from "@lucide/svelte/icons/pencil";
  import Plus from "@lucide/svelte/icons/plus";
  import AccountArt from "./AccountArt.svelte";
  import {
    accountUsername,
    matchesGithub,
    githubUsers,
    type Tools,
    type Library,
    type Profile,
    type Choices,
    type PickAccount,
  } from "./domain";
  let {
    lib,
    folderFilter,
    choices,
    tools,
    busy,
    canLogin,
    signIn,
    edit,
    pick,
    remove,
    addAccount,
    filter,
  }: {
    lib: Library;
    folderFilter: number;
    choices: Choices;
    tools: Tools | null;
    busy: boolean;
    canLogin: boolean;
    signIn: () => void;
    edit: (p?: Profile) => void;
    pick: PickAccount;
    remove: (p: Profile) => void;
    addAccount: () => void;
    filter: (p: Profile) => void;
  } = $props();
  const users = $derived(githubUsers(tools));
  const cards = $derived(
    [
      ...choices.profiles.map((p) => ({
        key: "saved:" + p.id,
        account: p,
        title: p.label,
        username: accountUsername(p),
        name: p.name,
        email: p.email,
        source: users.some((u) => matchesGithub(p, u))
          ? "GitHub"
          : p.preference?.host || "Commit identity",
        count: lib.repos.filter((r) => r.profileId === p.id).length,
      })),
      ...choices.github.map((user) => ({
        key: "github:" + user,
        account: user,
        title: user,
        username: user,
        name: "",
        email: "",
        source: "GitHub",
        count: 0,
      })),
      ...choices.local.map((id) => ({
        key: JSON.stringify([id.name, id.email]),
        account: id,
        title: id.source,
        username: id.username,
        name: id.name,
        email: id.email,
        source: "Commit identity",
        count: 0,
      })),
    ].map((card) => {
      const p =
        typeof card.account !== "string" && "id" in card.account
          ? card.account.preference
          : null;
      return {
        ...card,
        subtitle:
          card.username && card.username !== card.title
            ? (card.username.includes("@") ? "" : "@") + card.username
            : card.source,
        push:
          p?.transport === "ssh"
            ? "SSH · " + p.value
            : p
              ? "HTTPS · " + p.host
              : "Commit only",
      };
    }),
  );
  let expanded = $state(false);
  const warning = $derived(
    !tools
      ? "Checking local accounts…"
      : tools.discovery.status === "failed"
        ? "GitHub discovery failed. Refresh or add an account manually."
        : !canLogin
          ? "GitHub sign-in needs Git Credential Manager. You can still add an account manually."
          : "",
  );
</script>

<section class="accounts" aria-labelledby="accounts-title">
  <header>
    <h1 id="accounts-title">
      Git accounts <span class="count">{cards.length}</span>
    </h1>
    <div class="actions">
      {#if cards.length > 3}<button
          class="link"
          aria-expanded={expanded}
          onclick={() => (expanded = !expanded)}
          >{expanded ? "Show fewer" : "Show all " + cards.length}</button
        >{/if}
      <button disabled={busy} onclick={addAccount}><Plus />Add account</button>
    </div>
  </header>
  {#if cards.length}
    <div class="account-grid">
      {#each expanded ? cards : cards.slice(0, 3) as card (card.key)}
        <article
          class={[
            "account-card",
            {
              filtered:
                typeof card.account !== "string" &&
                "id" in card.account &&
                folderFilter === card.account.id,
            },
          ]}
        >
          <div class="card-head">
            <Avatar account={card.account} />
            <div class="grow">
              <h3 title={card.title} class="truncate">
                {card.username === card.title && !card.title.includes("@")
                  ? "@"
                  : ""}{card.title}
              </h3>
              <small class="truncate" title={card.subtitle}
                >{card.subtitle}</small
              >
            </div>
            {#if typeof card.account !== "string" && "id" in card.account}
              <Popover
                kind="more"
                title={"Actions for " + card.title}
                disabled={busy}
              >
                {#snippet trigger()}<More />{/snippet}
                {#snippet children(dismiss)}
                  <button
                    class="option"
                    aria-label={"Edit " + card.title}
                    onclick={() => {
                      dismiss();
                      edit(card.account as Profile);
                    }}><Pencil />Edit account</button
                  >
                  <button
                    class="option destructive"
                    aria-label={"Remove " + card.title}
                    onclick={() => {
                      dismiss();
                      remove(card.account as Profile);
                    }}><Trash2 />Remove account</button
                  >
                {/snippet}
              </Popover>
            {/if}
          </div>
          <div class="account-data">
            <div>
              <UserRound /><span
                title={card.name || "Commit name"}
                class="truncate">{card.name || "Commit name not set"}</span
              >
            </div>
            <div>
              <Mail /><span
                title={card.email || "Commit email"}
                class="truncate">{card.email || "Commit email not set"}</span
              >
            </div>
          </div>
          <div class="account-foot">
            {#if typeof card.account !== "string" && "id" in card.account}
              <span class="truncate" title={card.push}>{card.push}</span>
              {#if card.count}<button
                  class="link"
                  aria-pressed={folderFilter === card.account.id}
                  onclick={() => filter(card.account as Profile)}
                >
                  <Folder />{card.count}
                  {card.count === 1 ? "folder" : "folders"}
                </button>{:else}<span>No folders</span>{/if}
            {:else}
              <span
                >{typeof card.account === "string"
                  ? "Saved username"
                  : card.username
                    ? "Commit identity"
                    : "Username not set"}</span
              >
              <button
                class="link"
                disabled={busy}
                onclick={() => pick([], card.account)}
                >Use account<ArrowRight /></button
              >
            {/if}
          </div>
        </article>
      {/each}
    </div>
  {:else}
    <div class="start-panel">
      <AccountArt />
      <div class="grow">
        <h3>{tools ? "Add your first account" : "Looking for accounts…"}</h3>
        <small
          >Sign in or enter your Git details. You can add folders first.</small
        >
      </div>
      <div class="actions">
        {#if canLogin}<button disabled={busy} onclick={signIn}
            ><Github />Sign in with GitHub</button
          >{/if}
        <button class="link" disabled={busy} onclick={() => edit()}
          >Add manually</button
        >
      </div>
    </div>
  {/if}
  {#if warning}<small class="source-note">{warning}</small>{/if}
</section>
