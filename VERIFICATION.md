# Verification for Git Identity Manager 0.1.0

Local results from 30 December 2026. The [README](README.md) gives setup and normal build instructions. The [desktop workflow](.github/workflows/desktop.yml) runs the frontend, Rust, integration and packaging checks on three native runners. It passed actionlint 1.7.12 locally. This standalone repository had no remote or hosted run at delivery.

## Platform evidence

| Platform | Checks performed | Outstanding |
| --- | --- | --- |
| Windows 11 26H2, build 10.0.26300.10248, x64 | Release app, native desktop smoke, Git integration, storage, dashboard tests, NSIS installer and portable archive | Installer execution, signing and Windows Server 2022 MSVC CI |
| macOS 15 arm64 target | Compiled the Rust backend library for aarch64-apple-darwin and checked its test code from Windows | Native build, WKWebView, storage and Git tests, desktop smoke, DMG packaging and notarization |
| Ubuntu 24.04 LTS x64 target | Compiled the Rust backend library for x86_64-unknown-linux-gnu and checked its test code from Windows | Native build, WebKitGTK, storage and Git tests, desktop smoke and .deb packaging |

Only Windows ran the application. Cross-compilation used Rust standard libraries for the indicated targets and excluded the desktop feature. It gives no evidence of native WebView behavior or OS-specific file replacement. Use the [walk-through](specs/001-git-identity-manager/quickstart.md) on a desktop to supplement the automated jobs.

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

The real Git test registered 80 initialized working trees with a custom HTTPS origin, 10 missing paths and 10 ordinary directories. It used one fake discovery call per cycle. Times exclude fixture setup and browser rendering. The first result was a failure for a missing path. All 100 results arrived in both runs.

| Windows x64 release run | First row | Total | Peak workers | Healthy median | Healthy p95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Full Rust suite | 2 ms | 30.337 s | 4 | 1,336 ms | 2,023 ms |
| Standalone repeat | <1 ms | 44.933 s | 4 | 2,069 ms | 3,250 ms |

Git process startup was a major cost. A simple single-remote inspection now uses six CLI calls. It combines root and common directory resolution, avoids redundant fetch resolution in the absence of rewrite rules, skips absent credential queries and uses the Git for Windows binary directly when available. The test checks incremental progress and worker bounds. Timing varies with host load and Git configuration. The headless UI test is separate from this timing. The 100-entry native desktop session was stopped before interactive verification finished.

## Interactive Windows checks

Used WebView2 and a synthetic local environment. An earlier release build detected Git and GCM 2.6.1. GitHub.com enumeration returned no entries with the test credential store disabled. Created a Studio profile, used the native folder picker to select a nested folder, and checked the resolved root, inherited name and branch. Previewed and applied the profile with a dedicated HTTPS push URL on origin.

Git independently reported the original fetch endpoint `https://code.example.test:8443/teams/test/sample.git` and push endpoint `https://taylor-studio@code.example.test:8443/teams/test/sample.git`. The app reported verified name, email and push URL. A terminal edit followed by Refresh All showed drift. The persisted registration and profile contained no remote URLs. The test library was removed from the app's live data directory. The final build was relaunched, but the full interactive walkthrough was not repeated after the last refinements.

## Local Windows artifacts

The host lacked the MSVC SDK. The local release used the x86_64-pc-windows-gnu Rust toolchain, GCC 16.2, the custom-protocol feature, size optimization and symbol stripping. MinGW reported duplicate resource manifests while linking the test executables. The app build suppressed GCC's default-manifest.o via a local specs file and retained Tauri's manifest. Tauri's NSIS bundler ran with binary patching and signing disabled. The normal Windows CI job uses MSVC.

The untracked delivery folder `artifacts/` contains the unsigned NSIS setup executable, portable ZIP and SHA256SUMS.txt. Windows reported both the app and the installer as unsigned. The generated installer script includes WebView2Loader.dll. Both ZIP members matched their input SHA-256 digests. Extract both files together and launch `git-identity-manager.exe` with Git and WebView2 installed. The loader alone cannot replace the WebView2 Runtime.
