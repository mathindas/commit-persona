import { test } from "node:test";
import assert from "node:assert/strict";
import { chromium } from "playwright-core";
import { preview } from "vite";

// Run the production bundle against controlled IPC. No desktop profile or Git access.
function installBridge() {
  const callbacks = new Map();
  let next = 1;
  const profile = {
    id: 101,
    label: "Personal",
    name: "Taylor Example",
    email: "taylor@example.test",
    preference: null,
  };
  const repos = Array.from({ length: 100 }, (_, i) => ({
    id: i + 1,
    path: "/sample/project-" + (i + 1),
    profileId: null,
    remote: null,
    push: false,
  }));
  const library = { version: 1, nextId: 102, repos, profiles: [profile] };
  const initial = { name: "Before", email: "before@example.test" };
  const snapshot = (person) => ({
    author: person,
    committer: person,
    nameSource: "local",
    emailSource: "local",
    branch: "main",
    defaultRemote: null,
    remotes: [],
    shared: false,
    identityLocked: false,
    hiddenRemotes: 0,
  });

  let cycle = 0;
  window.__TAURI_INTERNALS__ = {
    transformCallback(fn) {
      callbacks.set(next, fn);
      return next++;
    },
    unregisterCallback(id) {
      callbacks.delete(id);
    },
    async invoke(command, args) {
      if (command === "load_library") return structuredClone(library);
      if (command === "preview") {
        return [
          {
            id: 1,
            error: null,
            preview: {
              ticket: 123,
              fields: [
                { key: "user.name", before: initial.name, after: profile.name },
                {
                  key: "user.email",
                  before: initial.email,
                  after: profile.email,
                },
              ],
              current: snapshot(initial),
              remote: null,
              endpoint: null,
            },
          },
        ];
      }
      if (command === "apply" && args.ticket === 123) {
        repos[0].profileId = profile.id;
        return {
          verified: ["user.name", "user.email"],
          restored: [],
          unresolved: [],
          saved: true,
          failure: null,
          inspectionError: null,
          snapshot: snapshot(profile),
        };
      }
      if (command !== "refresh") throw new Error("Unexpected command");
      const deliver = callbacks.get(args.progress.id);
      let index = 0;
      const send = (message) => deliver({ index: index++, message });
      const sendRow = (id) =>
        send({
          type: "row",
          id,
          ms: 25,
          snapshot: id <= 80 ? snapshot(initial) : null,
          error: id <= 80 ? null : id <= 90 ? "missing" : "notRepository",
        });
      send({
        type: "tools",
        tools: {
          version: "2.52",
          location: "/sample/git",
          helper: null,
          discovery: {
            status: "unavailable",
            host: "github.com",
            labels: [],
            error: null,
          },
        },
      });
      if (++cycle === 1) {
        for (let id = 1; id <= 40; id++) sendRow(id);
        await new Promise((resolve) => {
          window.continueRefresh = resolve;
        });
        for (let id = 41; id <= 100; id++) {
          sendRow(id);
          if (id % 5 === 0) await new Promise(requestAnimationFrame);
        }
      } else {
        for (let id = 2; id <= 100; id++) sendRow(id);
        await new Promise((resolve) => {
          window.continueRefresh = resolve;
        });
        sendRow(1); // Collected before Apply. Arrives after it.
      }
      send({ type: "done", peak: 4, ms: 1000 });
      deliver({ index, end: true });
    },
  };
}

test("100 rows stay interactive while refreshing and late snapshots cannot undo Apply", async (t) => {
  const server = await preview({
    preview: { host: "127.0.0.1", port: 0, open: false },
  });
  t.after(() => server.close());
  const browser = await chromium.launch({
    channel: process.env.TEST_BROWSER,
    headless: true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({
    viewport: { width: 1024, height: 720 },
  });
  page.setDefaultTimeout(8000);
  const errors = [];
  page.on("pageerror", (err) => errors.push(err.message));
  await page.addInitScript(installBridge);
  await page.goto("http://127.0.0.1:" + server.httpServer.address().port);
  assert.equal(await page.title(), "Commit Persona");
  assert.equal(await page.locator(".brand").innerText(), "Commit Persona");
  const button = (name) => page.getByRole("button", { name });
  const search = page.getByRole("searchbox");
  const rows = page.locator("article.repo");
  await page.getByRole("heading", { name: "Git accounts" }).waitFor();

  await page.getByText("Inspecting 40 of 100").waitFor();
  assert.equal(await rows.count(), 100);
  assert.ok(await button("Refreshing").isDisabled());
  await search.fill("project-37");
  await page.getByText("1 repository", { exact: true }).waitFor();
  assert.equal(await rows.count(), 1);
  await rows.getByRole("button", { name: /^project-37/ }).click();
  assert.ok(await rows.getByText("Before", { exact: true }).isVisible());

  await page.getByRole("heading", { name: "Personal" }).waitFor();

  await search.clear();
  await page.evaluate(() => window.continueRefresh());
  await button("Refresh All").waitFor();
  assert.equal(await rows.locator(".account-trigger:enabled").count(), 80);
  await button(/Needs attention/).click();
  assert.equal(await rows.count(), 20);
  assert.equal(await rows.getByText(/Folder missing/).count(), 10);
  assert.equal(await rows.getByText(/No supported Git/).count(), 10);

  await button(/^All$/).click();
  await button("Refresh All").click();
  await page.getByText("Inspecting 99 of 100").waitFor();
  await rows
    .first()
    .getByRole("button", { name: "Account for project-1", exact: true })
    .click();
  await page
    .locator(".option-list")
    .getByText("Personal", { exact: true })
    .click();
  await button("Preview changes").click();
  await button(/^Apply$/).click();
  await page.getByRole("heading", { name: "Changes verified" }).waitFor();
  await button("Done").click();
  await page.evaluate(() => window.continueRefresh());
  await button("Refresh All").waitFor();
  await rows
    .first()
    .getByRole("button", { name: /^project-1/ })
    .click();
  assert.ok(await rows.first().getByText("Taylor Example").isVisible());
  assert.ok(
    await rows
      .first()
      .getByText(/Matches account/)
      .isVisible(),
  );
  assert.deepEqual(errors, []);
});

function onboardingBridge(mode) {
  const callbacks = new Map();
  let next = 0;
  const library = { version: 1, nextId: 1, repos: [], profiles: [] };
  if (["workspace", "long-labels", "dialogs"].includes(mode)) {
    library.profiles = [
      ["Personal", "alex-dev", "alex@example.test", "github.com"],
      ["Studio", "alex-studio", "alex@studio.test", "gitlab.studio.test"],
      ["Open source", "amorgan", "oss@example.test", "codeberg.org"],
    ].map(([label, username, email, host], i) => ({
      id: i + 1,
      label,
      username,
      email,
      name: "Alex Morgan",
      preference: { transport: "https", host, value: username, port: null },
    }));
    library.repos = [
      ["atlas-web", 2],
      ["dotfiles", 1],
      ["design-system", null],
      ["studio-api", 2],
      ["icon-library", 3],
      ["portfolio", 1],
    ].map(([name, profileId], i) => ({
      id: 10 + i,
      path: "D:/Projects/" + name,
      profileId,
      remote: null,
      push: false,
    }));
    library.nextId = 50;
    if (mode === "long-labels") {
      library.profiles[1].label = "Engineering-" + "platform".repeat(8);
      library.profiles[1].email =
        "engineering.platform.team@internal.studio.test";
      library.repos[0].path += "-" + "application".repeat(8);
    }
  }
  const discovery = {
    status:
      mode === "manual"
        ? "unavailable"
        : mode === "found" || mode === "mixed" || mode === "direct"
          ? "available"
          : "noEntries",
    host: "github.com",
    labels:
      mode === "found"
        ? ["avery-dev", "oauth2", "taylor-work"]
        : ["mixed", "direct"].includes(mode)
          ? ["personal-dev"]
          : [],
    error: null,
  };
  const snapshot = {
    author: null,
    committer: null,
    branch: "main",
    defaultRemote: null,
    remotes: [],
    shared: false,
    identityLocked: false,
    hiddenRemotes: 0,
  };
  const sampleEndpoint = {
    transport: "https",
    host: "github.com",
    port: null,
    user: null,
    path: "team/atlas-web.git",
    scp: false,
  };
  if (mode === "dialogs") {
    snapshot.defaultRemote = "origin";
    snapshot.remotes = [
      {
        name: "origin",
        fetch: [sampleEndpoint],
        push: [sampleEndpoint],
        issue: null,
        helper: "Git Credential Manager",
        dedicated: false,
      },
    ];
  }
  let rejectLogin;
  const tickets = new Map();
  window.applied = [];
  window.calls = [];
  window.__TAURI_INTERNALS__ = {
    transformCallback(fn) {
      callbacks.set(++next, fn);
      return next;
    },
    unregisterCallback(id) {
      callbacks.delete(id);
    },
    async invoke(command, args) {
      window.calls.push(command);
      switch (command) {
        case "load_library":
          return structuredClone(library);
        case "refresh": {
          const deliver = callbacks.get(args.progress.id);
          deliver({
            index: 0,
            message: {
              type: "tools",
              tools: {
                version: "2.52.0.windows.1",
                location: "C:/sample/git.exe",
                helper: mode === "manual" ? null : "Git Credential Manager",
                globalIdentity: ["mixed", "direct"].includes(mode)
                  ? {
                      name: "Alex Example",
                      email: "alex.work@example.test",
                      username: null,
                    }
                  : null,
                discovery: structuredClone(discovery),
              },
            },
          });
          let index = 1;
          for (const r of library.repos.filter(
            (r) => !args.ids || args.ids.includes(r.id),
          )) {
            const person =
              mode === "workspace" && r.id === 13
                ? library.profiles[0]
                : (library.profiles.find((p) => p.id === r.profileId) ?? null);
            deliver({
              index: index++,
              message: {
                type: "row",
                id: r.id,
                ms: 12,
                snapshot: { ...snapshot, author: person, committer: person },
                error: null,
              },
            });
          }
          deliver({
            index: index++,
            message: { type: "done", ms: 200, peak: 0 },
          });
          deliver({ index, end: true });
          return;
        }
        case "github_login": {
          if (mode === "cancel" || mode === "late-cancel")
            return new Promise((resolve, reject) => {
              rejectLogin = mode === "cancel" ? reject : () =>
                resolve({ ...discovery, status: "available", labels: ["late-user"] });
            });
          discovery.labels = ["taylor-work"];
          discovery.status = "available";
          return structuredClone(discovery);
        }
        case "cancel_login":
          rejectLogin("cancelled");
          return;
        case "save_profile": {
          library.profiles.push({ ...args.profile, id: library.nextId++ });
          return structuredClone(library);
        }
        case "remove_profile": {
          library.profiles = library.profiles.filter((p) => p.id !== args.id);
          return structuredClone(library);
        }
        case "add_folder": {
          const names = ["bulk", "partial"].includes(mode)
            ? ["atlas", "northwind", "personal-site"]
            : ["atlas"];
          const ids = names.map((name) => {
            const id = library.nextId++;
            library.repos.push({
              id,
              path: "D:/Projects/" + name,
              profileId: null,
              remote: null,
              push: false,
            });
            return id;
          });
          return { ids, failures: [], library: structuredClone(library) };
        }
        case "preview": {
          tickets.clear();
          return args.selections.map(({ repoId, profileId, remote, push }) => {
            const ticket = 900 + repoId;
            const p = library.profiles.find((p) => p.id === profileId);
            const previous =
              library.profiles.find(
                (p) =>
                  p.id === library.repos.find((r) => r.id === repoId).profileId,
              ) ?? null;
            tickets.set(ticket, { repoId, p });
            return {
              id: repoId,
              error: null,
              preview: {
                ticket,
                current: { ...snapshot, author: previous, committer: previous },
                remote,
                endpoint: push ? { ...sampleEndpoint, user: p.username } : null,
                fields: [
                  { key: "user.name", before: null, after: p.name },
                  { key: "user.email", before: null, after: p.email },
                ],
              },
            };
          });
        }
        case "apply": {
          const { repoId, p } = tickets.get(args.ticket);
          tickets.delete(args.ticket);
          if (mode === "partial" && repoId === 1) throw "stale";
          window.applied.push(repoId);
          library.repos.find((r) => r.id === repoId).profileId = p.id;
          return {
            saved: true,
            failure: null,
            snapshot: { ...snapshot, author: p, committer: p },
            verified: mode === "inline" ? ["user.name"] : ["user.name", "user.email"],
            unresolved: mode === "inline" ? ["user.email"] : [],
            restored: [],
            inspectionError: null,
          };
        }
        default:
          throw new Error("Unexpected command " + command);
      }
    },
  };
}

test("dashboard, first-run folder selection, account creation and bulk assignment", async (t) => {
  const server = await preview({
    preview: { host: "127.0.0.1", port: 0, open: false },
  });
  t.after(() => server.close());
  const browser = await chromium.launch({
    channel: process.env.TEST_BROWSER,
    headless: true,
  });
  t.after(() => browser.close());
  for (const mode of [
    "empty",
    "found",
    "manual",
    "cancel",
    "late-cancel",
    "mixed",
    "direct",
    "bulk",
    "partial",
    "inline",
    "workspace",
    "long-labels",
    "dialogs",
  ]) {
    await t.test(mode, async (t) => {
      const page = await browser.newPage({
        viewport: { width: 1260, height: 820 },
        colorScheme: "light",
      });
      t.after(() => page.close());
      const errors = [];
      page.on("pageerror", (err) => errors.push(err.message));
      page.setDefaultTimeout(5000);
      await page.addInitScript(onboardingBridge, mode);
      await page.goto("http://127.0.0.1:" + server.httpServer.address().port);
      const button = (name) => page.getByRole("button", { name, exact: true });
      const dialog = page.getByRole("dialog");
      const shot = async (name) => {
        await page.evaluate(() => document.fonts.ready);
        if (process.env.SNAPSHOT)
          await page.screenshot({
            path: ".local/" + name + ".png",
            animations: "disabled",
          });
        assert.ok(
          await page.evaluate(
            () => document.documentElement.scrollWidth <= innerWidth,
          ),
        );
      };
      await page.getByRole("heading", { name: "Git accounts" }).waitFor();
      await button("View Git setup").waitFor();
      assert.ok(await button("Add folder").isEnabled());
      assert.equal(await button("Add folder").count(), 1);
      assert.deepEqual(await page.evaluate(() => window.calls), [
        "load_library",
        "refresh",
      ]);
      await shot(mode + "-light");
      await button("Switch to dark mode").click();
      await page.reload();
      await button("Switch to light mode").waitFor();
      await page.setViewportSize({ width: 880, height: 620 });
      await button("View Git setup").waitFor();
      await shot(mode + "-dark");
      const folderAccount = (name) =>
        page.getByRole("button", {
          name: "Account for " + name,
          exact: true,
        });
      if (mode === "dialogs") {
        async function scrollAndCheckChrome() {
          const result = await dialog.evaluate((el) => {
            const body = el.querySelector(".dialog-body");
            const controls = Array.from(
              el.querySelectorAll("h2, .dismiss, footer button"),
            );
            const pos = () =>
              controls.map((control) => control.getBoundingClientRect().top);
            body.scrollTop = 0;
            const initial = pos();
            body.scrollTop = body.scrollHeight;
            return {
              moved: body.scrollTop > 0,
              initial,
              after: pos(),
              visible: controls.every((control) => {
                const r = control.getBoundingClientRect();
                return (
                  r.top >= 0 &&
                  r.bottom <= innerHeight &&
                  control.contains(
                    document.elementFromPoint(
                      r.left + r.width / 2,
                      r.top + r.height / 2,
                    ),
                  )
                );
              }),
            };
          });
          assert.ok(result.moved, "Test needs overflowing content");
          assert.deepEqual(result.after, result.initial);
          assert.ok(result.visible, "All dialog controls must remain visible");
        }
        await button("Settings").click();
        await dialog.locator(".diagnostics summary").click();
        await scrollAndCheckChrome();
        await shot("settings-scroll");
        await button("Close").click();
        await folderAccount("atlas-web").focus();
        await page.keyboard.press("ArrowDown");
        const search = page.getByRole("combobox", { name: "Search accounts" });
        await search.fill("personal");
        await search.press("ArrowDown");
        assert.ok(await search.getAttribute("aria-activedescendant"));
        await search.press("Enter");
        await dialog.getByRole("heading", { name: "Assign account" }).waitFor();
        assert.equal(await dialog.locator("details[open]").count(), 0);
        await shot("simple-assign");
        await dialog.locator(".target summary").click();
        const push = dialog.getByRole("checkbox", {
          name: /Also use this account/,
        });
        await push.check();
        await scrollAndCheckChrome();
        await shot("assign-scroll");
        await button("Preview changes").click();
        await dialog
          .locator(".push-review")
          .getByText("https://alex-dev@github.com/team/atlas-web.git")
          .waitFor();
        assert.equal(await dialog.locator("details[open]").count(), 0);
        await dialog.locator("summary").click();
        await scrollAndCheckChrome();
        await button("Back").click();
        await dialog.locator(".target summary").click();
        assert.ok(await push.isChecked());
        await push.uncheck();
        await button("Preview changes").click();
        await dialog
          .getByText("Past commits and push settings stay the same.")
          .waitFor();
        await shot("simple-preview");
        await button("Close").click();
        assert.deepEqual(await page.evaluate(() => window.applied), []);
        await page.getByLabel("Select all visible folders").check();
        await button("Assign selected folders").click();
        await page.getByRole("option", { name: /Personal/ }).click();
        await dialog
          .getByRole("heading", { name: "Assign 6 folders" })
          .waitFor();
        await scrollAndCheckChrome();
        await button("Preview changes").click();
        await button("Apply to 6 folders").waitFor();
        await scrollAndCheckChrome();
        await button("Apply to 6 folders").click();
        await button("Done").waitFor();
        await scrollAndCheckChrome();
        await button("Close").click();
        assert.deepEqual(errors, []);
        return;
      }
      if (mode === "long-labels") {
        const card = page
          .locator(".account-card")
          .filter({ hasText: "Engineering-" });
        await card.getByRole("button", { name: "2 folders" }).click();
        await shot("long-filter");
        assert.ok(
          await page
            .locator(".filter")
            .evaluate((el) => el.offsetHeight <= el.parentElement.offsetHeight),
        );
        await page.locator("article.repo .account-trigger").first().click();
        const picker = page.locator(".flyout:popover-open");
        await picker.getByLabel("Search accounts").fill("internal.studio");
        await picker.getByText(/engineering.platform.team@/).waitFor();
        await shot("long-picker");
        assert.ok(
          await picker.evaluate((el) => {
            const rect = el.getBoundingClientRect();
            return (
              rect.top >= 0 &&
              rect.bottom <= innerHeight &&
              el.scrollWidth <= el.clientWidth
            );
          }),
        );
        assert.deepEqual(errors, []);
        return;
      }
      if (mode === "workspace") {
        assert.ok(
          await page
            .getByText("@alex-studio", { exact: true })
            .evaluate((el) => el.scrollWidth <= el.clientWidth),
        );
        await page.setViewportSize({ width: 1260, height: 1020 });
        await shot("workspace-desktop-dark");
        await folderAccount("dotfiles").click();
        const search = page.getByLabel("Search accounts");
        await search.waitFor();
        await shot("workspace-picker");
        await search.fill("studio.test");
        assert.equal(await page.locator(".option-list .option").count(), 1);
        await search.fill("@amorgan");
        await page
          .locator(".option-list .option")
          .getByText("Open source")
          .waitFor();
        await search.fill("missing");
        await page.getByText("No matching accounts").waitFor();
        await button("Add new account").waitFor();
        await page.keyboard.press("Escape");
        await search.waitFor({ state: "hidden" });
        const studio = page
          .locator(".account-card")
          .filter({ hasText: "Studio" })
          .getByRole("button", { name: "2 folders" });
        await studio.click();
        assert.equal(await page.locator("article.repo").count(), 2);
        await studio.click();
        assert.equal(await page.locator("article.repo").count(), 6);
        await button("Folder actions for atlas-web").click();
        await button("View details").click();
        await page
          .locator("#repo-10 .details")
          .getByText("Commit identity", { exact: true })
          .waitFor();
        await button("Actions for Studio").click();
        await button("Edit Studio").click();
        await page.setViewportSize({ width: 880, height: 620 });
        assert.equal(
          await dialog.locator("input").nth(1).inputValue(),
          "alex-studio",
        );
        await shot("workspace-editor");
        assert.ok(
          await button("Save account").evaluate(
            (el) => el.getBoundingClientRect().bottom <= innerHeight,
          ),
        );
        assert.deepEqual(errors, []);
        return;
      }
      if (["bulk", "partial", "direct", "inline"].includes(mode)) {
        await button("Add folder").click();
        await folderAccount("atlas").waitFor();
        if (mode === "direct") {
          await folderAccount("atlas").click();
          await page.getByLabel("Search accounts").fill("personal");
          await page.keyboard.press("ArrowDown");
          await page.keyboard.press("Enter");
          await dialog.getByText("@personal-dev").waitFor();
          await button("Cancel").click();
          assert.equal(
            await folderAccount("atlas").innerText(),
            "Select account",
          );
          await folderAccount("atlas").click();
          await page
            .locator(".option-list")
            .getByText("Alex Example", { exact: true })
            .click();
          await dialog.getByText(/alex.work@example.test/).waitFor();
          assert.ok(
            !(await page.evaluate(() => window.calls)).includes("save_profile"),
          );
          await button("Save & preview").click();
          await button("Apply").click();
          await button("Done").click();
          assert.match(
            await folderAccount("atlas").innerText(),
            /Alex Example/,
          );
        } else {
          const bulk = mode !== "inline";
          if (bulk) {
            await button("Clear").click();
            await page.keyboard.press("Control+k");
            assert.ok(
              await page
                .getByRole("searchbox")
                .evaluate((el) => el === document.activeElement),
            );
            await page.keyboard.type("atlas");
            await page.getByLabel("Select all visible folders").check();
            assert.equal(await page.getByText("1 selected").count(), 1);
            await page.getByRole("searchbox").clear();
            await page.getByLabel("Select atlas", { exact: true }).check();
            await page
              .getByLabel("Select personal-site", { exact: true })
              .click({ modifiers: ["Shift"] });
            await page.getByText("3 selected").waitFor();
            await page
              .getByLabel("Select personal-site", { exact: true })
              .uncheck();
            await shot("dashboard-selection");
          }
          const menu = bulk
            ? page.getByRole("button", { name: "Assign selected folders" })
            : folderAccount("atlas");
          await menu.click();
          await button("Add new account").click();
          await dialog.getByRole("button", { name: /Add manually/ }).click();
          await page.getByLabel("Account label").fill("Work");
          await page.getByLabel("Username", { exact: true }).fill("team-dev");
          await page.getByLabel("Commit name").fill("Taylor Example");
          await page.getByLabel("Commit email").fill("taylor@work.test");
          await button("Save account").click();
          await dialog.getByText("D:/Projects/atlas").waitFor();
          assert.match(
            await dialog
              .getByRole("button", { name: "Account", exact: true })
              .innerText(),
            /Work/,
          );
          assert.equal(
            await dialog.getByText("D:/Projects/personal-site").count(),
            0,
          );
          await button("Preview changes").click();
          await dialog
            .getByRole("heading", { name: "Preview changes" })
            .waitFor();
          assert.deepEqual(await page.evaluate(() => window.applied), []);
          if (bulk) await shot("dashboard-bulk-preview");
          await button(bulk ? "Apply to 2 folders" : "Apply").click();
          await button("Done").waitFor();
          if (mode === "inline") {
            await dialog.getByRole("heading", { name: "Review results" }).waitFor();
            await dialog.getByText(/Unresolved · user.email/).waitFor();
          }
          if (mode === "partial") {
            await dialog.getByText(/preview is out of date/).waitFor();
            assert.deepEqual(await page.evaluate(() => window.applied), [2]);
          } else {
            assert.deepEqual(
              await page.evaluate(() => window.applied),
              bulk ? [1, 2] : [1],
            );
          }
          await button("Done").click();
          if (bulk) {
            assert.equal(
              await folderAccount("personal-site").innerText(),
              "Select account",
            );
            assert.match(await folderAccount("northwind").innerText(), /Work/);
            if (mode === "bulk") {
              await page.setViewportSize({ width: 1260, height: 820 });
              await page.evaluate(() => window.scrollTo(0, 0));
              await shot("dashboard-final-dark");
              await button("Switch to light mode").click();
              await shot("dashboard-final-light");
            }
          }
        }
        assert.deepEqual(errors, []);
        return;
      } else if (mode === "mixed") {
        assert.equal(await button("Use account").count(), 2);
        const github = page
          .getByRole("article")
          .filter({ hasText: "personal-dev" });
        const globalGit = page
          .getByRole("article")
          .filter({ hasText: "Global Git" });
        assert.ok(
          await globalGit.getByText("alex.work@example.test").isVisible(),
        );
        assert.equal(
          await github.getByText("alex.work@example.test").count(),
          0,
        );
        await globalGit.getByRole("button", { name: "Use account" }).click();
        assert.equal(
          await page.getByLabel("Username", { exact: true }).inputValue(),
          "",
        );
        assert.equal(
          await page.getByLabel("Commit name").inputValue(),
          "Alex Example",
        );
        assert.equal(
          await page.getByLabel("Commit email").inputValue(),
          "alex.work@example.test",
        );
        await page.getByLabel("Username", { exact: true }).fill("team-dev");
        await button("Save account").click();
        await dialog.waitFor({ state: "hidden" });
        assert.equal(await button("Use account").count(), 1);
        assert.ok(await page.getByText(/@team-dev/).isVisible());
        assert.equal(await page.getByText("alex.work@example.test").count(), 1);
        await shot("mixed-saved");
        await button("Actions for Alex Example").click();
        await button("Edit Alex Example").click();
        assert.equal(
          await page.getByLabel("Username", { exact: true }).inputValue(),
          "team-dev",
        );
        await button("Cancel").click();
        assert.deepEqual(errors, []);
        return;
      } else if (mode === "found") {
        assert.equal(await page.getByText(/oauth2/i).count(), 0);
        assert.equal(await button("Use account").count(), 2);
        await button("Use account").first().click();
        assert.ok(await dialog.getByText("@avery-dev").isVisible());
      } else if (mode === "manual") {
        assert.equal(await button("Sign in with GitHub").count(), 0);
        await button("Add manually").click();
        await page.getByLabel("Account label").fill("Personal");
      } else {
        await button("Sign in with GitHub").click();
        if (mode === "cancel" || mode === "late-cancel") {
          await button("Cancel sign-in").click();
          await dialog.waitFor({ state: "hidden" });
          assert.equal(await page.getByText(/late-user/).count(), 0);
          assert.ok(await button("Add folder").isEnabled());
          assert.deepEqual(errors, []);
          return;
        }
        await dialog.getByText("@taylor-work").waitFor();
      }
      await page.getByLabel("Commit name").fill("Taylor Example");
      await page.getByLabel("Commit email").fill("taylor@example.test");
      await shot(mode + "-editor");
      const saveBounds = await button("Save account").boundingBox();
      assert.ok(saveBounds.y + saveBounds.height <= page.viewportSize().height);
      if (mode === "found") {
        await button("Edit settings").click();
        assert.equal(
          await page.getByLabel("Username", { exact: true }).inputValue(),
          "avery-dev",
        );
      }
      await button("Save account").click();
      await dialog.waitFor({ state: "hidden" });
      assert.ok(await button("Add folder").isEnabled());
      if (mode === "found") {
        await button("Switch to light mode").click();
        await button("Use account").click();
        await page.getByLabel("Commit name").fill("Taylor Work");
        await page.getByLabel("Commit email").fill("taylor@work.test");
        await button("Save account").click();
      }
      await shot(mode + "-saved");
      if (mode === "manual") {
        await button("Actions for Personal").click();
        await button("Remove Personal").click();
        await button("Remove").click();
        await dialog.waitFor({ state: "hidden" });
        assert.ok(await button("Add folder").isEnabled());
      } else {
        await button("Add folder").last().click();
        await folderAccount("atlas").click();
        const findAccount = page.getByLabel("Search accounts");
        await findAccount.waitFor();
        await shot(mode + "-picker");
        await findAccount.fill("taylor-work");
        await findAccount.press("Enter");
        await dialog.getByRole("heading", { name: "Assign account" }).waitFor();
        assert.match(
          await dialog
            .getByRole("button", { name: "Account", exact: true })
            .innerText(),
          /taylor-work/,
        );
        await dialog
          .getByRole("button", { name: "Account", exact: true })
          .click();
        await findAccount.waitFor();
        await page.keyboard.press("Escape");
        await findAccount.waitFor({ state: "hidden" });
        assert.ok(await dialog.getByText("D:/Projects/atlas").isVisible());
        await shot(mode + "-assign");
        await button("Cancel").click();
        await shot(mode + "-folders");
        assert.ok(!(await page.evaluate(() => window.calls)).includes("apply"));
      }
      assert.deepEqual(errors, []);
    });
  }
});
