import { test } from "node:test";
import assert from "node:assert/strict";
import {
  account,
  address,
  scoped,
  status,
  changesSince,
  githubUsers,
  matchesGithub,
  localAccounts,
  accountUsername,
  sameIdentity,
} from "../src/domain.ts";

test("Git settings and GitHub remain independent and repeated folder identities collapse", () => {
  const work = {
    name: "Team Member",
    email: "work@example.test",
    username: null,
  };
  const other = { name: "Team Member", email: "side@example.test" };
  const tools = {
    globalIdentity: work,
    discovery: { labels: ["personal-dev"] },
  };
  const repos = [1, 2, 3, 4].map((id) => ({ id, path: "/sample/" + id }));
  const row = (author, scope = "local") => ({
    snapshot: { author, nameSource: scope, emailSource: scope },
  });
  const found = localAccounts(tools, repos, {
    1: row(work, "global"),
    2: row(other),
    3: row(other),
    4: row({ name: "Auto", email: "auto@test" }, null),
  });
  assert.equal(found.length, 2);
  assert.equal(found[0].email, work.email);
  assert.equal(found[0].username, null);
  assert.equal(found[1].source, "Folder · 2");
  assert.ok(sameIdentity(found[0], { ...work, username: "work-user" }));
  assert.ok(!sameIdentity(found[0], other));
  assert.equal(
    accountUsername({
      label: "Personal",
      preference: { transport: "ssh", value: "my-alias" },
    }),
    "",
  );
  assert.equal(
    accountUsername({ preference: { transport: "https", value: "legacy" } }),
    "legacy",
  );
});

test("device accounts exclude opaque labels and match only GitHub HTTPS preferences", () => {
  const tools = { discovery: { labels: ["OAuth2", "octo"] } };
  assert.deepEqual(githubUsers(tools), ["octo"]);
  const match = (override) =>
    matchesGithub(
      {
        preference: {
          host: "GitHub.com",
          port: null,
          transport: "https",
          value: "OCTO",
          ...override,
        },
      },
      "octo",
    );
  assert.ok(match({}));
  assert.ok(match({ port: 443 }));
  assert.ok(!match({ host: "other.test" }));
  assert.ok(!match({ port: 8443 }));
  assert.ok(!match({ transport: "ssh" }));
  assert.ok(!match({ value: "other" }));
});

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
