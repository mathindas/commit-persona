# Verification for Commit Persona

## Commit Persona 0.5.0

The app and window title are **Commit Persona**. The package, executable stem and workflow artifact prefix are `commit-persona`. The original Tauri identifier is unchanged so both versions use the same library and lock. The generated NSIS script uses the new product name as its installation directory and uninstall key. Removing app data in either uninstaller can affect both versions.

- The new name and storage test failed against the previous configuration and passed after the rename. Lint, Svelte and TypeScript checks, 10 JavaScript tests, Vite build, actionlint, Rust formatting and locked all-target Clippy passed. Headless Edge passed 15 results with simulated IPC, including checks for the page title and visible name. The dashboard and six walkthrough screenshots use synthetic data.
- Both Rust desktop tests passed on Windows. Windows denied execution of the debug library test binaries with and without desktop features, including retries outside the sandbox. All 31 backend tests passed with `cargo test --release --manifest-path src-tauri/Cargo.toml --locked --offline --no-default-features`, including the mixed 100-repository case. The MinGW debug test linker reported duplicate resource manifests. The release used the local MinGW manifest configuration and linked without that warning.
- The source package uses a single `commit-persona/` directory. An offline npm install dry run, locked Cargo metadata and all 10 JavaScript tests passed in the staged tree.
- On Ubuntu 24.04.5 in offline QEMU, the cross-built release passed both native runs of `tests/linux-smoke.sh` and all 33 backend tests passed. The local test deb installed into the disposable filesystem as `/usr/bin/commit-persona`. The WebKit checks verified the new title and header, GTK picker, preview, Apply and refresh. The load run read the existing schema from the original app data directory and correctly reported 80 healthy and 20 deliberately invalid or missing repositories.
- Windows x64 executable and NSIS version resources report Commit Persona 0.5.0. The release contains the expected JS, CSS and favicon asset names. 7-Zip tested both archives. The extracted executable and WebView2 loader matched the originals by SHA-256 in each. The packages are unsigned. No Windows installation, upgrade, live login or macOS runtime test was performed.

| Windows x64 artifact | SHA-256 |
| --- | --- |
| `commit-persona.exe` | `97b6d547e5147f88dd3bd4e414afb1a063705a7870826c25c4fd1ab7f0d5cf19` |
| `Commit Persona_0.5.0_x64-setup.exe` | `70d40bc4168145723543649935fe7c7b347d6a564ed3406e70275b33709d20a5` |
| `commit-persona-0.5.0-windows-x64-portable.zip` | `2ae470971bb23128f86d514f01251b9cc1029eeca1fd327105cd31732dfd5dbf` |

The remaining entries describe earlier builds under the previous product name. Their artifact hashes apply only to those builds.

## Audited 0.5.0 build · 31 December 2026

The [security audit](SECURITY_AUDIT.md#native-builds-and-package-verification) identifies the exact builds tested. The unsigned Windows NSIS installer under `src-tauri/target/release/bundle/nsis` has SHA-256 `e0914bc430d952d338bc3653ba7fed313b187d8e82c68572536243629862b778`. 7-Zip validated it and both extracted application files matched the release hashes. The final link used the existing MinGW manifest configuration. No installer was executed. The separately recorded UI delivery below was left intact.

On Ubuntu 24.04.5 x64 in offline QEMU, the cross-built application passed the native WebKit and GTK smoke test with disposable Git repositories. This covered the actual picker, preview, Apply, fetch preservation, repository isolation and Refresh. The 100-entry load test also passed. The initial Unix test suite had one failure on immediate reopen. A duplicate-descriptor regression reproduced lock retention. After explicit unlocking, all 33 Linux backend tests passed, including the unchanged symlink rejection requirement. These runs used a local test deb, outside hosted CI.

## Windows UI delivery 0.5.0

The local UI delivery is `artifacts/Windows-x64-0.5.0/git-identity-manager.exe` with SHA-256 `bb80bdf1d5bebc9ad7453017ce76088abb309602dfed173138ba84f577f2a7c4`. It embeds `index-BXPtZTNQ.js` and `index-zj8luua2.css`. The NSIS installer and portable archive passed integrity and extracted-file checks. Both are unsigned.

The last local run passed 15 Edge test results with simulated Tauri commands, nine JavaScript tests, 31 Rust library tests without desktop features and two Rust desktop tests. Windows denied execution of the library test binary in a combined release run, so the Rust results are from separate runs. MinGW warned about multiple manifests when linking the test harness. The packaged app used the local manifest linker configuration and built without that warning. The native folder picker, live GitHub login and installation were not exercised in this UI run.

## 0.5.0 security changes

See the [security audit](SECURITY_AUDIT.md) for the complete findings, limits, commands, environment and residual risks. Results below this section describe earlier builds, including a different build with the same version number.

- On Windows x64 the locked default Rust suite passed 31 library tests and two desktop boundary tests. The locked backend-only suite passed 31 tests. Formatting and all-target Clippy with warnings denied passed. The macOS ARM64 backend and tests passed a cross-target Cargo check. No macOS application was run.
- ESLint, Prettier, Svelte, TypeScript, the Vite build, six domain tests and three security policy tests passed. Headless Edge reported 15 passing results with simulated Tauri IPC, including late sign-in completion after cancellation and unresolved Git settings after saving. These runs did not open the Windows native dialog.
- npm audit reported zero vulnerabilities. Cargo Audit 0.23.0 reported zero vulnerabilities and zero warnings for 392 Cargo dependencies. The actionlint workflow check passed locally.

## Earlier 0.5.0 Windows account picker and dialogs

- Windows 11 x64. The production frontend built successfully. Svelte, TypeScript, ESLint, Prettier and six domain tests passed.
- Rust formatting, release Clippy with warnings denied, and all 31 core library tests passed. An isolated run without the desktop feature used disposable Git repositories. The 100-entry refresh found 80 valid repositories, 10 missing paths and 10 non-repositories. The first result took 1 ms and all results took 49,327 ms with four concurrent workers. The median time for a valid repository was 2,370 ms and the 95th percentile was 3,206 ms. Other builds were running at the same time.
- Headless Edge reported 14 passing results with simulated Tauri commands. The scroll checks moved the content to the bottom of Settings, assignment, preview and results, then verified that each title, close control and footer action stayed in place and remained reachable. They exercised single-folder and six-folder flows, switching back from preview, a visible push URL change with technical details collapsed, and closing without applying.
- Visual inspection used synthetic accounts in both themes, including the minimum 880 × 620 window, long account labels, and long repository paths. The updated picker supports keyboard navigation, searching by username and email, and creating an account without leaving the selected folders.
- The Windows x64 app and unsigned NSIS installer report version 0.5.0. The release executable contains the production JavaScript and CSS asset names. Both the portable ZIP and the installer passed 7-Zip integrity checks. SHA-256 hashes of the app and WebView2 loader extracted from both matched the release files.
- The native Windows folder picker, provider sign-in and installer were not run end to end. Source stayed local. No hosted, macOS or Linux runs for this version.

## 0.4.0 Windows dashboard redesign

- Windows 11 x64, build 26300, Git 2.52.0.windows.1. All 22 Rust release tests passed using disposable repositories. Rust formatting and Clippy with warnings denied passed.
- The mixed 100-entry refresh returned 80 valid repositories, 10 missing folders and 10 non-repositories. The first result arrived in 2 ms and the refresh finished in 41,076 ms with a peak of four workers. Healthy entries took 1,689 ms at the median and 3,706 ms at the 95th percentile. These timings come from one local run with other checks running concurrently.
- The browser tests simulate Tauri commands. They include selecting folders before adding any accounts, creating accounts from the individual and bulk pickers, keyboard search, range selection, account filtering, partial assignment failures and a 100-row refresh with a late response after Apply.
- The Windows native folder picker, real provider sign-in and installer execution were outside this run. Source and checks stayed local. No macOS, Linux or hosted runs for 0.4.0.

## 0.3.0 Windows dashboard and bulk assignment

- The Windows release suite passed 22 Rust tests. New tests cover registering folders with no profiles, applying one profile to a subset, preserving the untouched repository and stored assignments, rejecting duplicate or reused tickets, and isolating missing and stale folders. Formatting and Clippy with warnings denied passed.
- All six domain tests and 11 reported headless Edge test results passed. Scenarios include adding folders before accounts, creating an account from the single and group menus, using discovered identities, cancellation, filtered selection, assigning two of three folders, partial failure, theme persistence and late results during a 100-folder refresh. TypeScript, Svelte, ESLint, Prettier and the production build passed.
- The Windows x64 executable and unsigned installer report version 0.3.0. 7-Zip tested both the installer and portable ZIP. SHA-256 checks matched the extracted app and WebView2 loader from both packages to the release files.
- UI tests used simulated Tauri IPC. Rust tests used disposable repositories. The Windows native multi-folder dialog, live GitHub sign-in and installer execution were not exercised end to end. Hosted jobs remain pending. macOS and Linux were not tested for this version.

## 0.2.1 Windows identity discovery

- GitHub usernames, global Git identity and configured authors from registered folders are listed separately. Matching commit details are deduplicated. Username is editable even without a push preference. Older profiles without this field still load.
- The Windows release suite passed 20 Rust tests, including a synthetic GitHub account alongside a different global email, a repository override, unavailable discovery and username persistence. Formatting and Clippy passed.
- Six domain tests and seven headless Edge test results passed. The mixed-account scenario checks two separate rows, prefilled name and email, an empty username until supplied, saving and reopening the editor. A screenshot review at 880 × 620 confirmed the three account fields fit in dark mode. Svelte, TypeScript, ESLint, Prettier and the production build passed.
- The Windows x64 executable and unsigned installer both report 0.2.1. The installer and portable ZIP passed 7-Zip validation. Both extracted copies of the executable and loader matched the release files by SHA-256.
- Tests used disposable Git repositories and simulated provider data. No live account sign-in or native installer execution was performed. Hosted builds remain pending. macOS and Linux were not run for this revision.

## 0.2.0 Windows account workflow

The Windows x64 build now opens on Accounts and keeps the version 1 library. Existing profiles appear as accounts. The Folders tab and native picker require a saved account.

- Svelte and TypeScript checks reported zero errors and warnings. ESLint, Prettier, the Vite production build and all five domain tests passed.
- Headless Edge ran the production frontend against simulated Tauri IPC at 1260 × 820, 1024 × 720 and 880 × 620. The tests cover empty startup, discovery, sign-in completion and cancellation, manual setup, deleting the last account, remembered dark mode, the preselected account in the folder dialog, and the 100-entry refresh scenario. The Save button was checked at the smallest desktop size.
- Rust formatting and Clippy with warnings denied passed. All 17 Rust tests passed on Windows using disposable repositories. The 100-repository run returned 80 healthy, 10 missing and 10 invalid results in 25.77 seconds with four workers. The added tests check the fixed login command and sign-in concurrency and cancellation state.
- The release executable and unsigned NSIS installer reported version 0.2.0. Both the installer and portable ZIP passed 7-Zip testing. The extracted executable and WebView2 loader from each package matched the release files by SHA-256.

No real accounts were signed in, no live access was checked and no provider credentials were used. The updated native picker, browser authentication and installer execution were not tested end to end. No hosted jobs ran. Linux and macOS results below belong to the earlier build.

## Previous release 0.1.0

Local results from 30 December 2026. The [README](README.md) gives setup and normal build instructions. The [desktop workflow](.github/workflows/desktop.yml) defines frontend, Rust, integration and packaging checks on three native runners. It passed actionlint 1.7.12 locally. The project was kept local by request. No GitHub Actions jobs were dispatched.

## Platform evidence

| Platform | Checks performed | Outstanding |
| --- | --- | --- |
| Windows 11 26H2, build 10.0.26300.10248, x64 | Release app, native desktop smoke, Git integration, storage, dashboard tests, NSIS installer and portable archive | Installer execution, signing and Windows Server 2022 MSVC CI |
| macOS 15 arm64 target | Compiled the Rust backend library for aarch64-apple-darwin from Windows | macOS testing was skipped by request. No completed desktop build or DMG. |
| Ubuntu 24.04.5 LTS x64, Linux 6.8.0-31-generic | Cross-built release app and .deb. All 15 Rust tests and the packaged desktop smoke test passed in a QEMU guest with Git 2.43.0 | Hosted CI and native packaging on a Linux build host |

The [Ubuntu Base](https://cdimage.ubuntu.com/ubuntu-base/releases/24.04/release/) guest used the distribution's kernel, libraries and Git. The backend test executable was cross-linked on Windows for x86_64-unknown-linux-gnu, then executed inside QEMU 11.2 with two emulated CPUs and no network adapter. Disposable working trees and the persistence test used Linux tmpfs. Restart here means closing and reopening the store. See the [walk-through](specs/001-commit-persona/quickstart.md) for manual checks.

## Automated checks

- Node 24.13.0 and npm 11.6.2. Clean `npm ci`, Prettier, ESLint, strict Svelte and TypeScript checks, four domain tests and the Vite production build passed. Svelte reported zero errors and warnings. npm warned about ESLint 9, a development dependency.
- The compiled frontend passed a Playwright test in headless Edge at 1024 × 720. A simulated Tauri channel delivered 40 of 100 rows, paused while search and navigation were exercised, then finished incrementally. The dashboard reported the expected 10 missing and 10 invalid folders. A second refresh delivered the first repository's old snapshot after Apply. The new identity and matching profile remained visible.
- Rust 1.101.0, Tauri 2.13.1 and Git for Windows 2.52.0.windows.1. Formatting and Clippy with warnings denied passed. All 15 Rust tests passed using isolated Git config and disposable repositories. Coverage includes profile separation, port and path preservation, both SSH syntaxes, separate push hosts, branch defaults, worktrees, includes, ambiguous rewrites, unsafe URL redaction, stale previews, rollback with a concurrent edit, discovery failures, timeout, Unicode paths, restart, locking and incompatible data.
- The storage test simulates an incomplete temporary file and reopens the library after replacement. It does not simulate device power loss. No live authentication, network push, remote permissions or key selection was tested.

Selected verification commands from `src-tauri` with the appropriate targets installed and the Windows loader on PATH for the GNU test harness.

```sh
cargo fmt --check
cargo clippy --release --locked --features custom-protocol --all-targets -- -D warnings
cargo test --locked --release --features custom-protocol -- --nocapture
cargo test --locked --release --features custom-protocol mixed_hundred -- --nocapture
cargo check --locked --no-default-features --tests --target x86_64-unknown-linux-gnu --target aarch64-apple-darwin
cargo build --locked --release --no-default-features --lib --target x86_64-unknown-linux-gnu --target aarch64-apple-darwin
```

## Refresh measurements

The real Git test registered 80 initialized working trees with a custom HTTPS origin, 10 missing paths and 10 ordinary directories. It used one fake discovery call per cycle. Times exclude fixture setup and browser rendering. The first result was a failure for a missing path. All 100 results arrived in each run.

| Release run | First row | Total | Peak workers | Healthy median | Healthy p95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Windows x64, full Rust suite | 2 ms | 30.337 s | 4 | 1,336 ms | 2,023 ms |
| Windows x64, standalone repeat | <1 ms | 44.933 s | 4 | 2,069 ms | 3,250 ms |
| Windows x64, final verification alongside the Ubuntu guest | 1 ms | 38.594 s | 4 | 1,731 ms | 2,880 ms |
| Ubuntu x64, full Rust suite, QEMU | 13 ms | 14.230 s | 4 | 694 ms | 844 ms |

CPU emulation and an in-memory filesystem make the guest timings specific to that setup. They cannot establish a performance advantage for either operating system.

The packaged Ubuntu app also passed a separate 100-entry WebKitGTK test. After cold start the test changed a repository in the terminal and selected Refresh All. Search narrowed the list to the requested repository while the dashboard still showed “Inspecting 1 of 100”. The external edit appeared, and clearing the filter showed 80 successful results, 10 missing paths and 10 non-repositories. Git setup reported 23,931 ms and four concurrent workers. This is the app's reported refresh time, which excludes test setup and launch.

Git process startup was a major cost. A simple single-remote inspection now uses six CLI calls. It combines root and common directory resolution, avoids redundant fetch resolution in the absence of rewrite rules, skips absent credential queries and uses the Git for Windows binary directly when available. The test checks incremental progress and worker bounds. Timing varies with host load and Git configuration. The headless UI test is separate from this timing. The 100-entry native desktop session was stopped before interactive verification finished.

## Interactive Windows checks

Used WebView2 and a synthetic local environment. An earlier release build detected Git and GCM 2.6.1. GitHub.com enumeration returned no entries with the test credential store disabled. Created a Studio profile, used the native folder picker to select a nested folder, and checked the resolved root, inherited name and branch. Previewed and applied the profile with a dedicated HTTPS push URL on origin.

Git independently reported the original fetch endpoint `https://code.example.test:8443/teams/test/sample.git` and push endpoint `https://taylor-studio@code.example.test:8443/teams/test/sample.git`. The app reported verified name, email and push URL. A terminal edit followed by Refresh All showed drift. The persisted registration and profile contained no remote URLs. The test library was removed from the app's live data directory. The final build was relaunched, but the full interactive walkthrough was not repeated after the last refinements.

## Local Windows artifacts

The host lacked the MSVC SDK. The local release used the x86_64-pc-windows-gnu Rust toolchain, GCC 16.2, the custom-protocol feature, size optimization and symbol stripping. MinGW reported duplicate resource manifests while linking the test executables. The app build suppressed GCC's default-manifest.o via a local specs file and retained Tauri's manifest. Tauri's NSIS bundler ran with binary patching and signing disabled. The normal Windows CI job uses MSVC.

The untracked delivery folder `artifacts/` contains the unsigned NSIS setup executable, portable ZIP, extracted Windows-x64 folder and SHA256SUMS.txt. Windows reported both the app and the installer as unsigned. The Microsoft signature on WebView2Loader.dll was valid. Both x64 binaries extracted from the installer and the ZIP matched the release files by SHA-256. The NSIS archive test passed. The installer was not run. Launch `git-identity-manager.exe` with the DLL beside it, Git installed and the WebView2 Runtime available.

## Ubuntu package and native WebView

The Linux application was cross-compiled on Windows with Rust, Clang and LLD against an Ubuntu 24.04 x64 library tree. It uses the same embedded frontend as the Windows build. The unsigned Debian package was assembled locally from the ELF executable, a desktop entry and three icons. On Ubuntu, dpkg-deb read the package metadata and extracted the files. All five file checksums passed. The test exercised the extracted application without installing packages into the host system or testing an apt upgrade.

The [desktop smoke test](tests/linux-smoke.sh) ran as an unprivileged guest user in Xvfb at 1280 × 900 with WebKitGTK 2.44.0, a temporary home directory and two disposable Git repositories. The test created a profile, selected a nested folder in the real GTK dialog, verified the inherited identity and custom push host, previewed changes and checked that Git was still unchanged before Apply. It verified the local name and email, unchanged fetch URL, separate inherited identity in the second repository and drift after a terminal edit. The minimal guest reported missing accessibility bus support and nonfatal keyboard mapping warnings. Screen reader behavior was not tested.
