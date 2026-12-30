import { test } from "node:test";
import assert from "node:assert/strict";
import {
  account,
  address,
  scoped,
  status,
  changesSince,
} from "../src/domain.ts";

const end = {
  transport: "https",
  host: "code.test",
  user: "oauth2",
  path: "owner/team/project.git",
  port: 8443,
  scp: false,
};
const remote = {
  name: "origin",
  push: [end],
  fetch: [end],
  issue: null,
  configuredUsername: "oauth2",
  dedicated: true,
};
const profile = {
  name: "Sample",
  email: "sample@example.test",
  preference: {
    host: "code.test",
    port: 8443,
    transport: "https",
    value: "oauth2",
  },
};
const repo = { remote: "origin", push: true };
const row = {
  snapshot: { author: profile, committer: profile, remotes: [remote] },
};
test("refresh can report edits even before assignment or with a matching username", () => {
  const before = row.snapshot;
  assert.deepEqual(changesSince(undefined, before), []);
  assert.deepEqual(changesSince(before, structuredClone(before)), []);
  const changed = structuredClone(before);
  changed.remotes[0].push[0].path = "renamed.git";
  assert.deepEqual(changesSince(before, changed), ["remote or push settings"]);
  assert.deepEqual(changesSince(before, { ...before, author: null }), [
    "commit identity",
  ]);
});
test("a hint and owner never imply an authenticated account", () => {
  assert.equal(account(remote), "Configured username · oauth2");
  assert.equal(
    address(end),
    "https://oauth2@code.test:8443/owner/team/project.git",
  );
  assert.equal(account({ ...remote, push: [end, end] }), "Unknown");
});
test("preferences are transport, host and port specific", () => {
  assert.ok(scoped(remote, profile.preference));
  for (const change of [
    { host: "github.com" },
    { port: null },
    { transport: "ssh" },
  ]) {
    assert.ok(!scoped(remote, { ...profile.preference, ...change }));
  }
  assert.ok(!scoped({ ...remote, issue: "multiple" }, profile.preference));
});
test("editing desired state or changing only committer flags drift", () => {
  assert.equal(status(repo, row, profile), "Matches profile");
  assert.equal(
    status(repo, row, { ...profile, email: "changed@example.test" }),
    "Drift detected",
  );
  assert.equal(
    status(repo, { snapshot: { ...row.snapshot, committer: null } }, profile),
    "Drift detected",
  );
  assert.equal(
    status({ ...repo, remote: "deleted" }, row, profile),
    "Remote missing",
  );
  assert.equal(
    status(repo, row, { ...profile, preference: null }),
    "Drift detected",
  );
  assert.equal(
    status({ ...repo, push: false }, row, { ...profile, preference: null }),
    "Matches profile",
  );
});
