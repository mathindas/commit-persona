import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const read = (file) =>
  readFileSync(new URL("../" + file, import.meta.url), "utf8");
const config = JSON.parse(read("src-tauri/tauri.conf.json"));

test("desktop release metadata agrees with the license and npm lockfile", () => {
  const pkg = JSON.parse(read("package.json"));
  const root = JSON.parse(read("package-lock.json")).packages[""];
  const cargo = read("src-tauri/Cargo.toml").split("[build-dependencies]")[0];
  assert.match(read("LICENSE"), /^MIT License\r?\n/);
  assert.equal(config.bundle.license, "MIT");
  for (const manifest of [pkg, root]) {
    assert.equal(manifest.license, config.bundle.license);
    assert.equal(manifest.version, config.version);
    assert.equal(manifest.name, "commit-persona");
  }
  assert.ok(cargo.includes(`version = "${config.version}"`));
  assert.ok(cargo.includes(`license = "${config.bundle.license}"`));
});

test("Commit Persona keeps the existing app data and lock directory", () => {
  assert.equal(config.productName, "Commit Persona");
  assert.equal(config.app.windows[0].title, config.productName);
  // Changing this identifier would silently switch to a different library.
  assert.equal(config.identifier, "app.gitidentity.manager");
  assert.equal(JSON.parse(read("package.json")).name, "commit-persona");
});

test("only the local main window receives reviewed identity commands", () => {
  const capability = JSON.parse(read("src-tauri/capabilities/main.json"));
  assert.deepEqual(config.app.security.capabilities, ["main"]);
  assert.equal(capability.identifier, "main");
  assert.equal(capability.remote, undefined);
  assert.deepEqual(capability.windows, ["main"]);
  assert.equal(capability.webviews, undefined);
  assert.deepEqual(capability.permissions.toSorted(), [
    "allow-add-folder",
    "allow-apply",
    "allow-cancel-login",
    "allow-forget-repo",
    "allow-github-login",
    "allow-load-library",
    "allow-preview",
    "allow-refresh",
    "allow-remove-profile",
    "allow-save-profile",
  ]);
  assert.equal(config.app.windows.length, 1);
  assert.equal(config.app.windows[0].label, "main");
  // Rust installs the navigation and popup guards when creating this window.
  assert.equal(config.app.windows[0].create, false);
});

test("production CSP keeps dev connections and arbitrary scripts out", () => {
  const { csp, devCsp } = config.app.security;
  const policy = new Map(
    csp.split(";").map((item) => {
      const [name, ...values] = item.trim().split(/\s+/);
      return [name, values];
    }),
  );
  assert.deepEqual(policy.get("default-src"), ["'self'"]);
  assert.deepEqual(policy.get("script-src"), ["'self'"]);
  assert.deepEqual(policy.get("connect-src"), ["ipc:", "http://ipc.localhost"]);
  for (const key of [
    "object-src",
    "frame-src",
    "form-action",
    "base-uri",
    "worker-src",
  ]) {
    assert.deepEqual(policy.get(key), ["'none'"]);
  }
  assert.doesNotMatch(csp, /1420|unsafe-eval/);
  assert.match(devCsp, /ws:\/\/localhost:1420/);
});

test("desktop workflow pins actions and discards checkout credentials", () => {
  const workflow = read(".github/workflows/desktop.yml");
  const actions = [...workflow.matchAll(/^\s*-\s+uses:\s+(\S+)/gm)];
  assert.ok(actions.length >= 4);
  for (const [, reference] of actions)
    assert.match(reference, /@[0-9a-f]{40}$/);
  assert.match(workflow, /persist-credentials:\s+false/);
  assert.match(workflow, /contents:\s+read/);
  assert.doesNotMatch(workflow, /:\s+write\b/);
});

test("release downloads come from a verified main build of the tagged commit", () => {
  const workflow = read(".github/workflows/release.yml");
  const [prepare, publish] = workflow.split("\n  publish:");
  assert.doesNotMatch(prepare, /:\s+write\b/);
  assert.match(prepare, /branch=main&event=push&head_sha=\$GITHUB_SHA&status=success/);
  assert.match(prepare, /sha256sum -c -/);
  assert.match(publish, /needs: prepare/);
  assert.match(publish, /gh release create .*--verify-tag/);
  assert.doesNotMatch(publish, /actions\/checkout/);
  for (const [, action] of workflow.matchAll(/^\s*-\s+uses:\s+(\S+)/gm))
    assert.match(action, /@[0-9a-f]{40}$/);
  const downloads = [...read("README.md").matchAll(/releases\/latest\/download\/([\w.-]+)/g)];
  assert.ok(downloads.some(([, name]) => name === "commit-persona.exe"));
  for (const [, name] of downloads) assert.ok(publish.includes(name), name);
  assert.ok(
    read("src-tauri/THIRD-PARTY-NOTICES.txt").startsWith(
      `Commit Persona ${config.version}\n`,
    ),
  );
});
