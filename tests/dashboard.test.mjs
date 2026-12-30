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
        return {
          ticket: 123,
          fields: [
            { key: "user.name", before: initial.name, after: profile.name },
            { key: "user.email", before: initial.email, after: profile.email },
          ],
          current: snapshot(initial),
          remote: null,
          endpoint: null,
        };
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
  const button = (name) => page.getByRole("button", { name });
  const search = page.getByRole("searchbox");
  const rows = page.getByRole("article");
  await page.getByText("Inspecting 40 of 100").waitFor();
  assert.equal(await rows.count(), 100);
  assert.ok(await button("Refreshing").isDisabled());
  await search.fill("project-37");
  await page.getByText("1 repository", { exact: true }).waitFor();
  assert.equal(await rows.count(), 1);
  assert.ok(await rows.getByText("Before", { exact: true }).isVisible());
  await button(/^Profiles/).click();
  await page.getByRole("heading", { name: "Personal" }).waitFor();
  await button(/^Repositories/).click();
  await search.clear();
  await page.evaluate(() => window.continueRefresh());
  await button("Refresh All").waitFor();
  assert.equal(await rows.getByText("Before", { exact: true }).count(), 80);
  await button(/Needs attention/).click();
  assert.equal(await rows.count(), 20);
  assert.equal(await rows.getByText(/Folder missing/).count(), 10);
  assert.equal(await rows.getByText(/No supported Git/).count(), 10);

  await button(/^All$/).click();
  await button("Refresh All").click();
  await page.getByText("Inspecting 99 of 100").waitFor();
  await rows.first().getByRole("button", { name: "Configure" }).click();
  await button("Preview changes").click();
  await button(/^Apply$/).click();
  await page.getByRole("heading", { name: "Changes verified" }).waitFor();
  await button("Done").click();
  await page.evaluate(() => window.continueRefresh());
  await button("Refresh All").waitFor();
  assert.ok(await rows.first().getByText("Taylor Example").isVisible());
  assert.ok(
    await rows
      .first()
      .getByText(/Matches profile/)
      .isVisible(),
  );
  assert.deepEqual(errors, []);
});
