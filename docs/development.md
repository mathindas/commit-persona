# Development guide

[Back to the README](../README.md) · [Git settings](git-settings.md) · [Desktop checks](https://github.com/mathindas/commit-persona/actions/workflows/desktop.yml)

## Develop and build

Install Node.js 24, stable Rust with rustfmt and Clippy, Git 2.31 or newer, and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/).

| Platform | Build environment and WebView | Local package command |
| --- | --- | --- |
| Windows x64 | Visual Studio C++ desktop tools, Windows SDK, MSVC Rust and WebView2 Runtime | `npm run tauri build -- --bundles nsis` |
| macOS arm64 | Xcode command line tools and system WKWebView | `npm run tauri build -- --bundles dmg` |
| Ubuntu 24.04 LTS x64 | GTK 3, WebKitGTK 4.1 and development packages in the CI workflow | `npm run tauri build -- --bundles deb` |

Run from the repository root.

```sh
npm ci
npm run tauri dev
```

Vite binds to localhost port 1420. The desktop shell provides IPC and the native folder picker. A browser-only tab cannot manage repositories.

## Run the checks

Use `npm run format` to apply formatting before committing. The following commands check the source, build the frontend and run the tests.

```sh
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

### Test the Ubuntu package

On Ubuntu 24.04 x64, install the packages listed in the Linux step of the desktop workflow, including WebKitWebDriver, Xvfb and the X11 tools. From the project root run the following after building the `.deb` package.

```sh
pkgdir=$(mktemp -d)
dpkg-deb --extract src-tauri/target/release/bundle/deb/*.deb "$pkgdir"
bash tests/linux-smoke.sh "$pkgdir/usr/bin/commit-persona"
bash tests/linux-smoke.sh "$pkgdir/usr/bin/commit-persona" --load
```

The first run adds a manual account in the app, opens the native folder picker on a nested folder, applies commit metadata, checks the second repository and refreshes after an external edit. The second run starts with 100 registrations and searches while the desktop app inspects them. The script creates an isolated home, uses a private virtual display and connects to WebKitWebDriver over loopback on port 4455. Run one instance at a time. See [Tauri WebDriver testing](https://v2.tauri.app/develop/tests/webdriver/).

### Backend and packaging

Use `cargo test --locked --no-default-features` for the backend without WebView development libraries. The tests build disposable local Git fixtures and substitute discovery. The benchmark times inspection separately from fixture creation. No commits or pushes are needed. Build from the project root with the platform command above. See [CI](../.github/workflows/desktop.yml) for the native matrix. Packages go under `src-tauri/target/release/bundle/`.

These are development artifacts. The CI jobs have no release signing credentials. Public Windows distribution needs [Authenticode signing](https://v2.tauri.app/distribute/sign/windows/). Direct macOS distribution needs [Developer ID signing and notarization](https://v2.tauri.app/distribute/sign/macos/). Ad hoc signatures are not Developer ID signatures. Sign Linux release metadata according to the distribution channel.

## Releases

The [release workflow](../.github/workflows/release.yml) accepts version tags such as `v0.5.0` after the same commit passes desktop verification on `main`. Update the version in the project manifests, lockfiles and bundled third-party notices together. The workflow verifies each archive's digest, checks Windows DLL imports and creates checksums for the downloads. Only the publishing job has permission to write a release.

## Code and extension points

- `src/App.svelte`, `Accounts.svelte`, `Folders.svelte`, `AccountMenu.svelte`, `AccountPicker.svelte`, `Popover.svelte`, `Avatar.svelte`, `Assignment.svelte`, `ProfileEditor.svelte`, `domain.ts` and CSS handle the UI, typed IPC values, filters and drift comparison. Svelte supplies reactivity, Lucide supplies icons and the Tauri API provides invoke and progress channels.
- [The Rust entry point](../src-tauri/src/main.rs) exposes the app commands and uses the official Rust dialog plugin. The Tauri shell embeds static Vite output. The build manifest and main-window capability allow only the app commands.
- `model.rs`, `endpoint.rs` and `plan.rs` separate validation and Git changes from presentation. Add transport support by extending Transport, parsing, round-trip rendering, scope checks and plan verification. Cover sanitization and fetch preservation before enabling writes.
- `runner.rs`, `inspect.rs`, `refresh.rs` and `discovery.rs` provide Git and the bounded refresh queue. To add a discovery adapter, implement Adapter, supply explicit service scope and metadata parsing, and wire it to Tools and the suggestion filter. Test all five discovery states. Keep provider-specific code out of remote parsing.
- `store.rs` uses serde and serde_json for typed persistence, tempfile for atomic replacement and dunce for Windows-compatible canonical paths. The Git runner uses wait-timeout to bound subprocess duration.
