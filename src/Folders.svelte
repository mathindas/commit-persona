<script lang="ts">
  import FolderGit2 from "@lucide/svelte/icons/folder-git-2";
  import FolderPlus from "@lucide/svelte/icons/folder-plus";
  import Search from "@lucide/svelte/icons/search";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import Settings2 from "@lucide/svelte/icons/settings-2";
  import More from "@lucide/svelte/icons/ellipsis";
  import Info from "@lucide/svelte/icons/info";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import Alert from "@lucide/svelte/icons/triangle-alert";
  import CircleDashed from "@lucide/svelte/icons/circle-dashed";
  import Popover from "./Popover.svelte";
  import Illustration from "./Illustration.svelte";
  import X from "@lucide/svelte/icons/x";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import AccountMenu from "./AccountMenu.svelte";
  import {
    address,
    identity,
    account,
    issueText,
    message,
    nameOf,
    selected,
    status,
    editable,
    type Library,
    type Repo,
    type Row,
    type PickAccount,
    type Choices,
  } from "./domain";
  let {
    lib,
    rows,
    busy,
    adding,
    choices,
    pick,
    forget,
    add,
    refreshing,
    count,
    total,
    last,
    timing,
    checked = $bindable(),
    folderFilter = $bindable(),
  }: {
    lib: Library;
    rows: Record<number, Row>;
    busy: boolean;
    adding: boolean;
    choices: Choices;
    pick: PickAccount;
    forget: (repo: Repo) => void;
    add: () => void;
    refreshing: boolean;
    count: number;
    total: number;
    last: string;
    timing: string;
    checked: number[];
    folderFilter: number;
  } = $props();
  let query = $state(""),
    filter = $state("All"),
    expanded = $state<number[]>([]);
  let matchedProfile = $derived(
    lib.profiles.find((p) => p.id === folderFilter),
  );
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
  const scopedRepos = $derived(
    lib.repos.filter(
      (r) => !matchedProfile || r.profileId === matchedProfile.id,
    ),
  );
  const flagged = $derived(scopedRepos.filter(attention).length);
  const unassigned = $derived(
    scopedRepos.filter((r) => stateOf(r) === "Unassigned").length,
  );
  let visible = $derived(
    scopedRepos.filter((r) => {
      const p = profileOf(r);
      const match = (
        r.path +
        " " +
        [p?.label, p?.email, p?.name, p?.username, p?.preference?.host].join(
          " ",
        ) +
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

  const eligible = $derived(
    visible.filter((r) => editable(rows[r.id])).map((r) => r.id),
  );
  const active = $derived(eligible.filter((id) => checked.includes(id)));
  const waiting = $derived(checked.filter((id) => !rows[id]).length);
  let anchor: number | null = null;
  let search = $state<HTMLInputElement>();
  function shortcut(e: KeyboardEvent) {
    if (!search || document.querySelector("dialog[open], :popover-open"))
      return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      search.focus();
      search.select();
    } else if (e.key === "Escape") {
      if (query) {
        query = "";
        checked = [];
      } else if (checked.length) checked = [];
      else if (folderFilter) reset();
      else search.blur();
    }
  }
  function toggle(id: number, range: boolean) {
    const include = !checked.includes(id);
    const first = anchor !== null ? eligible.indexOf(anchor) : -1;
    const last = eligible.indexOf(id);
    const ids =
      range && first >= 0
        ? eligible.slice(Math.min(first, last), Math.max(first, last) + 1)
        : [id];
    checked = include
      ? [...new Set([...checked, ...ids])]
      : checked.filter((n) => !ids.includes(n));
    anchor = id;
  }
  function reveal(id: number) {
    expanded = expanded.includes(id)
      ? expanded.filter((n) => n !== id)
      : [...expanded, id];
  }
  function reset() {
    anchor = null;
    query = "";
    filter = "All";
    checked = [];
    folderFilter = 0;
  }
  let recentlyAdded = $state(0);
  $effect(() => {
    if (!recentlyAdded || refreshing) return;
    const timer = window.setTimeout(() => (recentlyAdded = 0), 4000);
    return () => window.clearTimeout(timer);
  });
  export function focusFolders(id?: number, accountId = 0, added = 0) {
    reset();
    recentlyAdded = added;
    folderFilter = accountId;
    requestAnimationFrame(() => {
      const el = document.getElementById(id ? "repo-" + id : "folders");
      el?.scrollIntoView({ block: id ? "nearest" : "start" });
      el?.focus({ preventScroll: true });
    });
  }
</script>

<svelte:window onkeydown={shortcut} />
<section id="folders" tabindex="-1" aria-labelledby="folders-title">
  <header>
    <h2 id="folders-title">
      Folders <span class="count">{lib.repos.length}</span>
    </h2>
    <div class="actions">
      {#if lib.repos.length}
        <label class="search"
          ><Search /><input
            type="search"
            aria-label="Search repositories"
            placeholder="Search folders"
            aria-keyshortcuts="Control+k Meta+k"
            bind:this={search}
            bind:value={query}
            oninput={() => {
              checked = [];
              anchor = null;
            }}
          />
          {#if !query}<kbd>Ctrl K</kbd>{/if}
        </label>
      {/if}
      <button class="primary" disabled={busy} onclick={add}
        ><FolderPlus />{adding ? "Adding folders…" : "Add folder"}</button
      >
    </div>
  </header>
  {#if lib.repos.length}
    <div class="folder-board">
      <div class="toolbar">
        <div class="tabs" role="group" aria-label="Filter folders">
          {#each ["All", "Unassigned", "Needs attention"] as tab (tab)}
            <button
              class={{ chosen: filter === tab }}
              aria-pressed={filter === tab}
              onclick={() => {
                checked = [];
                anchor = null;
                filter = tab;
              }}
            >
              {tab}{#if tab === "Needs attention" && flagged}<b>{flagged}</b
                >{:else if tab === "Unassigned" && unassigned}<span
                  >{unassigned}</span
                >{/if}
            </button>
          {/each}
        </div>
        {#if matchedProfile}<button
            class="filter"
            title={"Clear account filter · " + matchedProfile.label}
            onclick={reset}
            ><span class="truncate">{matchedProfile.label}</span><X /></button
          >{/if}
        <div class="summary" role="status">
          <span class="sr-only"
            >{visible.length}
            {visible.length === 1 ? "repository" : "repositories"}</span
          >
          <span title={timing}
            >{refreshing
              ? "Inspecting " + count + " of " + total
              : recentlyAdded
                ? recentlyAdded +
                  (recentlyAdded === 1 ? " folder added" : " folders added")
                : last
                  ? "Last refreshed " + last
                  : ""}</span
          >
        </div>
      </div>
      <div class={["selection", { highlight: active.length > 0 }]}>
        <label class="check" title="Select all visible, editable folders">
          <input
            type="checkbox"
            aria-label="Select all visible folders"
            disabled={busy || !eligible.length || !!waiting}
            checked={!!eligible.length && active.length === eligible.length}
            indeterminate={!!active.length && active.length !== eligible.length}
            onchange={(e) => {
              checked = e.currentTarget.checked ? [...eligible] : [];
              anchor = null;
            }}
          />
          {active.length ? active.length + " selected" : "Folder"}
        </label>
        {#if waiting}<small role="status">Inspecting {waiting} more…</small>
        {:else if active.length}
          <button
            class="link"
            onclick={() => {
              checked = [];
              anchor = null;
            }}>Clear</button
          >
          <div class="grow"></div>
          <AccountMenu
            {choices}
            ids={active}
            {pick}
            disabled={busy}
            title="Assign selected folders"
          />
        {:else}<span class="col-status">Status</span><span class="col-account"
            >Account</span
          >{/if}
      </div>
      <div class="folder-list">
        {#each cards as { r, row, s, m, state } (r.id)}
          <article
            id={"repo-" + r.id}
            class={["repo", { marked: active.includes(r.id) }]}
            tabindex="-1"
          >
            <div class="repo-top">
              <input
                type="checkbox"
                disabled={busy || !editable(row)}
                title="Shift-click to select a range"
                aria-label={"Select " + nameOf(r)}
                checked={active.includes(r.id)}
                onclick={(e) => toggle(r.id, e.shiftKey)}
              />
              <button
                class="folder-name"
                aria-expanded={expanded.includes(r.id)}
                disabled={!s}
                onclick={() => reveal(r.id)}
              >
                <span class="folder"><FolderGit2 /></span>
                <span class="grow"
                  ><strong title={nameOf(r)} class="truncate"
                    >{nameOf(r)}</strong
                  ><small title={r.path} class="truncate">{r.path}</small></span
                >
                <ChevronDown />
              </button>
              <span
                class={[
                  "repo-state",
                  {
                    warn: attention(r),
                    good: state === "Matches profile" && !attention(r),
                  },
                ]}
              >
                {#if attention(r)}<Alert
                  />{:else if state === "Matches profile"}<CircleCheck
                  />{:else}<CircleDashed />{/if}
                {state === "Matches profile" ? "Matches account" : state}
              </span>
              <AccountMenu
                {choices}
                ids={[r.id]}
                current={r.profileId}
                {pick}
                disabled={busy || !editable(row)}
                title={"Account for " + nameOf(r)}
              />
              <Popover
                kind="more"
                title={"Folder actions for " + nameOf(r)}
                disabled={busy}
              >
                {#snippet trigger()}<More />{/snippet}
                {#snippet children(dismiss)}
                  {#if s}<button
                      class="option"
                      onclick={() => {
                        dismiss();
                        reveal(r.id);
                      }}
                      ><Info />{expanded.includes(r.id)
                        ? "Hide details"
                        : "View details"}</button
                    >{/if}
                  {#if r.profileId}<button
                      class="option"
                      disabled={!editable(row)}
                      onclick={() => {
                        dismiss();
                        pick([r.id], profileOf(r) ?? null);
                      }}><Settings2 />Account & push settings</button
                    >{/if}
                  <button
                    class="option destructive"
                    onclick={() => {
                      dismiss();
                      forget(r);
                    }}><Trash2 />Remove folder</button
                  >
                {/snippet}
              </Popover>
            </div>
            {#if row?.error}<div class="error">{message(row.error)}</div>
            {:else if s}
              {#if row.changes?.length}
                <div class="change-note">
                  Changed since last inspection · {row.changes.join(", ")}
                </div>
              {/if}
              {#if expanded.includes(r.id)}<div class="details">
                  <div>
                    <div class="overline">Account</div>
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
                </div>{/if}
            {/if}
          </article>
        {:else}
          <div class="empty">
            <h3>No matching repositories</h3>
            <button onclick={reset}>Clear filters</button>
          </div>
        {/each}
      </div>
    </div>
  {:else}
    <button class="empty-folders" disabled={busy} onclick={add}>
      <Illustration />
      <strong>Choose your Git folders</strong>
      <span
        >Add one or more repositories now. Assign accounts whenever you’re
        ready.</span
      >
    </button>
  {/if}
</section>
