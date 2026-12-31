# Validation walk-through

Install the [platform prerequisites](https://v2.tauri.app/start/prerequisites/), stable Rust, Git and Node 22.12+ or 24. Run `npm ci`, `npm run check`, `npm run build`, `cargo test --manifest-path src-tauri/Cargo.toml` and `npm run tauri dev`.

1. Create two disposable folders with `git init`. In one, run `git remote add origin https://code.example.test:8443/org/team/demo.git`. No server is needed.
2. From an empty library, choose Add folder and register both trees before creating any account. Check the two folder rows and choose Add new account in the group dropdown.
3. Enter a synthetic username, name and email with an HTTPS preference for code.example.test port 8443. Check that both folders are retained. Enable push changes for the first folder only. Preview and cancel. Verify neither repo changed.
4. Preview again, edit user.name in the first repo in a terminal and apply. Expect a stale preview for the first folder and success for the second. Retry the first independently and verify the fetch URL stayed intact. Check persistence after a restart and verify that removing the account leaves Git settings unchanged.
5. Repeat on SSH with `git@lab:team/demo.git`. Expect a visible alias change and the same path. Do not push or commit.
