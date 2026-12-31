# Accounts, remotes and authentication

[Back to the walkthrough](../README.md#walkthrough)

Use **Keep existing push settings** if you only want to change the name and email recorded on future commits. This works with any hosting provider, including private servers and repositories without a remote.

## Read the results

| UI term | Meaning |
| --- | --- |
| Commit identity | Effective author and committer from Git in this process. An IDE or terminal with different environment values can see different results. Source labels refer to user.name and user.email. |
| Push destination | A remote and its effective push URLs. Choose a fork or mirror explicitly. A selected remote can differ from the branch default. |
| Configured username | An HTTPS hint supplied to Git. A helper can ignore it or reuse a cached credential. |
| Configured SSH alias | The SSH endpoint in the URL. SSH handles keys and host resolution. |
| Discovered account or credential label | Metadata returned locally by an adapter. An opaque label such as oauth2 is only a label. |
| Matches account | Both identities match, plus the dedicated push setting when requested. This does not verify credentials, account ownership or push rights. |

## Transports and discovery

The same Git code handles public and private servers. Offline fixtures cover github.com, a self-hosted GitLab-style hostname, a private host with nested paths and explicit ports, and SSH aliases. No live provider or push permissions were tested. GitLab, Bitbucket, Azure Repos, Gitea, Forgejo and other hosts can use the same supported syntax without an adapter.

- For HTTPS the app writes a single repository-local `remote.<name>.pushurl` with a username. This scopes a hint to one remote even when multiple remotes share a host. It preserves host, port and path. A username with @ uses %40 in the URL. Enter the explicit port when the URL includes it. Consult [Git credentials](https://git-scm.com/docs/gitcredentials) and [remote behavior](https://git-scm.com/docs/git-remote).
- For `git@lab:group/repo.git` or `ssh://git@lab:2222/team/repo.git`, enter lab as source and lab-work as the new alias. The app preserves syntax, SSH user, port and path. A new alias can point at an entirely different server. It must already work in the user's SSH setup.
- Multiple push targets, inherited push URLs, rewrites, unsupported authorities, passwords, token-like user information and URLs with queries or fragments are protected. Unknown endpoints are withheld. Conservative parsing excludes IPv6 literals, unusual escape sequences and nonstandard remote names. Identity-only Apply stays available for unsupported transports. A dedicated push URL persists until edited in Git or replaced through a subsequent push preview.

## GitHub account discovery

- Optional [GCM GitHub listing](https://github.com/git-ecosystem/git-credential-manager/blob/v2.6.1/src/shared/GitHub/GitHubHostProvider.Commands.cs) runs `git-credential-manager github list --no-ui --url https://github.com` outside working trees with no stdin and a four-second timeout. Suggestions are limited to HTTPS github.com on its default port. Discovery never calls credential fill, get, login or an SSH server. The generic Git helper protocol cannot list arbitrary accounts. Missing GCM, empty lists and errors do not disable manual preferences. Install [GCM](https://github.com/git-ecosystem/git-credential-manager) separately if desired. Linux users need to configure a [credential store](https://github.com/git-ecosystem/git-credential-manager/blob/main/docs/credstores.md) and may need an unlocked keyring and a working desktop session.

- **Sign in with GitHub** is a separate, explicit action. It runs `git-credential-manager github login --browser --url https://github.com` and leaves browser authentication and credential storage to GCM. The app discards the login command output and rereads the local username list. A single new username prefills the account editor. Otherwise choose the account from the list. Cancelling stops the helper, but a browser tab may stay open. This does not log out an existing session. See [GCM multiple accounts](https://github.com/git-ecosystem/git-credential-manager/blob/main/docs/multiple-users.md).
- Provider-specific discovery and sign-in cover GitHub.com through GCM. Git identity discovery also works offline without GCM. Local metadata cannot establish a current session or permission to push. Other services, SSH and custom hosts use manual setup. Your own credential helper or SSH configuration handles authentication.

## Apply and recovery

Preview replaces the pending batch in backend memory and creates a single-use ticket per eligible repository. Review up to 512 folders at a time. Tickets expire 30 minutes after the batch is ready. A new preview or a library edit invalidates the previous batch. Each application instance locks its library and serializes writes. Before writing, Rust rereads the repository, config origins, effective URLs and profile. Changes invalidate the preview.

Only ordinary working trees with their own direct `.git/config` are writable. Separate Git directories, linked worktrees, repositories with a worktrees registry, redirected metadata and ambiguous or unsafe local identities are read-only. A repository with more than 64 configured remotes or more than 64 fetch or push URLs on one remote exceeds the inspection limit. GitHub discovery accepts up to 512 labels. These limits keep large responses and batches manageable.

Each Git write targets the canonical local config file with `git config --file` and includes disabled. The app rechecks the target and previous direct value before writing. It rereads effective values afterwards. On failure it attempts to restore unchanged writes in reverse order and checks the resulting values. External editors do not share the app lock. Separate Git invocations cannot provide a transaction or eliminate races between a check and a write. Avoid simultaneous edits. Review the verified, restored and unresolved keys. A saved assignment with unresolved overrides shows **Review results**. If saving the library fails after Git succeeds, the UI reports the unsaved assignment separately.

No global or SSH settings are changed. Use trusted Git installations and trusted working trees. Executables resolve from known install directories or absolute GUI PATH entries. On Windows the Git for Windows installation can supply both Git and GCM. If Git is absent from a GUI session, install it or add its trusted directory to the session's PATH and restart the application. The runner clears Git environment redirections, keeps identity overrides and bounds subprocess output and duration. No general shell or filesystem capability is granted to the WebView.

## Storage

Commit Persona keeps the original application identifier so existing profiles, folders and the library lock stay in the same place. Close the previous app before opening this one.

Keep the app directory, library and lock as ordinary local entries. The app refuses links and Windows reparse points at those locations. It compares the saved file with the bytes it last loaded or wrote before applying tickets and before replacement. After an external edit, close the app, back up the edited file and reopen it before retrying. A library can contain up to 4,096 profiles and 4,096 folders within 8 MiB. An over-limit or incompatible file is preserved. Work on a backup if recovery is needed.

Never enter credentials in metadata fields. Known token formats and unsafe display controls are filtered, but arbitrary secrets can look like ordinary text. Keep Git, GCM and the app data directory under trusted control. Executable paths inside Git checkouts are excluded. The production window allows the bundled page only and denies popups. See the [security audit](../SECURITY_AUDIT.md) for verification and limitations.

The OS app data directory for `app.gitidentity.manager` contains `library.json` and a process lock. Typical parent folders are `%APPDATA%` on Windows, `~/Library/Application Support` on macOS and `$XDG_DATA_HOME` or `~/.local/share` on Linux. The file contains personal information in plain JSON. Protect it with the OS user account.

Schema 1 stores version, nextId, profiles with an optional username, and repository paths with profile IDs, remote names and push opt-ins. Older profiles without a username still load. A saved HTTPS preference supplies its existing username. An SSH alias stays separate. No snapshots, remote URLs, credential secrets, discovery responses or subprocess logs are stored. Writes validate a copy, flush and sync a same-directory temporary file and replace the live file. Future migrations should read a known version, validate, transform and replace through the same path. Unsupported or unreadable data prevents writes. Close the app, copy the original aside and restore a compatible file or rename it to start fresh.
