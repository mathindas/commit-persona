<script lang="ts">
  import { onMount, tick } from "svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import Settings2 from "@lucide/svelte/icons/settings-2";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import X from "@lucide/svelte/icons/x";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import GitBranch from "@lucide/svelte/icons/git-branch";
  import AlertCircle from "@lucide/svelte/icons/circle-alert";
  import ShieldCheck from "@lucide/svelte/icons/shield-check";
  import Moon from "@lucide/svelte/icons/moon";
  import Sun from "@lucide/svelte/icons/sun";
  import Github from "@lucide/svelte/icons/github";
  import UserRound from "@lucide/svelte/icons/user-round";
  import CheckCircle2 from "@lucide/svelte/icons/circle-check";
  import Accounts from "./Accounts.svelte";
  import ProfileEditor from "./ProfileEditor.svelte";
  import Folders from "./Folders.svelte";
  import Assignment from "./Assignment.svelte";
  import type {
    Tools,
    Profile,
    Library,
    Row,
    Progress,
    Outcome,
    PickAccount,
  } from "./domain";
  import {
    changesSince,
    accountChoices,
    editable,
    githubUsers,
    matchesGithub,
    discoveryText,
    message,
    nameOf,
  } from "./domain";
  import icon from "../icon.svg";
  type Modal =
    | "add"
    | "login"
    | "profile"
    | "configure"
    | "forget"
    | "remove"
    | "settings"
    | "github";
  let modal = $state<Modal | null>(null);
  let lib = $state<Library>({ version: 1, nextId: 1, profiles: [], repos: [] }),
    tools = $state<Tools | null>(null);
  let rows = $state<Record<number, Row>>({}),
    loading = $state(true),
    busy = $state(false),
    refreshing = $state(false);
  type Theme = "system" | "light" | "dark";
  const media = window.matchMedia("(prefers-color-scheme: dark)");
  const savedTheme = localStorage.getItem("appearance");
  let theme = $state<Theme>(
    savedTheme === "dark" || savedTheme === "light" ? savedTheme : "system",
  );
  let systemDark = $state(media.matches);
  const dark = $derived(theme === "dark" || (theme === "system" && systemDark));
  $effect(() => {
    document.documentElement.dataset.theme = dark ? "dark" : "light";
    localStorage.setItem("appearance", theme);
  });
  let canLogin = $derived(
    !!tools && !["unsupported", "unavailable"].includes(tools.discovery.status),
  );

  const choices = $derived(accountChoices(lib, tools, rows));
  let folderFilter = $state(0),
    checked = $state<number[]>([]),
    targets = $state<number[]>([]),
    adding = $state(false);
  let folders = $state<Folders>();
  let total = $state(0),
    queued: number[] = [];
  let failedAdds = $state<[string, string][]>([]);
  let problem = $state(""),
    fatal = $state(""),
    notice = $state(""),
    count = $state(0),
    timing = $state(""),
    last = $state("");

  let dialog: HTMLDialogElement;
  $effect(() => {
    if (!notice) return;
    const id = window.setTimeout(() => (notice = ""), 5500);
    return () => window.clearTimeout(id);
  });
  let profile = $state<Profile>({
    id: 0,
    label: "",
    name: "",
    email: "",
    preference: null,
  });

  let repoId = $state(0);
  let repo = $derived(lib.repos.find((r) => r.id === repoId));
  let refs = $derived(lib.repos.filter((r) => r.profileId === profile.id));
  const targetRepos = $derived(lib.repos.filter((r) => targets.includes(r.id)));
  let generation = 0,
    accountRevision = 0;
  const revisions: Record<number, number> = {};
  async function refresh(ids: number[] | null = null) {
    if (refreshing) {
      if (ids) queued.push(...ids);
      return;
    }
    total = ids?.length ?? lib.repos.length;
    refreshing = true;
    count = 0;
    if (!ids) {
      problem = "";
      notice = "";
    }
    const cycle = ++generation,
      checking = accountRevision,
      expected = { ...revisions };
    const progress = new Channel<Progress>();
    progress.onmessage = (ev) => {
      if (cycle !== generation) return;
      if (ev.type === "tools" && checking === accountRevision) tools = ev.tools;
      if (ev.type === "row") {
        count++;
        if (expected[ev.id] === revisions[ev.id]) {
          const changes = changesSince(rows[ev.id]?.snapshot, ev.snapshot);
          rows[ev.id] = { ...ev, changes };
        }
      }
      if (ev.type === "done") {
        last = new Date().toLocaleTimeString([], {
          hour: "2-digit",
          minute: "2-digit",
        });
        timing = ev.ms + " ms · " + ev.peak + " concurrent workers";
      }
    };
    try {
      await invoke("refresh", { progress, ids });
    } catch (e) {
      problem = message(e);
    } finally {
      refreshing = false;
      const pending = new Set(queued.splice(0));
      const remaining = lib.repos
        .filter((r) => pending.has(r.id))
        .map((r) => r.id);
      if (remaining.length) void refresh(remaining);
    }
  }
  onMount(() => {
    const changed = () => {
      systemDark = media.matches;
    };
    media.addEventListener("change", changed);
    void init();
    return () => media.removeEventListener("change", changed);
  });
  async function init() {
    try {
      lib = await invoke<Library>("load_library");
      void refresh();
    } catch (e) {
      fatal = message(e);
    } finally {
      loading = false;
    }
  }
  async function task(action: () => Promise<void>) {
    if (busy) return;
    problem = "";
    notice = "";
    busy = true;
    try {
      await action();
    } catch (e) {
      problem = message(e);
    } finally {
      busy = false;
    }
  }
  function show(m: Modal) {
    modal = m;
    problem = "";
    notice = "";
    void tick().then(() => {
      if (!dialog.open) dialog.showModal();
      dialog.querySelector(".dialog-body")?.scrollTo(0, 0);
      const heading = dialog.querySelector("h2");
      if (heading) {
        heading.tabIndex = -1;
        heading.focus({ preventScroll: true });
      }
    });
  }
  function close() {
    dialog.close();
    modal = null;
    targets = [];
    problem = "";
  }

  function uniqueLabel(user: string) {
    let label = user.slice(0, 80);
    let suffix = 2;
    while (
      lib.profiles.some((p) => p.label.toLowerCase() === label.toLowerCase())
    ) {
      label = user.slice(0, 70) + " " + suffix++;
    }
    return label;
  }

  function addAccount() {
    if (canLogin) show("add");
    else edit();
  }
  function configure(p: Profile) {
    if (
      targetRepos.length !== targets.length ||
      targetRepos.some((r) => !editable(rows[r.id]))
    ) {
      close();
      problem =
        "A selected folder is unavailable. Refresh and check the selection.";
      return;
    }
    profile = p;
    show("configure");
  }
  const pick: PickAccount = (ids, account) => {
    targets = [...ids];
    if (account === null) {
      addAccount();
      return;
    }
    if (typeof account === "string") {
      useGithub(account);
      return;
    }
    if ("id" in account) {
      configure(account);
      return;
    }
    const { name, email, username } = account;
    const draft = {
      id: 0,
      label: uniqueLabel(username || name || email),
      username,
      name,
      email,
      preference: null,
    };
    if (ids.length && name && email) configure(draft);
    else edit(draft);
  };
  function useGithub(user: string) {
    const existing = lib.profiles.find((p) => matchesGithub(p, user));
    if (existing) {
      if (targets.length) configure(existing);
      else edit(existing);
      return;
    }
    edit({
      id: 0,
      label: uniqueLabel(user),
      username: user,
      name: "",
      email: "",
      preference: {
        transport: "https",
        host: "github.com",
        port: null,
        value: user,
      },
    });
  }
  let cancelling = $state(false);
  async function signIn() {
    if (busy || !tools || !canLogin) return;
    const before = githubUsers(tools).map((u) => u.toLowerCase());
    show("login");
    cancelling = false;
    busy = true;
    try {
      const discovery = await invoke<Tools["discovery"]>("github_login");
      if (cancelling) {
        close();
        return;
      }
      ++accountRevision;
      tools = { ...tools, discovery };
      const added = githubUsers(tools).filter(
        (u) => !before.includes(u.toLowerCase()),
      );
      if (added.length === 1) {
        useGithub(added[0]);
      } else if (githubUsers(tools).length) {
        show("github");
      } else {
        edit();
        problem =
          "No GitHub username was returned. Enter your account details manually.";
      }
    } catch (e) {
      close();
      if (e !== "cancelled")
        problem =
          e === "timeout"
            ? "Sign-in timed out. Try again or add an account manually."
            : message(e);
    } finally {
      busy = false;
    }
  }
  async function cancelLogin() {
    if (cancelling || modal !== "login") return;
    cancelling = true;
    try {
      await invoke("cancel_login");
    } catch (e) {
      if (modal !== "login") return;
      cancelling = false;
      problem = message(e);
    }
  }
  function edit(p?: Profile) {
    profile = p ?? { id: 0, label: "", name: "", email: "", preference: null };
    show("profile");
  }

  async function saveProfile(p: Profile) {
    lib = await invoke<Library>("save_profile", { profile: p });
    const saved = lib.profiles.find((v) =>
      p.id ? v.id === p.id : v.label === p.label,
    );
    if (!saved) throw "invalid";
    return saved;
  }
  function save(p: Profile) {
    void task(async () => {
      const saved = await saveProfile(p);
      if (targets.length) {
        configure(saved);
        return;
      }
      close();
      notice = p.id
        ? "Account updated. Existing Git settings are unchanged."
        : "Account saved. You can now select it for any folder.";
    });
  }
  function add() {
    void task(async () => {
      adding = true;
      failedAdds = [];
      try {
        const data = await invoke<{
          library: Library;
          ids: number[];
          failures: [string, string][];
        } | null>("add_folder");
        if (!data) return;
        lib = data.library;
        failedAdds = data.failures;
        if (data.ids.length) {
          folders?.focusFolders(data.ids[0], 0, data.ids.length);
          if (data.ids.length > 1) checked = [...data.ids];
          void refresh(data.ids);
        }
      } finally {
        adding = false;
      }
    });
  }
  function startWrite(id: number) {
    revisions[id] = (revisions[id] ?? 0) + 1;
  }
  async function finish(results: Record<number, Outcome>) {
    const retry: number[] = [];
    for (const id of targets) {
      const result = results[id];
      if (result)
        rows[id] = {
          snapshot: result.snapshot,
          error: result.inspectionError,
          ms: 0,
        };
      if (!result?.saved) retry.push(id);
    }
    checked = retry;
    folderFilter = 0;
    lib = await invoke("load_library");
    if (retry.length) void refresh(retry);
  }
  function remove() {
    void task(async () => {
      if (modal === "forget") {
        lib = await invoke("forget_repo", { id: repoId });
        revisions[repoId] = (revisions[repoId] ?? 0) + 1;
        delete rows[repoId];
      } else
        lib = await invoke("remove_profile", {
          id: profile.id,
          references: refs.map((r) => r.id),
        });
      close();
      checked = checked.filter((id) => lib.repos.some((r) => r.id === id));
      notice = "Removed from the library. Git settings are unchanged.";
    });
  }
</script>

{#snippet labels()}
  {#if tools}
    {#each tools.discovery.labels as label (label)}
      <div class="label-line">
        <UserRound size={14} /><span
          >{label}<small
            >{label.toLowerCase() === "oauth2"
              ? "Credential label"
              : "Discovered account"} · github.com</small
          ></span
        >
      </div>
    {:else}<small>GitHub.com · {discoveryText[tools.discovery.status]}</small
      >{/each}
  {/if}
{/snippet}
<div class="top">
  <div class="bar">
    <div class="brand">
      <img src={icon} alt="" width="34" height="34" />Commit Persona
    </div>

    <div class="tools">
      <button
        class="link git-status"
        onclick={() => show("settings")}
        aria-label="View Git setup"
      >
        <span class={["dot", { online: !!tools?.version }]}></span>
        {tools?.version
          ? "Git " + tools.version
          : tools
            ? "Git unavailable"
            : "Checking Git…"}
      </button>
      <button
        class="icon"
        title="Refresh All"
        aria-label={refreshing ? "Refreshing" : "Refresh All"}
        disabled={refreshing || !!fatal || busy || loading}
        onclick={() => refresh()}
        ><RefreshCw class={refreshing ? "spin" : ""} /><span
          class="refresh-label">Refresh</span
        ></button
      >
      <button
        class="icon"
        aria-label={dark ? "Switch to light mode" : "Switch to dark mode"}
        title={dark ? "Switch to light mode" : "Switch to dark mode"}
        onclick={() => (theme = dark ? "light" : "dark")}
        >{#if dark}<Sun />{:else}<Moon />{/if}</button
      >
      <button
        class="icon"
        aria-label="Settings"
        title="Settings"
        onclick={() => show("settings")}><Settings2 /></button
      >
    </div>
  </div>
</div>
<main>
  {#if !modal && (problem || fatal)}<div class="error" role="alert">
      <AlertCircle />{problem || fatal}
    </div>{/if}
  {#if notice}<div class="notice" role="status">
      <CheckCircle2 />{notice}<button
        class="icon"
        aria-label="Dismiss"
        onclick={() => (notice = "")}><X /></button
      >
    </div>{/if}
  {#if loading}<p role="status">Opening library…</p>
  {:else if !fatal}
    <Accounts
      {lib}
      {folderFilter}
      {tools}
      {choices}
      {canLogin}
      {signIn}
      {busy}
      {edit}
      {pick}
      {addAccount}
      remove={(p) => {
        profile = p;
        show("remove");
      }}
      filter={(p) =>
        folders?.focusFolders(undefined, folderFilter === p.id ? 0 : p.id)}
    />
    {#if failedAdds.length}
      <div class="error add-errors" role="alert">
        <div class="grow">
          {#each failedAdds as failure, i (i)}<div>
              {failure[0]} · {message(failure[1])}
            </div>{/each}
        </div>
        <button
          class="icon"
          aria-label="Dismiss folder errors"
          onclick={() => (failedAdds = [])}><X /></button
        >
      </div>
    {/if}
    <Folders
      bind:this={folders}
      {lib}
      {rows}
      {busy}
      {adding}
      {choices}
      {pick}
      {add}
      {refreshing}
      {last}
      {count}
      {total}
      {timing}
      bind:checked
      bind:folderFilter
      forget={(r) => {
        repoId = r.id;
        show("forget");
      }}
    />
  {/if}
</main>
<dialog
  bind:this={dialog}
  aria-labelledby="dialog-title"
  oncancel={(e) => {
    if (busy) {
      e.preventDefault();
      if (modal === "login") void cancelLogin();
    } else close();
  }}
>
  <button
    class="icon dismiss"
    disabled={busy && modal !== "login"}
    aria-label="Close"
    onclick={() => (modal === "login" ? cancelLogin() : close())}><X /></button
  >
  {#if modal === "add"}
    <h2 id="dialog-title">Add account</h2>
    <div class="dialog-body">
      <p class="muted">Choose how to set up your Git identity.</p>
      <button class="pick" onclick={signIn}
        ><Github /><span class="grow"
          ><strong>Sign in with GitHub</strong><small
            >Open your browser with Git Credential Manager.</small
          ></span
        ><ChevronRight /></button
      >
      <button class="pick" onclick={() => edit()}
        ><UserRound /><span class="grow"
          ><strong>Add manually</strong><small
            >Use commit details, an HTTPS username or an SSH alias.</small
          ></span
        ><ChevronRight /></button
      >
    </div>
  {:else if modal === "login"}
    <h2 id="dialog-title">Sign in with GitHub</h2>
    <div class="dialog-body">
      <p>
        Finish signing in through your browser. Git Credential Manager handles
        your credentials.
      </p>
      <div class="inset waiting" role="status">
        <RefreshCw class="spin" />Waiting for GitHub…
      </div>
    </div>
    <footer>
      <button disabled={cancelling} onclick={cancelLogin}>Cancel sign-in</button
      >
    </footer>
  {:else if modal === "profile"}
    <ProfileEditor {profile} {tools} {save} cancel={close} {busy} />
  {:else if modal === "remove" || modal === "forget"}
    <h2 id="dialog-title">
      Remove {modal === "remove"
        ? profile.label
        : repo
          ? nameOf(repo)
          : "repository"}?
    </h2>
    <div class="dialog-body">
      <p>
        This removes the entry from the app. Git settings and saved credentials
        stay on your computer.
      </p>
      {#if modal === "remove" && refs.length}<strong
          >These repositories will be unassigned</strong
        >{#each refs as r (r.id)}<small>{r.path}</small>{/each}{/if}
    </div>
    <footer>
      <button disabled={busy} onclick={close}>Cancel</button><button
        class="danger"
        disabled={busy}
        onclick={remove}>Remove</button
      >
    </footer>
  {:else if modal === "github"}
    <h2 id="dialog-title">Choose a GitHub username</h2>
    <div class="dialog-body">
      {#each githubUsers(tools) as user (user)}
        <button class="pick" onclick={() => useGithub(user)}
          ><Github />@{user}<ChevronRight /></button
        >
      {/each}
    </div>
  {:else if modal === "configure"}
    {#key profile.id}
      <Assignment
        repos={targetRepos}
        {rows}
        {profile}
        {choices}
        {pick}
        create={saveProfile}
        bind:busy
        {startWrite}
        {finish}
        {close}
      />
    {/key}
  {:else if modal === "settings"}
    <h2 id="dialog-title">Settings</h2>
    <div class="dialog-body">
      <article class="appearance">
        <h3>
          {#if dark}<Moon />{:else}<Sun />{/if}Appearance
        </h3>
        <div class="tabs">
          {#each ["system", "light", "dark"] as option (option)}<button
              aria-pressed={theme === option}
              class={{ chosen: theme === option }}
              onclick={() => (theme = option as Theme)}
              >{option[0].toUpperCase() + option.slice(1)}</button
            >{/each}
        </div>
      </article>
      <article>
        <h3><GitBranch />Git installation</h3>
        <p>{tools?.version ?? "Unknown"}</p>
        <small>{tools?.location}</small>
        <div class="overline">Default credential helper</div>
        {tools?.helper ?? "Unknown"}
      </article>
      <article>
        <h3><UserRound />Git Credential Manager · GitHub.com</h3>
        <div class="labels">{@render labels()}</div>
        <p class="muted">
          Only local HTTPS account metadata is listed. Other hosts support
          manual preferences. Stored labels do not verify authentication or push
          access.
        </p>
      </article>
      <article>
        <h3><ShieldCheck />Local operation</h3>
        <p class="muted">
          Refresh reads Git configuration without fetching, committing or
          pushing. Apply writes repository settings after preview.
        </p>
        <small>{timing || "No completed refresh"}</small>
        {#if lib.repos.length}
          <details class="diagnostics">
            <summary>Inspection times by folder</summary>
            {#each lib.repos as r (r.id)}{#if rows[r.id]}<small
                  >{nameOf(r)} · {rows[r.id].ms} ms · {rows[r.id].error ??
                    "OK"}</small
                >{/if}{/each}
          </details>
        {/if}
      </article>
    </div>
  {/if}
  {#if modal && problem}<div class="error dialog-error" role="alert">
      {problem}
    </div>{/if}
</dialog>
