<script lang="ts">
  import { untrack, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import FolderGit2 from "@lucide/svelte/icons/folder-git-2";
  import Check from "@lucide/svelte/icons/check";
  import ArrowRight from "@lucide/svelte/icons/arrow-right";
  import AccountMenu from "./AccountMenu.svelte";
  import Avatar from "./Avatar.svelte";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import {
    account,
    address,
    issueText,
    identity,
    selected,
    scoped,
    message,
    nameOf,
    type Repo,
    type Profile,
    type Row,
    type Preview,
    type Outcome,
    type Choices,
    type PickAccount,
  } from "./domain";
  type Review = { id: number; preview: Preview | null; error: string | null };
  let {
    repos,
    rows,
    profile,
    choices,
    pick,
    create,
    busy = $bindable(),
    startWrite,
    finish,
    close,
  }: {
    repos: Repo[];
    rows: Record<number, Row>;
    profile: Profile;
    choices: Choices;
    pick: PickAccount;
    create: (draft: Profile) => Promise<Profile>;
    busy: boolean;
    startWrite: (id: number) => void;
    finish: (results: Record<number, Outcome>) => Promise<void>;
    close: () => void;
  } = $props();
  let choice = $state(untrack(() => profile));
  let items = $state(
    untrack(() =>
      repos.map((repo) => {
        const snapshot = rows[repo.id].snapshot!;
        const remote =
          selected(snapshot, repo)?.name ?? snapshot.remotes[0]?.name ?? "";
        return {
          repo,
          snapshot,
          remote,
          push:
            repos.length === 1 &&
            repo.profileId === profile.id &&
            repo.push &&
            repo.remote === remote,
        };
      }),
    ),
  );
  const configs = $derived(
    items.map((item) => {
      const snapshot = item.snapshot;
      const current = snapshot.remotes.find((r) => r.name === item.remote);
      return {
        item,
        snapshot,
        current,
        canPush: scoped(current, choice.preference),
      };
    }),
  );
  let reviews = $state<Review[]>([]),
    results = $state<Record<number, Outcome>>({}),
    errors = $state<Record<number, string>>({});
  const previews = $derived(
    reviews.map((row) => ({
      row,
      preview: row.preview,
      prior: row.preview?.current.remotes.find(
        (r) => r.name === row.preview?.remote,
      ),
    })),
  );
  const outcomes = $derived(
    items.map((item) => ({
      item,
      remote: item.remote,
      result: results[item.repo.id],
    })),
  );
  const bulk = $derived(items.length > 1);
  let stage = $state<"config" | "preview" | "results">("config");
  const ready = $derived(reviews.filter((r) => r.preview));
  const updatesPush = $derived(ready.some(({ preview }) => preview?.endpoint));
  const saved = $derived(
    Object.values(results).filter((out) => out.saved).length,
  );
  const complete = $derived(
    saved === items.length &&
      Object.values(results).every(
        (out) => !out.failure && !out.inspectionError && !out.unresolved.length,
      ),
  );
  let problem = $state(""),
    progress = $state(0);
  let heading: HTMLHeadingElement;
  async function step(next: typeof stage) {
    stage = next;
    problem = "";
    await tick();
    const dialog = heading.closest("dialog");
    dialog?.querySelector(".dialog-body")?.scrollTo(0, 0);
    heading.focus({ preventScroll: true });
  }
  async function review() {
    if (busy) return;
    busy = true;
    problem = "";
    try {
      if (!choice.id) choice = await create(choice);
      const selections = items.map(({ repo, remote, snapshot, push }) => ({
        repoId: repo.id,
        profileId: choice.id,
        remote: remote || null,
        push:
          push &&
          scoped(
            snapshot.remotes.find((r) => r.name === remote),
            choice.preference,
          ),
      }));
      reviews = await invoke<Review[]>("preview", { selections });
      await step("preview");
    } catch (e) {
      problem = message(e);
    } finally {
      busy = false;
    }
  }
  async function apply() {
    if (busy || !ready.length) return;
    busy = true;
    problem = "";
    try {
      for (const { id, preview } of ready) {
        progress++;
        startWrite(id);
        try {
          results[id] = await invoke<Outcome>("apply", {
            ticket: preview!.ticket,
          });
        } catch (e) {
          errors[id] = message(e);
        }
      }
      await step("results");
      await finish(results);
    } catch (e) {
      problem = message(e);
    } finally {
      busy = false;
    }
  }
</script>

<h2 id="dialog-title" bind:this={heading} tabindex="-1">
  {stage === "config"
    ? bulk
      ? "Assign " + items.length + " folders"
      : "Assign account"
    : stage === "preview"
      ? "Preview changes"
      : complete
        ? "Changes verified"
        : "Review results"}
  {#if stage !== "results"}<span aria-hidden="true" class="step-count"
      >Step {stage === "config" ? "1" : "2"} of 2</span
    >{/if}
</h2>

{#snippet folder(repo: Repo, action: string)}
  <span class="target-row">
    <span class="target-icon"><FolderGit2 size={19} /></span>
    <span class="grow"
      ><strong>{nameOf(repo)}</strong><small>{repo.path}</small></span
    >
    <span class="expand-action">{action}<ChevronDown size={16} /></span>
  </span>
{/snippet}

<div class="dialog-body assignment-body">
  {#if stage === "config"}
    <p class="dialog-lead">
      Choose an author for new commits in {bulk
        ? "these folders"
        : "this folder"}.
    </p>
    {#if choice.id}
      <div class="assignment-picker">
        <AccountMenu
          {choices}
          ids={items.map((i) => i.repo.id)}
          current={choice.id}
          title="Account"
          {pick}
          expandedIdentity
          disabled={busy}
        />
      </div>
    {:else}
      <div class="preview-identity">
        <Avatar account={choice} />
        <div class="grow">
          <strong>{choice.name}</strong><small>{choice.email}</small>
        </div>
      </div>
      <small>Previewing will save this account in the app.</small>
    {/if}
    <div class="group-title">
      {bulk ? "Selected folders" : "Selected folder"}
    </div>
    {#each configs as { item, snapshot, current, canPush } (item.repo.id)}
      <section class="target">
        <details>
          <summary>
            {@render folder(
              item.repo,
              snapshot.remotes.length ? "Push settings" : "Details",
            )}
            {#if item.push && canPush}
              <span class="push-hint"
                >Also updates push for {item.remote} · {choice.preference
                  ?.value}</span
              >
            {/if}
          </summary>
          <div class="target-info">
            <div class="inset">
              <div class="overline">Current commit identity</div>
              {#if snapshot.author}<strong>{identity(snapshot.author)}</strong
                >{:else}<small>Git couldn't determine a commit identity.</small
                >{/if}
              {#if identity(snapshot.committer) !== identity(snapshot.author)}<small
                  >Committer · {identity(snapshot.committer)}</small
                >{/if}
              {#if snapshot.nameSource || snapshot.emailSource}
                <small
                  >Name source · {snapshot.nameSource ?? "Unknown"} &nbsp; Email source
                  · {snapshot.emailSource ?? "Unknown"}</small
                >
              {/if}
            </div>
            {#if snapshot.hiddenRemotes}<p class="warning">
                Some remote names are unsupported and hidden.
              </p>{/if}
            {#if snapshot.remotes.length}
              <label
                >Remote<select
                  bind:value={item.remote}
                  onchange={() => (item.push = false)}
                  >{#each snapshot.remotes as r (r.name)}<option value={r.name}
                      >{r.name}</option
                    >{/each}</select
                ></label
              >
              <small
                >Branch · {snapshot.branch ?? "Detached"} &nbsp; Default push remote
                ·
                {snapshot.defaultRemote ?? "Unknown"}</small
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
                  {#if current.helper}<small>Helper · {current.helper}</small
                    >{/if}
                  {#if current.issue}<p class="warning">
                      {issueText[current.issue]}
                    </p>{/if}
                </div>
              {/if}
            {:else}<p class="muted">
                No remotes. You can still set a commit identity.
              </p>{/if}
            {#if current && choice?.preference}
              <label class="check"
                ><input
                  type="checkbox"
                  disabled={!canPush}
                  checked={item.push && canPush}
                  onchange={(e) => (item.push = e.currentTarget.checked)}
                />Also use this account to push to {item.remote ||
                  "this remote"} · {choice.preference.value}</label
              >
              {#if !canPush}<small
                  >Push unavailable. Check transport, source host, explicit port
                  and remote warnings.</small
                >{/if}
            {/if}
            {#if current && (!item.push || !canPush)}<small
                >Your push settings will stay the same.</small
              >{/if}
          </div>
        </details>
      </section>
    {/each}
    <small class="assurance"
      >Nothing changes in Git until you click Apply.</small
    >
  {:else if stage === "preview"}
    {#if ready.length}
      <p class="dialog-lead">
        New commits in {bulk
          ? ready.length + (ready.length === 1 ? " folder" : " folders")
          : "this folder"} will show this name and email.
      </p>
      <div class="preview-identity complete">
        <Avatar account={choice} />
        <div class="grow">
          <strong>{choice.name}</strong><small>{choice.email}</small>
        </div>
        {#if choice.label !== choice.name}<span class="identity-label"
            >{choice.label}</span
          >{/if}
      </div>
    {/if}
    {#if ready.length < reviews.length}<p class="warning">
        {reviews.length - ready.length} unavailable. {ready.length
          ? "Only folders with a preview will change."
          : "Go back and check your selection."}
      </p>{/if}
    {#each previews as { row, preview, prior }, i (row.id)}
      <section class="target">
        {#if preview}
          <details>
            <summary>
              {@render folder(items[i].repo, "Details")}
              <span class="previous"
                >Currently · {preview.current.author
                  ? identity(preview.current.author)
                  : "No commit identity found"}</span
              >
              {#if identity(preview.current.author) !== identity(preview.current.committer)}
                <span class="previous"
                  >Committer · {identity(preview.current.committer)}</span
                >
              {/if}
            </summary>
            <div class="target-info">
              <div class="group-title">Local Git settings</div>
              {#each preview.fields as f (f.key)}
                <div class="overline">{f.key}</div>
                <div
                  class={[
                    "change",
                    { destination: f.key.endsWith(".pushurl") },
                  ]}
                >
                  <span>{f.before ?? "Not set locally"}</span><ArrowRight
                  /><strong>{f.after}</strong>
                </div>
              {/each}
              {#if preview.remote && !preview.endpoint}
                <div class="overline">Push destination · {preview.remote}</div>
                <div class="mono">
                  {prior?.push.map(address).join(", ") || "Unknown"}
                </div>
              {/if}
            </div>
          </details>
          {#if preview.endpoint}
            <div class="push-review">
              <strong>Push destination · {preview.remote}</strong>
              <small>From</small>
              <div class="mono">
                {prior?.push.map(address).join(", ") || "Unknown"}
              </div>
              <small>To</small>
              <div class="mono">{address(preview.endpoint)}</div>
              <p class="warning">
                {preview.endpoint.transport === "ssh"
                  ? "The new SSH alias can point to a different server. Your SSH settings choose the key."
                  : "This adds a username to the push URL. Your credential helper may use another account."}
              </p>
            </div>
          {/if}
          {#if preview.remote && preview.remote !== preview.current.defaultRemote}
            <p class="warning branch-note">
              Selected remote · {preview.remote}. The branch default stays {preview
                .current.defaultRemote ?? "unknown"}.
            </p>
          {/if}
        {:else}
          <div class="target-info">
            <strong>{nameOf(items[i].repo)}</strong><small
              >{items[i].repo.path}</small
            >
            <p class="error">{message(row.error)}</p>
          </div>
        {/if}
      </section>
    {/each}
    {#if ready.length}
      <small class="assurance"
        >{updatesPush
          ? "Past commits and fetch settings stay the same. Push access is not verified."
          : "Past commits and push settings stay the same."}</small
      >
    {/if}
  {:else}
    <div role="status" class={["preview-identity", { complete }]}>
      {#if complete}<CircleCheck />{/if}
      <span
        >{saved} of {items.length}
        {bulk ? "folders" : "folder"} assigned to
        <strong>{choice.label}</strong>.</span
      >
    </div>
    {#each outcomes as { item, remote, result } (item.repo.id)}
      <section class="target">
        <details
          open={!result?.saved ||
            !!result?.unresolved.length ||
            !!result?.failure ||
            !!result?.inspectionError}
        >
          <summary
            >{@render folder(
              item.repo,
              result?.saved ? "Assigned" : "Not assigned",
            )}</summary
          >
          <div class="target-info">
            {#if result}
              {#if result.failure}<p class="error">
                  {message(result.failure)}
                </p>{/if}
              {#if result.verified.length}<p>
                  Verified · {result.verified.join(", ")}
                </p>{/if}
              {#if result.restored.length}<p>
                  Restored · {result.restored.join(", ")}
                </p>{/if}
              {#if result.unresolved.length}<p class="warning">
                  Unresolved · {result.unresolved.join(", ")}. Check overrides
                  or external changes.
                </p>{/if}
              {#if result.inspectionError}<p>
                  {message(result.inspectionError)}
                </p>{/if}
              {#if result.snapshot}<div class="inset">
                  <strong>Commit identity</strong>
                  <p>{identity(result.snapshot.author)}</p>
                  <small
                    >Committer · {identity(result.snapshot.committer)}</small
                  >
                  {#each result.snapshot.remotes.filter((r) => r.name === remote) as r (r.name)}<small
                      >Push destination · {r.push
                        .map(address)
                        .join(", ")}</small
                    >{/each}
                </div>{/if}
              <small
                >{result.saved
                  ? "Account assignment saved."
                  : "Account assignment was not saved."}</small
              >
            {:else}<p class="error">
                {errors[item.repo.id] ||
                  message(reviews.find((r) => r.id === item.repo.id)?.error)}
              </p>{/if}
          </div>
        </details>
      </section>
    {/each}
  {/if}
</div>
{#if problem}<p class="error dialog-error" role="alert">{problem}</p>{/if}
<footer>
  {#if stage === "config"}
    <button disabled={busy} onclick={close}>Cancel</button>
    <button class="primary" disabled={busy} onclick={review}
      >{busy
        ? "Inspecting…"
        : choice.id
          ? "Preview changes"
          : "Save & preview"}<ArrowRight /></button
    >
  {:else if stage === "preview"}
    <button disabled={busy} onclick={() => step("config")}>Back</button>
    <button class="primary" disabled={busy || !ready.length} onclick={apply}
      ><Check />{busy
        ? "Applying " + progress + " of " + ready.length + "…"
        : bulk
          ? "Apply to " +
            ready.length +
            (ready.length === 1 ? " folder" : " folders")
          : "Apply"}</button
    >
  {:else}
    <button class="primary" disabled={busy} onclick={close}>Done</button>
  {/if}
</footer>
