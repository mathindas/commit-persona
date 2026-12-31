<script lang="ts">
  import type { Profile, Tools, Transport } from "./domain";
  import { accountUsername, githubUsers } from "./domain";
  import Save from "@lucide/svelte/icons/save";
  import Github from "@lucide/svelte/icons/github";
  import Avatar from "./Avatar.svelte";
  import { untrack } from "svelte";
  let {
    profile,
    tools,
    save,
    cancel,
    busy,
  }: {
    profile: Profile;
    tools: Tools | null;
    save: (p: Profile) => void;
    cancel: () => void;
    busy: boolean;
  } = $props();
  const original = untrack(() => profile);
  let quick = $state(
    !original.id &&
      original.preference?.transport === "https" &&
      original.preference.host === "github.com",
  );
  let label = $state(original.label),
    username = $state(accountUsername(original)),
    name = $state(original.name),
    email = $state(original.email);
  let transport = $state<Transport | "none">(
    original.preference?.transport ?? "none",
  );
  let host = $state(original.preference?.host ?? ""),
    port = $state<number | undefined>(original.preference?.port ?? undefined),
    alias = $state(
      original.preference?.transport === "ssh" ? original.preference.value : "",
    );
  let discovered = $derived(
    transport === "https" &&
      host.trim().toLowerCase() === "github.com" &&
      (!port || port === 443)
      ? githubUsers(tools)
      : [],
  );
  function resetEndpoint() {
    alias = "";
    if (
      transport === "https" &&
      (original.preference?.transport === "https" ||
        discovered.includes(username))
    ) {
      username = "";
    }
  }
  function submit(event: SubmitEvent) {
    event.preventDefault();
    save({
      id: original.id,
      label: label.trim() || username.trim() || name.trim(),
      username: username.trim() || null,
      name: name.trim(),
      email: email.trim(),
      preference:
        transport === "none"
          ? null
          : {
              transport,
              host: host.trim(),
              port: port ?? null,
              value: transport === "https" ? username.trim() : alias.trim(),
            },
    });
  }
</script>

<div class="editor-head">
  {#if quick}<Avatar account={username} />{:else if original.id}<Avatar
      account={{ ...original, label: label || name || "?" }}
    />{/if}
  <div class="grow">
    <h2 id="dialog-title">{original.id ? "Edit account" : "Add account"}</h2>
    <small
      >{original.id
        ? "Apply changes to each folder when you’re ready."
        : "Git uses the commit name and email for new commits."}</small
    >
  </div>
</div>
<div class="dialog-body">
  <form id="profile-editor" onsubmit={submit}>
    <div class="pair">
      <label
        >Account label<input
          maxlength="80"
          placeholder={username || name || "Work or Personal"}
          bind:value={label}
        /></label
      >
      <label
        >Username<input
          required={transport === "https"}
          readonly={quick}
          maxlength="100"
          autocomplete="off"
          placeholder={transport === "https" ? "HTTPS username" : "Optional"}
          list="labels"
          bind:value={username}
        /></label
      >
      <datalist id="labels"
        >{#each discovered as item (item)}<option value={item}
          ></option>{/each}</datalist
      >
    </div>
    <div class="pair">
      <label
        >Commit name<input
          required
          placeholder="Alex Example"
          bind:value={name}
        /></label
      >
      <label
        >Commit email<input
          type="email"
          required
          placeholder="alex@example.test"
          bind:value={email}
        /></label
      >
    </div>
    {#if quick}
      <div class="linked">
        <Github size={21} />
        <div class="grow">
          <strong>@{username}</strong><small
            >GitHub · HTTPS username for pushes</small
          >
        </div>
        <button class="link" type="button" onclick={() => (quick = false)}
          >Edit settings</button
        >
      </div>
    {:else}
      <label
        >Push settings<select
          bind:value={transport}
          onchange={() => {
            resetEndpoint();
            host = "";
            port = undefined;
          }}
        >
          <option value="none">Keep existing push settings</option><option
            value="https">HTTPS username</option
          ><option value="ssh">SSH alias</option></select
        ></label
      >
      {#if transport !== "none"}
        <div class="pair host">
          <label
            >Current host or alias<input
              required
              placeholder="code.example.test"
              bind:value={host}
              oninput={resetEndpoint}
            /></label
          >
          <label
            >Port<input
              type="number"
              min="1"
              max="65535"
              placeholder="Default"
              bind:value={port}
              oninput={resetEndpoint}
            /></label
          >
        </div>
        {#if transport === "ssh"}
          <label
            >New SSH alias<input
              required
              autocomplete="off"
              placeholder="work-alias"
              bind:value={alias}
            /></label
          >
        {/if}
        <p class="muted">
          {transport === "https"
            ? "The username above is used for HTTPS pushes to this host. Never enter tokens or passwords."
            : "Enter an existing alias or hostname. The SSH user, port and repository path stay the same."}
        </p>
      {/if}
    {/if}
  </form>
</div>
<footer>
  <button type="button" onclick={cancel} disabled={busy}>Cancel</button><button
    form="profile-editor"
    type="submit"
    class="primary"
    disabled={busy}><Save size={16} /> Save account</button
  >
</footer>
