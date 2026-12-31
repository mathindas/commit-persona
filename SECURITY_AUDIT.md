# Commit Persona security audit

This report covers the build before the rename. The finding IDs, filenames and hashes below identify the original audited artifacts.

## Executive summary

This review covers the local 0.5.0 working tree on 30–31 December 2026. The most consequential issue concerned where Apply could write. A working tree could point to metadata outside the selected directory. The app now limits writes to an ordinary, directly owned Git configuration and rechecks that boundary during Apply and rollback. Other changes protect library edits, filter sensitive metadata, bound resource use and keep the dashboard from reporting a cancelled or unresolved operation as successful.

| Severity | Found | Fixed | Verified | Remaining |
|----------|-------|-------|----------|-----------|
| Critical | 0 | 0 | 0 | 0 |
| High | 1 | 1 | 1 | 0 |
| Medium | 4 | 4 | 4 | 0 |
| Low | 5 | 5 | 5 | 0 |
| Info | 1 | 1 | 1 | 0 |

Verified means the cited check exercised the changed behavior or validated a static control. A count of zero remaining findings does not imply full platform coverage. Severity reflects the likely local impact and prerequisites. The informational item is preventive hardening.

## Scope and method

Reviewed the live code, tracked changes and untracked application components, README, verification history, feature specification, plan, research, data model, IPC contract, tests, manifests, lockfiles, build script, configuration and desktop workflow. There was no repository AGENTS.md. The checkout was already modified and received concurrent UI, documentation and version updates from 0.4.0 to 0.5.0. The documentation reorganization moved the detailed recovery and storage guidance to [Git settings](docs/git-settings.md). The pre-edit Rust source was copied to an ignored directory for comparison. No Git history, staging area, global Git or SSH settings were changed by this review.

Used selected [OWASP ASVS](https://asvs.owasp.org/) controls for validation, output handling, data protection, configuration and business logic, with [CWE](https://cwe.mitre.org/data/definitions/59.html) classifications for root causes. This is a defensive source review and local verification, without an ASVS certification claim. All Git writes in tests used disposable repositories. Authentication was simulated. No commits, pushes, live login, signing, deployments or source uploads were performed.

## Architecture and controls reviewed

- **WebView** — Svelte renders dynamic strings as text. Reviewed account menus, profile editor, assignment, filters, settings, dialogs, SVGs, progress and error mapping. No raw HTML sink, arbitrary navigation link or credential logging was found in the application frontend. Only the appearance preference uses localStorage. Busy flags, refresh generations and per-repository revisions protect newer results. Vite runs locally in development.
- **IPC** — The local main window has ten explicitly generated app permissions in `build.rs` and `capabilities/main.json`. There are no remote grants or general shell, filesystem or dialog plugin permissions for JavaScript. The Rust picker supplies paths. Load validates the library on open. Save validates the resulting model. Remove checks exact references and Forget requires a registered ID. Refresh, Preview and Apply validate IDs, selections or stored tickets. Login has a fixed provider and cancellation only affects active login. A compromised authorized renderer would still have these app commands. The UI remains trusted to represent a human confirmation.
- **Rust and Git** — A mutex protects the library and plans. Four workers inspect repositories with a separate tool check. Rust launches an absolute executable directly, uses argument arrays, noninteractive stdin and fixed commands, clears Git redirection variables and preserves intentional identity overrides. Each stream has a 1 MiB limit. Git calls have an eight-second timeout. The runner kills and waits on a timed-out direct child. Errors cross IPC as categories. Reviewed application panic sites and process startup. Build and shell initialization failures can terminate startup. No application unsafe blocks were needed. OS thread creation failure remains possible under severe resource exhaustion.
- **Repository data** — Git resolves the root, common directory, branch, identities, scoped origins, rewrites and push destinations. Inspection does not call credential fill, fetch or push. Matching helper settings are classified without running arbitrary helper commands. Git still interprets includes. Private comparison records can contain raw values in backend memory. Writes use `git config --file` with includes disabled, direct-value checks and fixed-value replacement. Only user.name, user.email and the reviewed remote's pushurl may change. Unsupported destinations retain identity-only operation if identity and scope are safe. See [Git configuration](https://git-scm.com/docs/git-config), [worktrees](https://git-scm.com/docs/git-worktree) and [Rust Command](https://doc.rust-lang.org/std/process/struct.Command.html).
- **Authentication** — [Git Credential Manager](https://github.com/git-ecosystem/git-credential-manager/blob/main/docs/multiple-users.md) lists GitHub.com metadata with no UI and a four-second timeout. Explicit login alone uses browser mode, discards both streams and times out after 180 seconds. Commit details, SSH aliases, discovered labels and username hints do not prove authentication or authorization.
- **Persistence** — A process lock and validated schema-1 copy protect personal data. A same-directory temporary file is flushed, synced and persisted. Unix parent sync is best effort. Old profiles without usernames still load. Unknown fields or versions and unreadable data prevent replacement. Back up the library before recovery. Stored names, emails, profile preferences and repository paths are plaintext personal data.

## Findings, changes and evidence

### GIM-01 · High · Write scope could extend beyond the selected tree · CWE-59, CWE-367

`src-tauri/src/inspect.rs` in Git::inspect previously trusted Git's canonical common directory and a worktree count. A separate metadata directory could be writable even though the user reviewed only a working tree. Scope was not checked again between individual changes. Git::root in `runner.rs` now requires the selected directory to be within the resolved root. The new isolated check requires a direct ordinary .git directory and config, no redirection or worktree registry, and an exact canonical target. Git::change in `plan.rs` checks this around the prior-value read for forward writes and rollback. Results are reconciled against a fresh inspection.

**Evidence** — The new separate-directory and mid-Apply scope-change tests failed on the original code and passed after the change. The latter compares the entire original config. Existing worktree, included value, two-repository isolation, fetch preservation, stale input, rewrite and concurrent rollback tests passed. Separate Git directories and submodules using gitfiles are conservatively read-only. External editors do not participate in an atomic transaction with the app.

### GIM-02 · Medium · Inconsistent filtering of sensitive metadata · CWE-200

`model.rs`, `endpoint.rs` and `inspect.rs` previously used different checks for user information, paths and identity values. A recognizable synthetic credential marker reached serializable metadata. Local before-values could include text unsuitable for a preview. Shared checks now reject known credential patterns and unsafe directional controls, hide unsafe branch and remote metadata, prevent previews of unsafe direct identities and require proposed endpoints to round-trip.

**Evidence** — The new existing_metadata test failed before and passed after remediation. Existing credential-withholding, URL parsing and legacy-profile tests passed. Heuristics can reject legitimate names and cannot distinguish every opaque secret from normal text. Keep secrets out of identity fields, filenames and URL paths.

### GIM-03 · Medium · External library changes could be overwritten · CWE-367, CWE-59

`store.rs` previously relied on a cooperating process lock and cached data. An editor or sync tool could change the file and lose its edit on the next save. The store rejects linked or special entries, remembers the original bytes and checks the directory, lock and file before staging and before replacement. Plans::apply in `plan.rs` checks the store before Git changes.

**Evidence** — The new external_library test failed before and passed after remediation, preserving an incomplete external file byte for byte. Existing restart, locking, corruption and legacy tests passed. Restart after an external edit. Same-user races in the final filesystem operations and physical power loss remain outside this guarantee.

### GIM-04 · Medium · Oversized data and repeated operations · CWE-400

`store.rs` previously read the whole library before validation. `inspect.rs`, `discovery.rs`, `main.rs` and `plan.rs` lacked limits on several collections or operations. Excessive local input could consume memory, launch many Git calls or overlap dialogs. New limits are 8 MiB on disk, 4,096 profiles and 4,096 registrations, 512 selections per review, 512 discovery labels, 64 configured remote names and 64 URLs per direction per remote. Root validation uses a set. Drop guards release picker and refresh flags. Refresh subsets must be unique registered IDs. `src/App.svelte` filters and deduplicates queued refreshes.

**Evidence** — resource_limits_and_malformed_data_fail_closed, operation_guard_releases_on_return, output_limit_and_process_errors_are_structured, the stalled-child test and the 100-repository tests cover these controls. Limits apply after IPC deserialization. Large valid workloads can still take time.

### GIM-05 · Medium · Executable selection included checkout paths · CWE-426

Absolute PATH entries alone did not rule out repository-managed tools. `runner.rs` now checks canonical executable ancestors for a Git checkout. `discovery.rs` uses the same check for bundled GCM. The runner disables Git lazy fetching and removes additional askpass and provider token environment variables.

**Evidence** — repository_executables_are_not_installations rejects a synthetic tool under a checkout and a relative directory. Real Git integration and the fixed login command tests exercise normal resolution. This assumes trusted system installations, PATH, home directories and executable dependencies. It does not authenticate binaries or clean every possible inherited variable.

### GIM-06 · Low · Pending reviews had no age limit · CWE-613

`plan.rs` retained a single-use ticket until use, replacement or invalidation. An unused review could remain redeemable long after the user left it. A monotonic 30-minute batch lifetime now starts when preview completes. Apply clears expired tickets and consumes an eligible ticket before work begins.

**Evidence** — expired_review_clears_entire_batch advances the stored review age without sleeping, checks rejection and confirms no local identity write. Existing replay, replacement, partial and stale tests passed. Closing a dialog alone does not revoke a ticket. Tickets are internal references and require the authorized renderer.

### GIM-07 · Low · Login completion could race cancellation · CWE-362

`discovery.rs` and `src/App.svelte` now check cancellation before launching the helper, before listing, when returning to idle and on delivery to the UI. Previously a late success could surface an account editor after Cancel. The UI coalesces repeated cancellation.

**Evidence** — cancel_reaps_mock_helper_and_discards_late_success exercises a stalled test child, cancellation, a late result and idle state. Simulated Edge cancel and late-cancel passed. A browser tab can outlive GCM. Cancellation cannot undo credentials already saved by GCM.

### GIM-08 · Low · Saved assignments could be reported as verified despite drift · CWE-841

`src/Assignment.svelte` used the saved count for the heading and checkmark. Effective author or committer overrides can leave a successful save unresolved. Both indicators now require all items saved with no failure, inspection error or unresolved key. The removal dialog also keeps Cancel disabled during a mutation.

**Evidence** — The simulated inline case returns a saved assignment with unresolved email and checks the review heading and warning. The fully verified case still shows success. Effective values can change after the last inspection.

### GIM-09 · Low · Mutable CI inputs and retained checkout credentials · CWE-829

`.github/workflows/desktop.yml` followed moving action references and used default checkout credential persistence. Pinned checkout, setup-node, rust-toolchain and upload-artifact to full commits resolved from their public repositories. Disabled credential persistence, retained read-only contents permission, added backend-only tests and passed --locked to packaging.

**Evidence** — actionlint passed. Reviewed permissions, exact references and upload globs against [GitHub's secure use guidance](https://docs.github.com/en/actions/reference/security/secure-use). Hosted jobs were not dispatched. Review pins periodically. Runner images, apt packages and stable toolchains still move.

### GIM-10 · Informational · Explicit desktop navigation policy · CWE-939

`src-tauri/tauri.conf.json` and `src-tauri/src/main.rs` now select the main capability explicitly, separate development CSP from production, restrict scripts and form submissions, block workers in production and deny new windows. The configured main window is built in Rust with navigation limited to the local app page or the fixed debug development origin. The previous configuration already restricted capabilities and had a CSP. No working remote IPC access was observed.

**Evidence** — production_navigation_excludes_dev_and_remote_pages and the desktop compile check passed. Reviewed [Tauri capabilities](https://v2.tauri.app/security/capabilities/) and [CSP](https://v2.tauri.app/security/csp/). Inline styles remain enabled for UI styling. Development requires a trusted loopback server.

### GIM-11 · Low · A duplicate file descriptor could delay unlocking · CWE-667

The initial Unix run rejected the linked library on update but failed an assertion expecting Storage on immediate reopen. The original assertion did not capture the returned error. The same binary passed that test in isolation. A separate controlled test in `store.rs` confirmed that a duplicated lock descriptor kept the store Busy after its owner closed. A descriptor inherited during process creation could explain the intermittent failure. See [Rust file locking](https://doc.rust-lang.org/std/fs/struct.File.html#method.lock).

**Evidence** — A dedicated LibraryLock guard now calls unlock on drop. The duplicate-descriptor test failed before the fix and passed afterwards. It also checks that the current owner still excludes another opener, including after the old duplicate closes. The symlink test now reports the actual error on mismatch and still requires Storage. Forced process termination can bypass destructors, leaving the OS to release remaining handles.

## Files and test coverage

Paths in GIM-01 through GIM-11 are the implementation and workflow changes. Rust filenames without a directory are under `src-tauri/src/`. New tests live in `src-tauri/src/tests.rs`, `plan.rs`, `discovery.rs`, `store.rs`, `main.rs`, `tests/dashboard.test.mjs` and `tests/security.test.mjs`. The npm test script in `package.json` includes the capability, CSP and CI policy checks. Updated `README.md`, `VERIFICATION.md` and `specs/001-git-identity-manager/contracts/ipc.md`. The existing manifest and lockfile version edits were preserved. No dependency upgrades were required by the advisory results.

## Dependencies and distribution

- npm audit reported **0 vulnerabilities** across 222 dependencies, including development dependencies. The frontend uses Svelte, Lucide and Tauri API. Vite, Playwright, CLI, lint and type tools are build or test dependencies. No forced fix was run.
- Cargo Audit 0.23.0 scanned **392 dependencies** against **1,712 advisories** at RustSec database commit `3231c6234257742c4c9db43aa07cf9eaad7f9279`. It reported **0 vulnerabilities and 0 warnings**, with no ignores or target filters. The checker was absent initially. Its official Windows archive was checked against the published SHA-256 before use. Warnings about yanked packages during an abandoned source build of the checker concerned its own lockfile. The application scan covered the optional Tauri, dialog and build stacks as well as the backend. No actionable direct or transitive advisory was returned. These tools do not assess the system Git, GCM, OS WebView or runtime libraries.
- Vite produced index.html, one JavaScript asset and one stylesheet. The Rust build script generates the command manifest. No repository, app library, private key or signing input is configured as an app resource. The local GNU Windows configuration additionally bundles WebView2Loader.dll. CI targets NSIS on Windows, DMG on macOS and deb on Ubuntu. No release credentials were accessed or added.

## Verification record

Windows x64 with Git 2.52.0.windows.1, Node 24.13.0, npm 11.6.2, Rust GNU 1.101.0 and Tauri 2.13.1. Rust commands used `--manifest-path src-tauri/Cargo.toml`. A pre-existing MinGW toolchain, cached dependencies and the WebView2 loader were available. Table entries describe runs during this review. Earlier evidence in VERIFICATION.md belongs to its original builds.

| Check | Initial evidence | After changes |
| --- | --- | --- |
| `npm run lint` | Prettier flagged App.svelte and ProfileEditor.svelte during concurrent editing | Passed ESLint and Prettier |
| `npm run check` | Passed | Passed, zero errors and warnings |
| `npm test` | 6 passed | 9 passed including three new policy checks |
| `npm run build` | Passed | Passed, 187 transformed modules |
| `npm run test:ui` | Sandboxed Edge startup failed. Authorized retry against the updated dashboard passed 14 results | 15 passed using headless Edge and simulated IPC |
| `cargo fmt --check` | No initial diagnostic retained | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Compilation overlapped edits | Passed |
| `cargo test --locked` | Compilation overlapped edits | 31 library and 2 desktop command or policy tests passed |
| `cargo test --locked --no-default-features` | 22 original tests passed from a preserved copy | 31 passed |
| Four new disposable-repository and storage regressions | All four failed on the preserved sources | All four passed |
| `cargo check --locked --no-default-features --tests --target aarch64-apple-darwin` | No baseline | Passed, compilation only |
| Workflow and diff | Pre-existing tracked and untracked changes | actionlint and git diff --check passed, Git reported line-ending notices |

The sandbox initially denied Windows test execution and registry DNS access. Authorized retries used synthetic Git settings, local test binaries and public dependency metadata. A concurrent version change temporarily interrupted locked checks and a running baseline executable prevented one relink. Copies of the pre-edit source and sequential retries resolved both. The full Rust suites include 80 healthy, 10 missing and 10 invalid entries with bounded workers. Browser tests cover selection, profile creation, partial assignment, a late refresh after Apply, late login completion and saved yet unresolved settings. Browser and Rust test counts are independent.

## Native builds and package verification

**Windows x64.** The production Tauri build ran with `npm run tauri build -- --bundles nsis --config .local/windows-gnu.json --no-sign --no-binary-patching -- --locked`. The default GNU linker reported duplicate resource manifests. The final binary was linked with the existing project-local MinGW specs to omit GCC's extra manifest, retaining Tauri's common controls manifest. Used release optimization s, locked Cargo rustc with custom-protocol and stripped symbols, then `npm run tauri bundle -- --bundles nsis --config .local/windows-gnu.json --no-sign --no-binary-patching`. The local settings and DLL are machine-specific prerequisites. The default Windows test harness still reports the linker warning. The final application link completed without it.

7-Zip tested and extracted the NSIS archive. The executable and loader matched the release files by SHA-256. The app embedded the final JS and CSS asset names. The other entries were NSIS support libraries and an installer image. The installer reported NotSigned and requested asInvoker. Neither manifest requested administrator privileges. No installer was executed. The existing UI delivery under `artifacts/` is a different build with the same version and was left untouched.

| Verified Windows build output under src-tauri/target/release | SHA-256 |
| --- | --- |
| `bundle/nsis/Git Identity Manager_0.5.0_x64-setup.exe` | `e0914bc430d952d338bc3653ba7fed313b187d8e82c68572536243629862b778` |
| `git-identity-manager.exe` | `c0780970334fed68bc61fd49844f47ac3921e356521620915127947d76e57623` |
| `WebView2Loader.dll` | `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5` |

**Ubuntu 24.04.5 x64.** Cross-linked the locked release with custom-protocol using the local Ubuntu sysroot and Clang/LLD. Assembled a test deb in an ignored directory. Ran the extracted binary as an unprivileged user in QEMU with Linux 6.8.0-31-generic, Git 2.43.0, no network adapter, loopback, a temporary home and Xvfb. The package contained the app, a desktop entry and three icons. All five package checksums passed. The final deb SHA-256 was `a9e4a4351a5976c52803cd6997fb0dd0c5922eba27c3c3f00d35527bdd0e1cef`. A diagnostic guest boot encountered a virtual timer failure. The kernel's noapic option resolved that issue.

The Unix backend suite initially passed 31 of 32 tests. After GIM-11 all **33** passed with two test threads. The additional coverage includes config and store links, Unix access mode and duplicate lock descriptors. The real `tests/linux-smoke.sh` session exercised WebKitWebDriver, account creation, GTK folder selection, read-only preview, local Apply, preserved fetch URL, an unaffected second repository and drift detection. The separate `--load` session covered cold start, search during refresh, changes from another tool and 80 healthy, 10 missing and 10 invalid folders.

In the final offline guest run, the smoke, load and Rust test processes each returned exit code 0. All 33 backend tests passed again. The dashboard reported 33,882 ms with four workers for the 100-entry refresh and classified the expected 20 failures correctly. This timing reflects the virtual machine used for the test.

## Remaining risk and follow-up

1. Use trusted checkouts and trusted Git, GCM and SSH installations. Git reads applicable includes and the runner trusts the OS environment outside its explicit filtering. Use an ordinary private per-user app data directory. Protect its ancestors and backups with OS permissions. A user controlling the running process or able to swap files between checks is outside this trust boundary.
2. Avoid concurrent configuration edits during Apply. File replacement and individual Git writes are separate operations. After interruption, inspect the current repository and library before retrying. The tests cover controlled rollback and orphaned temporary data, not power loss or every possible filesystem race. A terminated helper's independently launched browser or descendants may persist.
3. Exercise Windows junctions, native WebView2 picker and installer/upgrade paths on a clean Windows machine. Run the macOS application and DMG on Apple hardware and the distribution build on native Ubuntu. This review did not dispatch hosted CI or execute installers. The Linux guest tests use a locally assembled package. Accessibility bus and X keyboard map warnings appeared in the guest. Screen reader support was not verified.
4. Live GitHub sign-in, real credential stores, SSH keys, server authorization and pushes were excluded by request. Mock tests establish local state transitions only. Do not infer an authenticated identity from a configured username or matching commit fields.
5. Verify distribution artifacts separately from development builds. Apply approved signing and release controls before publication, including Windows Authenticode, macOS Developer ID and notarization, and authenticated Linux release metadata. No signing credentials were created or changed. Repeat dependency checks and action pin review before release.

**CONDITIONAL PASS — Documented verification limitations and residual local risks remain.**
