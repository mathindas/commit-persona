# Build Git Identity Manager

Build a lightweight desktop application for **Windows, macOS, and Linux** that helps users inspect and manage Git identities across multiple local repositories. Users should be able to add repository folders, assign reusable identity profiles, configure how individual repos select push credentials, and refresh all registered repos to see what changed.

Design the application for **any Git hosting provider**. It should work with public services, self-hosted instances, and private Git servers. Examples include GitHub, GitLab, Bitbucket, Azure Repos, Gitea, and Forgejo. The core workflow must work with a custom host even when there is no provider-specific integration.

Create a standalone project in `git-identity-manager`. Use synthetic identities and disposable Git repositories for development and testing.

## 1. Product goals

A user should be able to complete this workflow from the desktop UI:

1. Open the app and see the Git installation, detected credential tooling, and any accounts or credential labels that supported integrations can enumerate.
2. Create a reusable profile that contains a commit name, commit email, and optional push account preferences.
3. Select **Add Folder** and choose a repository or a folder inside it.
4. See the effective commit identity, remotes, push destinations, and available authentication information.
5. Select a profile and choose which remote to configure, if applicable.
6. Preview the changes, then select **Apply**.
7. Add more repositories and assign different profiles where needed.
8. Select **Refresh All** to reread Git configuration and flag differences introduced by the terminal, an IDE, or another tool.

The app should be useful even if account discovery is unavailable. Repository inspection, commit identity management, and supported manual push configuration are independent of discovery.

## 2. Technology stack

| Area | Choice |
|---|---|
| Desktop shell | Tauri 2 |
| Frontend | Svelte 5, TypeScript in strict mode, Vite, CSS |
| Local application logic | Rust |
| Folder selection | Official Tauri Dialog plugin |
| Git integration | The Git CLI installed on the user's machine |
| Authentication integration | Existing Git credential helpers and SSH tooling, with optional discovery adapters |
| App persistence | Versioned JSON in the OS-specific per-user app data directory |
| CI | GitHub Actions or the CI system already used by the project, with platform-specific build jobs |

Use a static frontend and a local Rust backend. Keep the installation and runtime footprint small. Use the WebView supplied by the platform and keep runtime dependencies proportional to the app's features.

Develop on all three operating systems from the beginning. Use **Ubuntu 24.04 LTS x64** as the first documented Linux test target. Report the Windows, macOS, and Linux versions and architectures that were actually built and tested.

## 3. Domain model

Git commit identity, remote destination, and push authentication are separate concepts. Keep them separate in the persistence schema, Rust types, IPC responses, and UI.

| Concept | Meaning |
|---|---|
| **Commit identity** | Author and committer name and email effective for a Git operation |
| **Identity profile** | User-defined label, commit name, commit email, and optional push account preferences |
| **Registered repository** | A validated local repo, its selected profile, and any selected remote |
| **Push destination** | The remote and effective push endpoint |
| **Account preference** | A user-selected username or SSH endpoint associated with a host and, where needed, a repository |
| **Discovered account** | An account or credential label returned by a supported discovery adapter |
| **Inspection result** | Current Git-derived values, their source when available, and any uncertainty |

Use precise UI labels:

- **Commit identity** for the metadata Git would put into a commit in the app's current inspection context.
- **Push destination** for the effective remote endpoint.
- **Configured username** for a username hint supplied to Git's HTTPS credential flow.
- **Configured SSH alias** for an alias used by a push endpoint.
- **Discovered account** for a supported integration's account result.
- **Credential label** for an opaque entry such as `oauth2`.
- **Matches profile** when observed configuration matches the user's requested settings.
- **Unknown** or **Detection unavailable** when the app cannot determine the relevant information.

A remote owner, credential label, HTTPS username, or SSH alias alone does not establish which authenticated account will be used. A matching configuration does not establish that credentials are valid or that the account has permission to push.

## 4. Provider-neutral support

### Standard Git behavior is the baseline

Build the core around Git's standard configuration and transport behavior. Treat the hostname, port, repository path, protocol, and username as separate data. Preserve nested paths, custom ports, self-hosted domains, and distinct fetch and push endpoints.

Use the same repository inspection and configuration workflow for well-known providers and custom hosts. A remote hostname should never be used to guess the user's account.

### HTTPS

- Inspect effective HTTPS push destinations and credential configuration without retrieving credential secrets.
- Let the user select or enter an HTTPS username when the remote and credential setup support a username hint.
- Prefer a narrowly scoped repository-local setting or a dedicated push URL with a username only. Choose the mechanism based on standard Git behavior and the repo's existing configuration. Explain the chosen behavior in the implementation docs.
- Preserve the existing fetch endpoint, host, port, and repository path. Leave password and token fields out of newly generated URLs.
- Surface cases where an existing helper may ignore the username hint or where account selection cannot be inferred. Show **Configured username** rather than promising that a specific account will authenticate.
- If an existing push configuration contains credentials, multiple destinations, or an ambiguous rewrite, show the condition and offer only the changes that can be safely applied.

### SSH

- Inspect both `ssh://` and SCP-style Git remote syntax. Display the SSH host or alias, user, port where known, and repository path.
- Let the user configure a dedicated SSH push endpoint using an existing alias or endpoint they explicitly supply. Preview the old and new endpoints and preserve the repository path for account switches.
- Treat a different host or alias as an explicit endpoint change. Show that change clearly and avoid claiming two aliases resolve to the same host or authenticate as the same person.
- Delegate key selection and authentication to the user's SSH setup. Keep private keys, passphrases, SSH config changes, and agent management outside the application.
- When the app cannot safely interpret or apply an SSH endpoint, keep inspection and commit identity configuration available.

### Optional account discovery

Create a small discovery interface that distinguishes **available**, **no entries**, **unsupported**, **unavailable**, and **failed**.

- Implement at least one practical adapter, such as Git Credential Manager metadata enumeration, where its documented tooling supports the service.
- For other providers, helpers, or self-hosted installations, support manual account preferences from the start. A provider-specific adapter is an enhancement to discovery.
- Verify each adapter's capabilities against official documentation. Advertise support for the exact operation implemented, such as listing account labels for a particular host type.
- Keep accounts scoped to the correct host and, where relevant, port or repository path. A username discovered for one host must not silently become a credential choice for another.
- Use metadata-only operations. Keep discovery local and non-interactive during Refresh. Time out a helper that stalls and keep the rest of the dashboard usable.
- Standard Git helpers do not offer a universal account-listing API. Represent unavailable discovery as an ordinary state in the product.

## 5. User experience

### Dashboard and profiles

Provide **Add Folder**, **Refresh All**, and access to profile management.

Each repository row should show its name, current path, selected profile, effective commit identity, push destination, configured account information, and inspection status. Show the source of a Git setting when it helps explain an inherited value.

Allow users to create, edit, and remove profiles. Editing a profile updates the desired state. Application to an existing repo requires an explicit **Apply**. If a profile is referenced by registered repos, show those references before removing it.

A profile can contain only commit metadata. If the user adds a push account preference, scope that preference to the relevant transport and host. Support a per-repo remote choice so that forks, upstreams, and mirrors can coexist.

### Add Folder

- Use the native folder picker.
- Resolve the Git working tree root from the selected location.
- Handle subfolders, Unicode, spaces, aliases, and platform-specific path behavior.
- Prevent duplicate registrations of the same root.
- Show a clear error for a missing or unsupported repo.
- Removing a registered repo removes its app record. Any Git settings previously applied remain part of that repo's configuration.

### Preview and Apply

Show the current and proposed values for the fields selected for change. Show the exact remote being configured and the sanitized endpoints.

If the selected remote differs from the remote used by default for the current branch, make that visible. Preserve branch tracking, `remote.pushDefault`, and per-branch push settings. Keep other remotes intact.

Provide an **identity-only** option whenever push configuration is unavailable or the user wants to change only commit metadata.

### Refresh All

Refresh is a read-only inspection. Run it in the background, publish results per repository, and preserve useful results when one repo fails. Distinguish missing folders, permission problems, Git unavailable, credential discovery unavailable, and configuration drift.

Use visible keyboard focus, meaningful labels, and status text alongside color. Design empty, loading, partial-success, and error states as part of the main workflow.

## 6. Architecture and maintainability

Organize code around these responsibilities:

- **UI** handles interaction, presentation, accessibility, and progress.
- **Tauri commands** expose narrowly scoped, typed operations and validate incoming requests.
- **Use cases** coordinate registration, inspection, preview, apply, refresh, and profile management.
- **Domain logic** models profiles, account preferences, snapshots, planned changes, and results.
- **Integrations** run Git commands, enumerate supported account metadata, and persist app state.

Keep parsing, planning, and execution separate enough to test independently. Use typed request and response contracts across Rust and TypeScript. Preserve structured error categories and map them to concise messages at the UI boundary.

Create provider adapters only where behavior actually differs. Standard remote parsing, Git configuration, persistence, and UI should stay shared. Adding an adapter should require implementing discovery or provider-specific capabilities, rather than duplicating the repository workflow.

Keep dependencies small and document why each runtime dependency is needed. Commit applicable lockfiles, use formatter and linter defaults with targeted configuration, and document decisions that affect data migration, platform compatibility, and Git configuration semantics.

## 7. Safe Git execution and configuration changes

### Read operations

- Resolve Git from a trusted executable location and handle GUI `PATH` differences.
- Launch Git directly with an argument array. Validate paths, remote names, and option boundaries.
- Give each Git invocation an explicit repository context. Prevent inherited repository-redirection variables from targeting a different repo.
- Apply timeouts and handle exit codes, empty values, unavailable tooling, and malformed output separately.
- Use Git's own resolution rules. Useful commands include `git rev-parse --show-toplevel`, `git var GIT_AUTHOR_IDENT`, `git var GIT_COMMITTER_IDENT`, targeted `git config --show-origin --show-scope` queries, and `git remote get-url --push --all \<remote>`.
- Account for URL rewrite rules, explicit push URLs, config includes, and linked worktrees. Respect Git's repository ownership and filesystem permission checks.

### Write operations

1. Build a change plan from the current snapshot.
2. Reread affected values immediately before Apply. Require a new preview if the values relevant to the plan changed.
3. Serialize writes that share a Git configuration target.
4. Apply only approved changes using Git's configuration commands.
5. Reread effective values and compare them against the plan.
6. Report verified changes, unresolved differences, and failures separately.

Write commit identity at repository scope. Detect linked worktrees that share configuration. If the desired change cannot be isolated to the selected scope, surface the affected scope before allowing the operation or keep that setting read-only.

If only part of Apply succeeds, attempt to restore the fields written by the app while their current values still match the app's writes. Preserve external edits. If rollback cannot complete, reread the repo and report the actual resulting state. Treat each Git write as its own operation when reasoning about failure and concurrency.

### Credential handling

- Delegate authentication to existing Git and SSH tools.
- Keep credential values, raw remote URLs that may contain secrets, and private key material out of app storage, frontend IPC, diagnostics, and fixtures.
- Sanitize subprocess output in Rust. Never rely on a frontend mask to protect a value already sent over IPC.
- Restrict Tauri commands and capabilities to the operations this app needs. The frontend should have no general-purpose shell interface.
- Keep global Git configuration, credential stores, and SSH settings outside normal Apply operations.
- Use disposable fixtures for tests. Application development and tests must not perform real commits or pushes against a user's repositories.

## 8. Scalability and persistence

Design for a single OS user managing many registered repos. Use **100 registered repositories** as the initial verification workload, including healthy, missing, and failing entries.

- Refresh through a bounded work queue. Keep the UI responsive and publish results as they arrive.
- Coalesce redundant refresh requests and prevent stale results from overwriting newer Apply results.
- Check tool availability once per refresh cycle where possible.
- Save only profiles, repo registrations, preferences, and schema metadata. Read current Git state from Git.
- Use a versioned persistence schema, validated reads, serialized writes, and an interruption-safe file replacement strategy tested on each platform.
- Preserve an unreadable or incompatible data file and provide an actionable recovery message.
- Record sanitized timing and failure categories for diagnostics. Measure the initial workload and optimize based on observed bottlenecks.

## 9. Tests and acceptance criteria

Use disposable repositories, isolated Git configuration, and fake discovery adapters. Test both normal flows and partial failures.

1. Repository A can use a personal profile while Repository B inherits or uses a different identity. Applying to A leaves B and global configuration intact.
2. Hosted, self-hosted, and custom HTTPS remote fixtures follow the same core workflow. Include ports and nested repository paths.
3. The app inspects SSH remotes and can apply a supported user-supplied SSH push endpoint without changing fetch or SSH settings.
4. Remote owner and opaque credential labels are never shown as confirmed push identities.
5. Missing GCM, unsupported helpers, missing accounts, and adapter failures leave manual configuration and commit identity features usable.
6. Multiple remotes, multiple push URLs, URL rewrites, and linked worktrees produce safe behavior and clear status.
7. Dummy secrets embedded in remote URLs never appear in UI responses, logs, or persisted data.
8. Terminal edits become visible on Refresh All. Changes made after preview trigger a new preview before Apply.
9. A partial write failure triggers a safe rollback or an accurate report of the remaining changes.
10. Unicode paths, duplicate registrations, missing folders, malformed data files, and persistence after restart are covered.
11. Refreshing 100 entries demonstrates bounded concurrency, incremental results, and a responsive interface.
12. Windows, macOS, and Linux builds are checked in CI. Run platform smoke tests for startup, folder selection, repo inspection, and Apply where a desktop runner is available.

Run format, lint, type checks, tests, and builds. Clearly distinguish automated checks, manual checks, and checks that could not be run.

## 10. Packaging, documentation, and delivery

Create build jobs for Windows, macOS, and Linux. Document package formats, tested architectures, WebView requirements, Git installation, optional helper setup, and Linux credential-store considerations. Document signing and notarization requirements and label build artifacts according to their actual signing status.

Write a README that covers:

- Development setup, testing, and building.
- A two-repository example using generic personal and work profiles.
- The difference between commit identity, push destination, configured account preference, and discovered account.
- Supported transports, tested providers and host configurations, and the limits of account discovery.
- How to add a provider adapter or extend transport support.
- Project structure, persistence format, migration strategy, and safe Apply behavior.

At completion, report the project location, run commands, implemented workflows, test and build results by OS, the observed 100-repo refresh results, and any verified limitations. Include links to project documentation and available build artifacts.

### Official references

- Tauri frontend setup, prerequisites, capabilities, and distribution
  https://v2.tauri.app/start/frontend/
  https://v2.tauri.app/start/prerequisites/
  https://v2.tauri.app/security/capabilities/
  https://v2.tauri.app/distribute/
- Git configuration, credentials, remotes, and worktrees
  https://git-scm.com/docs/git-config
  https://git-scm.com/docs/gitcredentials
  https://git-scm.com/docs/git-remote
  https://git-scm.com/docs/git-worktree
- Git Credential Manager account selection and credential stores
  https://github.com/git-ecosystem/git-credential-manager/blob/main/docs/multiple-users.md
  https://github.com/git-ecosystem/git-credential-manager/blob/main/docs/credstores.md
