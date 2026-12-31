<p align="center">
  <img src="icon.svg" width="72" alt="">
</p>

<h1 align="center">Commit Persona</h1>

<p align="center"><strong>About to commit to a work repo with your personal email?</strong></p>

Switching GitHub accounts in your browser leaves your Git author settings unchanged. **Commit Persona** shows the name and email your next commit will use in each local repository. Pick a work or personal profile, preview the changes, and apply them to just the folders you choose. Your global Git settings and existing commits stay intact.

<p align="center">
  <a href="https://github.com/mathindas/commit-persona/releases/latest/download/commit-persona.exe"><strong>Download for Windows x64 (.exe)</strong></a> ·
  <a href="https://github.com/mathindas/commit-persona/releases/latest">All downloads</a> ·
  <a href="#get-started">Install</a> ·
  <a href="#walkthrough">Walkthrough</a> ·
  <a href="#common-questions">Common questions</a> ·
  <a href="docs/development.md">Build and test</a>
</p>

![Dark dashboard showing personal-site assigned to Personal and atlas assigned to Work, with both repositories matching their accounts](docs/screenshots/dashboard.png)

## What you can do

- **Check your setup.** See saved accounts, identities from Git settings, and GitHub usernames available through Git Credential Manager.
- **Assign one or many folders.** Add repositories before setting up an account, then choose or create an account right in the folder list.
- **Catch unexpected changes.** Refresh after editing Git settings in a terminal or IDE. The dashboard flags repositories that no longer match.
- **Keep push settings separate.** Change just the commit author, or review an optional HTTPS username or SSH alias for a specific remote.

## Get started

You'll need [Git](https://git-scm.com/downloads) and a local Git repository. You can inspect repositories and configure commit identities offline. GitHub sign-in is optional.

| Platform | Download | Install |
| --- | --- | --- |
| Windows x64 | [Standalone app](https://github.com/mathindas/commit-persona/releases/latest/download/commit-persona.exe) | Open `commit-persona.exe` directly. No installer or ZIP required. |
| Windows x64 | [Installer](https://github.com/mathindas/commit-persona/releases/latest/download/commit-persona-windows-x64-setup.exe) | Run the installer and open Commit Persona from the Start menu. |
| Windows x64 | [Portable ZIP](https://github.com/mathindas/commit-persona/releases/latest/download/commit-persona-windows-x64-portable.zip) | Extract the whole ZIP and run `commit-persona.exe`. |
| macOS on Apple silicon | [Disk image](https://github.com/mathindas/commit-persona/releases/latest/download/commit-persona-macos-arm64.dmg) | Open the DMG and drag Commit Persona to Applications. |
| Ubuntu 24.04 x64 | [Debian package](https://github.com/mathindas/commit-persona/releases/latest/download/commit-persona-linux-amd64.deb) | From the download directory, run `sudo apt install ./commit-persona-linux-amd64.deb`. |

Windows requires [Git for Windows](https://gitforwindows.org/) and the [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). The Windows and Linux packages are unsigned. The macOS build has no Developer ID signature or notarization. Your system may display a warning or block launch. Compare your file's SHA-256 with [SHA256SUMS.txt](https://github.com/mathindas/commit-persona/releases/latest/download/SHA256SUMS.txt) before opening it.

**Upgrading from the previous name?** Close the older app first. Commit Persona uses the same [local library](docs/git-settings.md#storage). Windows may list both apps separately. Back up `library.json` and leave the option to delete app data unchecked when uninstalling either version.

**From a source checkout**, install Node.js 24, stable Rust and the [desktop prerequisites for your platform](docs/development.md#develop-and-build). Run these commands in the project root.

```sh
npm ci
npm run tauri dev
```

The desktop window provides access to Git and the folder picker. The browser preview alone cannot manage repositories.

## Walkthrough

Alex already uses a personal email for `personal-site`. The new work repository, `atlas`, currently inherits that same address. Let's give only `atlas` a work email. All names, addresses and folders in the screenshots are examples.

### 1. Add the repository

Select **Add folder** and choose `atlas` or a folder inside it. You can do this even if you haven't saved an account yet. **Unassigned** means the app has no saved account for this repository. Git may still have an author configured.

![Folders view showing the newly added atlas repository as Unassigned and personal-site still assigned to Personal](docs/screenshots/01-folders.png)

### 2. Choose or add an account

Open **Select account** on the `atlas` row. Search by label, username, name or email. If you already have a work account, select it and skip to step 4. Otherwise, select **Add new account**.

<img src="docs/screenshots/02-account-picker.png" width="380" alt="Account picker with a search field, the saved Personal account and Add new account">

### 3. Save your work identity

Choose **Add manually** if prompted. Give the account a label such as **Work**, then enter the name and email you want on future commits. Leave **Keep existing push settings** selected and click **Save account**. The app returns to the folder you picked.

<img src="docs/screenshots/03-new-account.png" width="540" alt="Work account editor with Alex Morgan, alex@studio.test and Keep existing push settings selected">

### 4. Confirm the folder

Check that **Work** and `atlas` appear together. Use **Change** to switch accounts or expand the folder to inspect its settings. Select **Preview changes**.

<img src="docs/screenshots/04-assign.png" width="540" alt="Assign account showing the Work identity and only the atlas folder selected">

### 5. Compare the emails and apply

The preview shows the new address `alex@studio.test` above the current address `alex@example.test`. Open **Details** to inspect individual Git settings. Select **Apply** to update the repository, or **Back** to revise your selection.

You can preview up to 512 folders at once. Each preview expires after 30 minutes. If the repository or library changes, refresh and preview again. See [Apply and recovery](docs/git-settings.md#apply-and-recovery) for read-only layouts and how to handle external edits.

<img src="docs/screenshots/05-preview.png" width="540" alt="Preview showing the proposed work email and current personal email, with Back and Apply available">

### 6. Verify the result

When you see **Changes verified**, select **Done**. Back on the dashboard, both folders should say **Matches account**. The personal repository still uses the original address. If you see **Review results**, expand the affected folder to see what needs attention.

<img src="docs/screenshots/06-verified.png" width="540" alt="Changes verified, with one folder successfully assigned to Work">

## Working with more repositories

| To do this | Use this control |
| --- | --- |
| Assign several repositories | Check the rows, then choose **Assign account**. Shift-click a checkbox to select a range. |
| Limit a bulk change | Filter first, then select all visible, editable folders. Changing the filter clears the selection. |
| Find a folder | Press **Ctrl+K** or **Cmd+K** and search by path, name, email or account. |
| See where an account is used | Click the folder count on its card. Click again to clear the filter. |
| Investigate a mismatch | Select **Refresh**, open **Needs attention**, then click the folder name. |
| Change the theme | Open **Settings → Appearance** and choose **System**, **Light** or **Dark**. |

## Common questions

### Why is an account missing?

The app reads your global Git identity and explicitly configured identities in registered repositories. Add a folder to pick up a repository-specific work email. Git Credential Manager can also list saved GitHub.com usernames. Those usernames may have no associated commit name or email. Use **Add account** to enter missing details or configure another host. If the app offers a choice, select **Add manually**.

If a detected identity already has both a name and an email, **Save & preview** saves it as a reusable account. You can still cancel before applying changes to Git.

### Does changing the commit email switch my login?

Git records the author name and email in commits. Your credential helper or SSH setup determines who authenticates when you push. **Matches account** confirms the inspected settings, without checking whether the server will accept a push. See [accounts, remotes and authentication](docs/git-settings.md).

### What changes on disk?

**Save account** stores a reusable profile in your local app library. **Apply** writes the reviewed settings to the selected repositories. The app checks each repository again before writing. If one fails, review its result and retry it separately. Removing a folder from the app leaves its files and Git settings in place.

The library contains names, emails and local paths in plain JSON. Keep it private. Never enter tokens, passwords or private keys in account fields. See [storage and recovery](docs/git-settings.md#storage).

## For contributors

The desktop shell uses Tauri 2, Svelte 5, TypeScript and Rust. Git operations go through the installed Git CLI.

- [Development guide](docs/development.md) covers setup, testing, packaging and the code structure.
- [Git settings and recovery](docs/git-settings.md) explains what the app reads and writes.

When reporting a problem, include the app version, operating system, Git version, and steps to reproduce it. Replace real names, email addresses, private paths and remote URLs with examples before sharing screenshots or logs.

## License

Commit Persona is available under the [MIT License](LICENSE). Third-party components retain their own licenses. See the [third-party notices](https://github.com/mathindas/commit-persona/releases/latest/download/THIRD-PARTY-NOTICES.txt) for the packaged application.
