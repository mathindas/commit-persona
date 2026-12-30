# Git Identity Manager

Inspect the identity Git would put on a commit, compare repositories with reusable profiles, and preview local configuration changes. The app runs on the desktop. It needs no server, service account, network probe or bundled Git.

## Use two identities

1. Open **Git setup** to see the installed Git executable, default credential helper and any GitHub.com labels available from Git Credential Manager (GCM).
2. In **Profiles**, create **Personal** with Alex Example and alex@example.test. Create **Work** with Alex Team and alex@team.example.test. Optionally set an HTTPS preference for code.example.test, explicit port 8443 and username alex-team. Enter only a username. Never paste tokens, keys or passwords into the app.
3. Select **Add Folder** and choose a local working tree or a folder inside it. Repeat with a second working tree. The app resolves both roots through Git.
4. Open **Configure** for the first row. Choose Personal and preview commit identity only. Check both the effective identity and the current local values. Select **Apply**.
5. Choose Work for the second repository. For a remote like `https://code.example.test:8443/org/sub/repo.git`, select that remote and opt into push configuration. Preview the dedicated push URL and then Apply. Its fetch URL, tracking settings, other remotes and the first repo stay unchanged.
6. **Refresh All** compares live results against each assignment. It also highlights changes since the previous inspection in this session, including changes to unassigned repositories. Edit a profile to change desired values, then preview and apply separately to each repo. Removing a profile shows affected repositories and clears assignments. Removing a registration leaves Git configuration intact.

For disposable commands and expected outcomes, see the [validation guide](specs/001-git-identity-manager/quickstart.md). [Verification results](VERIFICATION.md) list actual runs and gaps.

## Read the results

| UI term | Meaning |
| --- | --- |
| Commit identity | Effective author and committer from Git in this process. An IDE or terminal with different environment values can see different results. Source labels refer to user.name and user.email. |
| Push destination | A remote and its effective push URLs. Choose a fork or mirror explicitly. A selected remote can differ from the branch default. |
| Configured username | An HTTPS hint supplied to Git. A helper can ignore it or reuse a cached credential. |
| Configured SSH alias | The SSH endpoint in the URL. SSH handles keys and host resolution. |
| Discovered account or credential label | Metadata returned locally by an adapter. An opaque label such as oauth2 is only a label. |
| Matches profile | Both identities match, plus the dedicated push setting when requested. This does not verify credentials, account ownership or push rights. |

### Transports and discovery

The same Git code handles public and private servers. Offline fixtures cover github.com, a self-hosted GitLab-style hostname, a private host with nested paths and explicit ports, and SSH aliases. No live provider or push permissions were tested. GitLab, Bitbucket, Azure Repos, Gitea, Forgejo and other hosts can use the same supported syntax without an adapter.

- For HTTPS the app writes a **single repository-local remote.<name>.pushurl** with a username. This scopes a hint to one remote even when multiple remotes share a host. It preserves host, port and path. A username with @ uses %40 in the URL. Enter the explicit port when the URL includes it. Consult [Git credentials](https://git-scm.com/docs/gitcredentials) and [remote behavior](https://git-scm.com/docs/git-remote).
- For `git@lab:group/repo.git` or `ssh://git@lab:2222/team/repo.git`, enter lab as source and lab-work as the new alias. The app preserves syntax, SSH user, port and path. A new alias can point at an entirely different server. It must already work in the user's SSH setup.
- Multiple push targets, inherited push URLs, rewrites, unsupported authorities, passwords, token-like user information and URLs with queries or fragments are protected. Unknown endpoints are withheld. Conservative parsing excludes IPv6 literals, unusual escape sequences and nonstandard remote names. Identity-only Apply stays available for unsupported transports. A dedicated push URL persists until edited in Git or replaced through a subsequent push preview.
- Optional [GCM GitHub listing](https://github.com/git-ecosystem/git-credential-manager/blob/v2.6.1/src/shared/GitHub/GitHubHostProvider.Commands.cs) runs `git-credential-manager github list --no-ui --url https://github.com` outside working trees with no stdin and a four-second timeout. Suggestions are limited to HTTPS github.com on its default port. It never calls credential fill, get, login or an SSH server. The generic Git helper protocol cannot list arbitrary accounts. Missing GCM, empty lists and errors do not disable manual preferences. Install [GCM](https://github.com/git-ecosystem/git-credential-manager) separately if desired. Linux users need to configure a [credential store](https://github.com/git-ecosystem/git-credential-manager/blob/main/docs/credstores.md) and may need an unlocked keyring and a working desktop session.

### Apply and recovery

Preview stores one short-lived plan in backend memory. Its ticket selects the only plan eligible for Apply. Each application instance locks its library and serializes writes. Before writing, Rust rereads the repository, config origins, effective URLs and profile. Changes invalidate the preview. Linked worktrees sharing configuration, symlinked config files and ambiguous local identity entries are read-only.

Each Git write targets the canonical common config file with `git config --file` and includes disabled. The app checks the previous direct value immediately before writing. It rereads effective values afterwards. On a failed write it walks successful writes backwards, restoring a field only if the current local value still matches the app's write. A concurrent external editor does not share the app lock. Separate Git invocations cannot provide a transaction or eliminate races between a check and a write. Review the reported verified, restored and unresolved keys. A saved assignment may show drift when author, committer or environment overrides win. If saving the library fails after Git succeeds, the UI reports the unsaved assignment separately.

No global or SSH settings are changed. Use trusted Git installations and trusted working trees. Executables resolve from known install directories or absolute GUI PATH entries. On Windows the Git for Windows installation can supply both Git and GCM. If Git is absent from a GUI session, install it or add its trusted directory to the session's PATH and restart the application. The runner clears Git environment redirections, keeps identity overrides and bounds subprocess output and duration. No general shell or filesystem capability is granted to the WebView.

### Storage

The OS app data directory for `app.gitidentity.manager` contains `library.json` and a process lock. Typical parent folders are %APPDATA% on Windows, ~/Library/Application Support on macOS and $XDG_DATA_HOME or ~/.local/share on Linux. The file contains personal information in plain JSON. Protect it with the OS user account.

Schema 1 stores version, nextId, profiles and repository paths with profile IDs, remote names and push opt-ins. No snapshots, remote URLs, credential secrets, discovery responses or subprocess logs are stored. Writes validate a copy, flush and sync a same-directory temporary file and replace the live file. Future migrations should read a known version, validate, transform and replace through the same path. Unsupported or unreadable data prevents writes. Close the app, copy the original aside and restore a compatible file or rename it to start fresh.

## Develop and build

Install Node 24, stable Rust with rustfmt and Clippy, recent Git (2.42+ recommended for the orphan worktree test), and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/).

| Platform | Build environment and WebView | Local package command |
| --- | --- | --- |
| Windows x64 | Visual Studio C++ desktop tools, Windows SDK, MSVC Rust and WebView2 Runtime | `npm run tauri build -- --bundles nsis` |
| macOS arm64 | Xcode command line tools and system WKWebView | `npm run tauri build -- --bundles dmg` |
| Ubuntu 24.04 LTS x64 | GTK 3, WebKitGTK 4.1 and development packages in the CI workflow | `npm run tauri build -- --bundles deb` |

```sh
npm ci
npm run tauri dev
```

Vite binds to localhost port 1420. The desktop shell provides IPC and the native folder picker. A browser-only tab cannot manage repositories.

```sh
npm run format
npm run lint
npm run check
npm test
npm run build
npx --no-install playwright-core install chromium --only-shell
npm run test:ui
cd src-tauri
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked -- --nocapture
cargo test --locked --no-default-features mixed_hundred -- --nocapture
```

The UI test serves the compiled frontend on loopback and uses simulated desktop messages in a fresh headless browser. If Edge is installed on Windows, skip the Chromium download and set `$env:TEST_BROWSER = "msedge"` in PowerShell before running `npm run test:ui`.

Use `cargo test --locked --no-default-features` for the backend without WebView development libraries. The tests build disposable local Git fixtures and substitute discovery. The benchmark times inspection separately from fixture creation. No commits or pushes are needed. Build from the project root with the platform command above. See [CI](.github/workflows/desktop.yml) for the native matrix. Packages go under src-tauri/target/release/bundle.

These are development artifacts. The CI jobs have no release signing credentials. Public Windows distribution needs [Authenticode signing](https://v2.tauri.app/distribute/sign/windows/). Direct macOS distribution needs [Developer ID signing and notarization](https://v2.tauri.app/distribute/sign/macos/). Ad hoc signatures are not Developer ID signatures. Sign Linux release metadata according to the distribution channel.

## Code and extension points

- `src/App.svelte`, `ProfileEditor.svelte`, `domain.ts` and CSS handle the UI, typed IPC values, filters and drift comparison. Svelte supplies reactivity, Lucide supplies icons and the Tauri API provides invoke and progress channels.
- `src-tauri/src/main.rs` exposes the [narrow commands](specs/001-git-identity-manager/contracts/ipc.md) and uses the official Rust dialog plugin. The Tauri shell embeds static Vite output. The build manifest and main-window capability allow only the app commands.
- `model.rs`, `endpoint.rs` and `plan.rs` separate validation and Git changes from presentation. Add transport support by extending Transport, parsing, round-trip rendering, scope checks and plan verification. Cover sanitization and fetch preservation before enabling writes.
- `runner.rs`, `inspect.rs`, `refresh.rs` and `discovery.rs` provide Git and the bounded refresh queue. To add a discovery adapter, implement Adapter, supply explicit service scope and metadata parsing, and wire it to Tools and the suggestion filter. Test all five discovery states. Keep provider-specific code out of remote parsing.
- `store.rs` uses serde and serde_json for typed persistence and IPC, tempfile for atomic replacement, dunce for Windows-compatible canonical paths and wait-timeout in the runner for bounded processes. The [plan](specs/001-git-identity-manager/plan.md) links further design notes.
