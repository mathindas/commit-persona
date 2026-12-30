# Git Identity Manager

Developers can compare local repositories, choose the identity a commit will carry and configure a push preference without handling credentials. See the [objective](spec.md) for scope and acceptance criteria.

## Technical context

Spec Kit feature 001-git-identity-manager, 2026-12-30. Tauri 2 and Rust host a static Svelte 5, strict TypeScript and Vite window. Git performs all repo operations. Target Windows, macOS and Ubuntu 24.04 x64 first on Linux. Use versioned JSON for one OS user. Measure a mixed 100-entry refresh with bounded concurrency.

## In scope and implementation sequence

1. Build the desktop shell, isolated Git runner and registration store. Check Unicode paths, duplicates, corruption and restart.
2. Inspect identities and endpoints, surface uncertainty and add optional GitHub.com metadata enumeration. Verify custom hosts, missing helpers and redaction.
3. Preview and serialize local writes, reject stale inputs, verify each field and recover partial failures. Test with two disposable repos and concurrent edits.
4. Connect profile management, repository rows, native picker, accessible dialogs and incremental refresh. Verify changes made externally and a mixed workload.
5. Run formatting, lint, tests and native packaging. Document observed platform results separately from CI targets.

## Example

| Step | Personal repo | Work repo |
| --- | --- | --- |
| Choose profile | Preview name and HTTPS username on origin | Inherits global identity |
| Apply | Local identity and a dedicated push URL | Unchanged |
| Edit profile | Desired state changes until next Apply | Unchanged |

## Constitution check

The supplied constitution is an unfilled template. Before and after design the objective supplies the gates. Keep secrets out of IPC and storage, use only disposable fixtures, preserve fetch and branch settings, and require explicit Apply. Shared worktrees stay read-only. No unresolved product choices block implementation.

## Project structure

- src/ holds the UI and typed client. src-tauri/src/ holds the domain, Git and storage integrations, use cases and desktop commands.
- .github/workflows/ builds each platform.
- [Research](research.md), [data model](data-model.md), [IPC contract](contracts/ipc.md) and [validation guide](quickstart.md) describe the design and checks.
