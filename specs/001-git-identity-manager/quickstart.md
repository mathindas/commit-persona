# Validation walk-through

Install the [platform prerequisites](https://v2.tauri.app/start/prerequisites/), stable Rust, Git and Node 22.12+ or 24. Run `npm ci`, `npm run check`, `npm run build`, `cargo test --manifest-path src-tauri/Cargo.toml` and `npm run tauri dev`.

1. Create two disposable folders with `git init`. In one, run `git remote add origin https://code.example.test:8443/org/team/demo.git`. No server is needed.
2. Add a subfolder, then try the root. Expect one row and a duplicate warning. Register the other folder.
3. Create a profile with a synthetic name and email and a username for code.example.test port 8443. Preview identity and push on origin. Edit user.name in a terminal and confirm Apply requires a fresh preview.
4. Apply again. Verify local config, unchanged fetch and untouched second repo. Refresh after another terminal edit to see drift. Remove the profile after reviewing references. Restart to check persistence.
5. Repeat on SSH with `git@lab:team/demo.git`. Expect a visible alias change and the same path. Do not push or commit.
