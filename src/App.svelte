<script lang="ts">
  import { onMount, tick } from "svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import FolderGit2 from "@lucide/svelte/icons/folder-git-2";
  import Users from "@lucide/svelte/icons/users";
  import Settings2 from "@lucide/svelte/icons/settings-2";
  import FolderPlus from "@lucide/svelte/icons/folder-plus";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import Plus from "@lucide/svelte/icons/plus";
  import Search from "@lucide/svelte/icons/search";
  import X from "@lucide/svelte/icons/x";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import GitBranch from "@lucide/svelte/icons/git-branch";
  import ArrowRight from "@lucide/svelte/icons/arrow-right";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import Pencil from "@lucide/svelte/icons/pencil";
  import Check from "@lucide/svelte/icons/check";
  import AlertCircle from "@lucide/svelte/icons/circle-alert";
  import ShieldCheck from "@lucide/svelte/icons/shield-check";
  import HardDrive from "@lucide/svelte/icons/hard-drive";
  import UserRound from "@lucide/svelte/icons/user-round";
  import CheckCircle2 from "@lucide/svelte/icons/circle-check";
  import Illustration from "./Illustration.svelte";
  import ProfileEditor from "./ProfileEditor.svelte";
  import type {
    Tools,
    Profile,
    Library,
    Repo,
    Row,
    Progress,
    Preview,
    Outcome,
  } from "./domain";
  import {
    address,
    changesSince,
    identity,
    account,
    issueText,
    discoveryText,
    message,
    nameOf,
    scoped,
    selected,
    status,
  } from "./domain";
  import icon from "../icon.svg";

  type Page = "Repositories" | "Profiles" | "Git setup";
  type Modal =
    "profile" | "configure" | "preview" | "outcome" | "forget" | "remove";
  let page = $state<Page>("Repositories"),
    modal = $state<Modal | null>(null);
  let lib = $state<Library>({ version: 1, nextId: 1, profiles: [], repos: [] }),
    tools = $state<Tools | null>(null);
  let rows = $state<Record<number, Row>>({}),
    loading = $state(true),
    busy = $state(false),
    refreshing = $state(false);
  let problem = $state(""),
    fatal = $state(""),
    notice = $state(""),
    count = $state(0),
    timing = $state(""),
    last = $state("");
  let query = $state(""),
    filter = $state("All");
  let dialog: HTMLDialogElement;
  let profile = $state<Profile>({
    id: 0,
    label: "",
    name: "",
    email: "",
    preference: null,
  });
  let repoId = $state(0),
    profileId = $state(0),
    remote = $state(""),
    push = $state(false);
  let preview = $state<Preview | null>(null),
    result = $state<Outcome | null>(null);
  let repo = $derived(lib.repos.find((r) => r.id === repoId));
  let snapshot = $derived(rows[repoId]?.snapshot);
  let current = $derived(snapshot?.remotes.find((r) => r.name === remote));
  let choice = $derived(lib.profiles.find((p) => p.id === profileId));
  let canPush = $derived(scoped(current, choice?.preference));
  let refs = $derived(lib.repos.filter((r) => r.profileId === profile.id));
  const profileOf = (r: Repo) => lib.profiles.find((p) => p.id === r.profileId);
  const stateOf = (r: Repo) => status(r, rows[r.id], profileOf(r));
  const attention = (r: Repo) =>
    !!rows[r.id]?.changes?.length ||
    [
      "Drift detected",
      "Inspection failed",
      "Remote missing",
      "Read-only",
    ].includes(stateOf(r));
  let flagged = $derived(lib.repos.filter(attention).length);
  let visible = $derived(
    lib.repos.filter((r) => {
      const match = (
        r.path +
        " " +
        (profileOf(r)?.label ?? "") +
        " " +
        (rows[r.id]?.snapshot?.author?.email ?? "")
      )
        .toLowerCase()
        .includes(query.trim().toLowerCase());
      return (
        match &&
        (filter === "All" ||
          (filter === "Needs attention" ? attention(r) : stateOf(r) === filter))
      );
    }),
  );
  const prior = $derived(
    preview?.current.remotes.find((r) => r.name === preview?.remote),
  );
  const cards = $derived(
    visible.map((r) => {
      const row = rows[r.id],
        s = row?.snapshot;
      return {
        r,
        row,
        s,
        m: s ? selected(s, r) : undefined,
        state: stateOf(r),
      };
    }),
  );
  let generation = 0,
    again = false;
  const revisions: Record<number, number> = {};
  async function refresh() {
    if (refreshing) {
      again = true;
      return;
    }
    refreshing = true;
    count = 0;
    problem = "";
    notice = "";
    const cycle = ++generation,
      expected = { ...revisions };
    const progress = new Channel<Progress>();
    progress.onmessage = (ev) => {
      if (cycle !== generation) return;
      if (ev.type === "tools") tools = ev.tools;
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
      await invoke("refresh", { progress });
    } catch (e) {
      problem = message(e);
    } finally {
      refreshing = false;
      if (again) {
        again = false;
        void refresh();
      }
    }
  }
  onMount(() => {
    void init();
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
      dialog.scrollTop = 0;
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
    problem = "";
  }
  function edit(p?: Profile) {
    profile = p ?? { id: 0, label: "", name: "", email: "", preference: null };
    show("profile");
  }
  function save(p: Profile) {
    void task(async () => {
      lib = await invoke("save_profile", { profile: p });
      close();
      notice = "Profile saved. Apply it to a repository when ready.";
    });
  }
  function add() {
    void task(async () => {
      const data = await invoke<Library | null>("add_folder");
      if (data) {
        lib = data;
        query = "";
        filter = "All";
        page = "Repositories";
        void refresh();
      }
    });
  }
  function configure(r: Repo) {
    const s = rows[r.id]?.snapshot;
    repoId = r.id;
    profileId = r.profileId ?? lib.profiles[0]?.id ?? 0;
    remote = s ? (selected(s, r)?.name ?? s.remotes[0]?.name ?? "") : "";
    push = r.push && remote === r.remote;
    show("configure");
  }
  function review() {
    void task(async () => {
      preview = await invoke("preview", {
        selection: {
          repoId,
          profileId,
          remote: remote || null,
          push: push && canPush,
        },
      });
      show("preview");
    });
  }
  function apply() {
    void task(async () => {
      revisions[repoId] = (revisions[repoId] ?? 0) + 1;
      try {
        result = await invoke<Outcome>("apply", { ticket: preview?.ticket });
        rows[repoId] = {
          snapshot: result.snapshot,
          error: result.inspectionError,
          ms: 0,
        };
        if (result.saved) lib = await invoke("load_library");
        show("outcome");
      } catch (e) {
        show("configure");
        void refresh();
        throw e;
      }
    });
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
      notice = "Removed from the library. Git settings are unchanged.";
    });
  }
</script>

<svelte:head><title>Git Identity Manager</title></svelte:head>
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
<aside>
  <div class="brand">
    <img src={icon} alt="" width="38" height="38" /><span
      >Git Identity<br />Manager</span
    >
  </div>
  <nav aria-label="Workspace">
    {#each ["Repositories", "Profiles", "Git setup"] as item, i (item)}
      <button
        class={{ active: page === item }}
        aria-current={page === item ? "page" : undefined}
        onclick={() => {
          page = item as Page;
          problem = "";
          notice = "";
        }}
      >
        {#if i === 0}<FolderGit2 />{:else if i === 1}<Users />{:else}<Settings2
          />{/if}{item}
        {#if i < 2}<span class="count"
            >{i === 0 ? lib.repos.length : lib.profiles.length}</span
          >{/if}
      </button>
    {/each}
  </nav>
  <div class="environment">
    <div class="overline">Local environment</div>
    <div class="git">
      <span class={["dot", { online: !!tools?.version }]}></span>Git {tools?.version ??
        (refreshing ? "checking…" : "unavailable")}
    </div>
    <small>{tools?.helper ?? "No default helper detected"}</small>
    <div class="labels">{@render labels()}</div>
  </div>
  <div class="local"><HardDrive size={15} />Stored on this device</div>
</aside>
<main>
  <header>
    <div>
      <h1>{page}</h1>
      <p class="muted">
        {page === "Repositories"
          ? "Inspect commit identities and push destinations."
          : page === "Profiles"
            ? "Reuse commit details and push preferences."
            : "Local tools and account discovery."}
      </p>
    </div>
    <div class="actions">
      {#if page === "Profiles"}<button
          class="primary"
          disabled={!!fatal}
          onclick={() => edit()}><Plus />New profile</button
        >
      {:else}
        <button
          onclick={() => refresh()}
          disabled={refreshing || !!fatal || busy}
          ><RefreshCw class={refreshing ? "spin" : ""} />{refreshing
            ? "Refreshing"
            : "Refresh All"}</button
        >
        {#if page === "Repositories"}<button
            class="primary"
            disabled={busy || !!fatal}
            onclick={add}><FolderPlus />Add Folder</button
          >{/if}
      {/if}
    </div>
  </header>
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
    {#if page === "Repositories"}
      {#if lib.repos.length}
        <div class="toolbar">
          <div class="tabs">
            {#each ["All", "Needs attention", "Unassigned"] as tab (tab)}
              <button
                class={{ chosen: filter === tab }}
                aria-pressed={filter === tab}
                onclick={() => (filter = tab)}
                >{tab}{#if tab === "Needs attention" && flagged}<b>{flagged}</b
                  >{/if}</button
              >
            {/each}
          </div>
          <label class="search"
            ><Search /><input
              type="search"
              aria-label="Search repositories"
              placeholder="Search repositories"
              bind:value={query}
            /></label
          >
        </div>
        <div class="summary" role="status">
          <span
            >{visible.length}
            {visible.length === 1 ? "repository" : "repositories"}</span
          ><span title={timing}
            >{refreshing
              ? "Inspecting " + count + " of " + lib.repos.length
              : last
                ? "Last refreshed " + last
                : ""}</span
          >
        </div>
        {#each cards as { r, row, s, m, state } (r.id)}
          <article class="repo">
            <div class="repo-top">
              <div class="folder"><FolderGit2 /></div>
              <div class="grow">
                <h3>{nameOf(r)}</h3>
                <small title={r.path} class="truncate">{r.path}</small>
              </div>
              <span
                class={[
                  "badge",
                  { warn: attention(r), good: state === "Matches profile" },
                ]}>{state === "Matches profile" ? "✓ " : ""}{state}</span
              >
              <button disabled={!s || busy} onclick={() => configure(r)}
                >Configure<ChevronRight /></button
              >
              <button
                class="icon"
                aria-label={"Remove " + nameOf(r)}
                onclick={() => {
                  repoId = r.id;
                  show("forget");
                }}><Trash2 /></button
              >
            </div>
            {#if row?.error}<div class="error">{message(row.error)}</div>
            {:else if s}
              {#if row.changes?.length}
                <div class="change-note">
                  Changed since last inspection · {row.changes.join(", ")}
                </div>
              {/if}
              <div class="details">
                <div>
                  <div class="overline">Profile</div>
                  <strong>{profileOf(r)?.label ?? "Unassigned"}</strong><small
                    >{r.push
                      ? "Identity + push"
                      : "Commit identity only"}</small
                  >
                </div>
                <div>
                  <div class="overline">Commit identity</div>
                  <strong>{s.author?.name ?? "Unknown"}</strong><small
                    >{s.author?.email ?? "Unknown"}</small
                  >
                  {#if identity(s.author) !== identity(s.committer)}<small
                      >Committer · {identity(s.committer)}</small
                    >{/if}
                </div>
                <div>
                  <div class="overline">
                    Push destination {m ? "· " + m.name : ""}
                  </div>
                  <strong class="mono"
                    >{m
                      ? m.push.map(address).join(", ") || "Unknown"
                      : r.remote
                        ? "Remote missing"
                        : "No remote"}</strong
                  ><small>{account(m)}</small>
                  {#if m?.issue}<small class="warning"
                      >{issueText[m.issue]}</small
                    >{/if}
                </div>
              </div>
            {/if}
          </article>
        {:else}<div class="empty">
            <h2>No matching repositories</h2>
            <button
              onclick={() => {
                query = "";
                filter = "All";
              }}>Clear filters</button
            >
          </div>{/each}
      {:else}
        <section class="empty">
          <Illustration />
          <h2>Add your first repository</h2>
          <p>
            Choose a local Git folder or any folder inside it to see which
            identity Git uses.
          </p>
          <button class="primary" disabled={busy} onclick={add}
            ><FolderPlus />Add Folder</button
          >
        </section>
        <div class="tip">
          <div class="folder"><Users /></div>
          <div class="grow">
            <h3>Use more than one Git identity?</h3>
            <small
              >Save a personal or work profile and reuse it across repositories.</small
            >
          </div>
          <button
            class="plain"
            onclick={() => (lib.profiles.length ? (page = "Profiles") : edit())}
            >{lib.profiles.length
              ? "View profiles"
              : "Create profile"}<ArrowRight /></button
          >
        </div>
      {/if}
    {:else if page === "Profiles"}
      <div class="profiles">
        {#each lib.profiles as p (p.id)}
          <article>
            <div class="repo-top">
              <div class="avatar">{p.label[0].toUpperCase()}</div>
              <h3 class="grow">{p.label}</h3>
              <button
                class="icon"
                aria-label={"Edit " + p.label}
                onclick={() => edit(p)}><Pencil /></button
              ><button
                class="icon"
                aria-label={"Remove " + p.label}
                onclick={() => {
                  profile = p;
                  show("remove");
                }}><Trash2 /></button
              >
            </div>
            <div class="overline">Commit identity</div>
            <strong>{p.name}</strong><small>{p.email}</small>
            <div class="overline">Push preference</div>
            {#if p.preference}{p.preference.transport.toUpperCase()} · {p
                .preference.host}{p.preference.port
                ? ":" + p.preference.port
                : ""} → {p.preference.value}{:else}None{/if}
            <small class="usage"
              >Assigned to {lib.repos.filter((r) => r.profileId === p.id)
                .length} repositories</small
            >
          </article>
        {:else}<section class="empty">
            <div class="avatar"><Users /></div>
            <h2>Create a profile</h2>
            <p>
              Start with a commit name and email. Add a host preference whenever
              you need one.
            </p>
            <button class="primary" onclick={() => edit()}
              ><Plus />New profile</button
            >
          </section>{/each}
      </div>
    {:else}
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
        {#each lib.repos as r (r.id)}{#if rows[r.id]}<small
              >{nameOf(r)} · {rows[r.id].ms} ms · {rows[r.id].error ??
                "OK"}</small
            >{/if}{/each}
      </article>
    {/if}
  {/if}
</main>
<dialog
  bind:this={dialog}
  aria-label="Repository and profile settings"
  oncancel={(e) => {
    if (busy) e.preventDefault();
    else close();
  }}
>
  <button
    class="icon dismiss"
    disabled={busy}
    aria-label="Close"
    onclick={close}><X /></button
  >
  {#if modal === "profile"}
    <ProfileEditor {profile} {tools} {save} cancel={close} {busy} />
  {:else if modal === "remove" || modal === "forget"}
    <h2>
      Remove {modal === "remove"
        ? profile.label
        : repo
          ? nameOf(repo)
          : "repository"}?
    </h2>
    <p>
      Only the app record will be removed. Existing Git settings stay in place.
    </p>
    {#if modal === "remove" && refs.length}<strong
        >These repositories will be unassigned</strong
      >{#each refs as r (r.id)}<small>{r.path}</small>{/each}{/if}
    <footer>
      <button onclick={close}>Cancel</button><button
        class="danger"
        disabled={busy}
        onclick={remove}>Remove</button
      >
    </footer>
  {:else if modal === "configure" && repo && !snapshot}
    <h2>{nameOf(repo)}</h2>
    <p>{message(rows[repoId]?.error)}</p>
  {:else if modal === "configure" && repo && snapshot}
    <h2>{nameOf(repo)}</h2>
    <small>{repo.path}</small>
    <div class="inset">
      <div class="overline">Commit identity</div>
      <strong>{identity(snapshot.author)}</strong>
      <small>Committer · {identity(snapshot.committer)}</small>
      <small
        >user.name · {snapshot.nameSource ?? "Unknown"} &nbsp; user.email · {snapshot.emailSource ??
          "Unknown"}</small
      >
    </div>
    {#if snapshot.shared || snapshot.identityLocked}<div class="error">
        {snapshot.shared
          ? message("shared")
          : "Multiple or included local identity settings are read-only."}
      </div>{/if}
    {#if snapshot.hiddenRemotes}<p class="warning">
        Some remote names are unsupported and hidden.
      </p>{/if}
    {#if snapshot.remotes.length}
      <label
        >Remote<select bind:value={remote} onchange={() => (push = false)}
          >{#each snapshot.remotes as r (r.name)}<option value={r.name}
              >{r.name}</option
            >{/each}</select
        ></label
      >
      <small
        >Branch · {snapshot.branch ?? "Detached"} &nbsp; Default push remote · {snapshot.defaultRemote ??
          "Unknown"}</small
      >
      {#if current}
        <div class="inset">
          {#each current.fetch as end, i (i)}<small
              >Fetch · {address(end)}</small
            >{/each}
          <div class="overline">
            Push destination {current.dedicated ? "· Dedicated" : ""}
          </div>
          {#each current.push as end, i (i)}<div class="mono">
              {address(end)}
            </div>{/each}
          <small>{account(current)}</small>
          {#if current.helper}<small>Helper · {current.helper}</small>{/if}
          {#if current.issue}<p class="warning">
              {issueText[current.issue]}
            </p>{/if}
        </div>
      {/if}
    {:else}<p class="muted">
        No remotes. You can still set a commit identity.
      </p>{/if}
    {#if lib.profiles.length}
      <label
        >Profile<select bind:value={profileId} onchange={() => (push = false)}
          >{#each lib.profiles as p (p.id)}<option value={p.id}
              >{p.label} · {p.email}</option
            >{/each}</select
        ></label
      >
      {#if choice?.preference}
        <label class="check"
          ><input
            type="checkbox"
            disabled={!canPush}
            checked={push && canPush}
            onchange={(e) => (push = e.currentTarget.checked)}
          />Also configure push for {remote || "this remote"} · {choice
            .preference.value}</label
        >
        {#if !canPush}<small
            >Push unavailable. Check transport, source host, explicit port and
            remote warnings.</small
          >{/if}
      {/if}
      {#if !push || !canPush}<small
          >Commit identity only. Push settings will stay unchanged.</small
        >{/if}
      <footer>
        <button disabled={busy} onclick={close}>Cancel</button><button
          class="primary"
          disabled={busy || snapshot.shared || snapshot.identityLocked}
          onclick={review}
          >{busy ? "Inspecting…" : "Preview changes"}<ArrowRight /></button
        >
      </footer>
    {:else}<footer>
        <button class="primary" onclick={() => edit()}
          >Create a profile<ArrowRight /></button
        >
      </footer>{/if}
  {:else if modal === "preview" && preview && repo}
    <h2>Preview changes</h2>
    <p>{nameOf(repo)} · {choice?.label}</p>
    <div class="overline">Current commit identity</div>
    {identity(preview.current.author)}
    <small>Committer · {identity(preview.current.committer)}</small>
    {#if preview.remote}
      <div class="overline">Push destination · {preview.remote}</div>
      <div class="mono">{prior?.push.map(address).join(", ") || "Unknown"}</div>
      {#if preview.remote !== preview.current.defaultRemote}<p class="warning">
          The branch default is {preview.current.defaultRemote ?? "unknown"}.
          Selecting {preview.remote} leaves branch defaults unchanged.
        </p>{/if}
    {/if}
    <div class="inset">
      <strong>Repository-local settings</strong>
      {#each preview.fields as f (f.key)}
        <div class="overline">{f.key}</div>
        <div class={["change", { destination: f.key.endsWith(".pushurl") }]}>
          <span>{f.before ?? "Not set locally"}</span><ArrowRight /><strong
            >{f.after}</strong
          >
        </div>
      {/each}
    </div>
    <p class="muted">
      {!preview.endpoint
        ? "Commit identity only. Fetch and push settings stay unchanged."
        : preview.endpoint.transport === "ssh"
          ? "This explicitly changes the SSH endpoint. The alias may point to a different server. Your SSH setup selects the key."
          : "A dedicated push URL supplies a username hint. Helpers may ignore it. Fetch stays unchanged."}
    </p>
    <small
      >Matching settings cannot confirm authentication or push access.</small
    >
    <footer>
      <button disabled={busy} onclick={() => show("configure")}>Back</button
      ><button class="primary" disabled={busy} onclick={apply}
        ><Check />{busy ? "Applying…" : "Apply"}</button
      >
    </footer>
  {:else if modal === "outcome" && result}
    <h2>
      {result.failure || result.unresolved.length
        ? "Review Apply results"
        : "Changes verified"}
    </h2>
    {#if result.failure}<p class="error">{message(result.failure)}</p>{/if}
    {#if result.verified.length}<p>
        Verified · {result.verified.join(", ")}
      </p>{/if}
    {#if result.restored.length}<p>
        Restored · {result.restored.join(", ")}
      </p>{/if}
    {#if result.unresolved.length}<p class="warning">
        Unresolved · {result.unresolved.join(", ")}. Check overrides or external
        changes.
      </p>{/if}
    {#if result.inspectionError}<p>{message(result.inspectionError)}</p>{/if}
    {#if result.snapshot}<div class="inset">
        <strong>Commit identity</strong>
        <p>{identity(result.snapshot.author)}</p>
        <small>Committer · {identity(result.snapshot.committer)}</small>
        {#each result.snapshot.remotes.filter((r) => r.name === remote) as r (r.name)}<small
            >Push destination · {r.push.map(address).join(", ")}</small
          >{/each}
      </div>{/if}
    <small
      >{result.saved
        ? "Profile assignment saved."
        : "Profile assignment was not saved."}</small
    >
    <footer><button class="primary" onclick={close}>Done</button></footer>
  {/if}
  {#if modal && problem}<div class="error" role="alert">{problem}</div>{/if}
</dialog>
