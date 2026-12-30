<script lang="ts">
  import type { Profile, Tools, Transport } from "./domain";
  import Save from "@lucide/svelte/icons/save";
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
  let label = $state(original.label),
    name = $state(original.name),
    email = $state(original.email);
  let transport = $state<Transport | "none">(
    original.preference?.transport ?? "none",
  );
  let host = $state(original.preference?.host ?? ""),
    port = $state<number | undefined>(original.preference?.port ?? undefined),
    value = $state(original.preference?.value ?? "");
  let discovered = $derived(
    transport === "https" &&
      host.toLowerCase() === "github.com" &&
      (!port || port === 443)
      ? (tools?.discovery.labels ?? [])
      : [],
  );
  function submit(event: SubmitEvent) {
    event.preventDefault();
    save({
      id: original.id,
      label: label.trim(),
      name: name.trim(),
      email: email.trim(),
      preference:
        transport === "none"
          ? null
          : {
              transport,
              host: host.trim(),
              port: port ?? null,
              value: value.trim(),
            },
    });
  }
</script>

<form onsubmit={submit}>
  <h2>{original.id ? "Edit profile" : "New profile"}</h2>
  <p class="muted">
    Saving a profile leaves Git untouched until you select Apply.
  </p>
  <label
    >Profile label<input
      required
      maxlength="80"
      placeholder="Personal"
      bind:value={label}
    /></label
  >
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
  <label
    >Push preference<select
      bind:value={transport}
      onchange={() => {
        value = "";
        host = "";
        port = undefined;
      }}
    >
      <option value="none">Commit identity only</option><option value="https"
        >HTTPS username</option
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
          oninput={() => (value = "")}
        /></label
      >
      <label
        >Port<input
          type="number"
          min="1"
          max="65535"
          placeholder="Default"
          bind:value={port}
          oninput={() => (value = "")}
        /></label
      >
    </div>
    <label
      >{transport === "https" ? "Configured username" : "New SSH alias"}<input
        required
        autocomplete="off"
        placeholder={transport === "https" ? "Username only" : "work-alias"}
        list="labels"
        bind:value
      /></label
    >
    <datalist id="labels"
      >{#each discovered as item (item)}<option value={item}
        ></option>{/each}</datalist
    >
    <p class="muted">
      {transport === "https"
        ? "Use a username only. Never enter tokens or passwords. A helper may ignore this hint."
        : "Enter an existing alias or hostname. The SSH user, port and repository path stay the same."}
    </p>
    {#if discovered.length}<div class="actions">
        {#each discovered as item (item)}<button
            type="button"
            onclick={() => (value = item)}>{item}</button
          >{/each}
      </div>{/if}
  {/if}
  <footer>
    <button type="button" onclick={cancel} disabled={busy}>Cancel</button
    ><button class="primary" disabled={busy}
      ><Save size={16} /> Save profile</button
    >
  </footer>
</form>
