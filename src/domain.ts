export type Transport = "https" | "ssh";
export type Preference = {
  transport: Transport;
  host: string;
  port: number | null;
  value: string;
};
export type Profile = {
  id: number;
  label: string;
  name: string;
  email: string;
  preference: Preference | null;
};
export type Repo = {
  id: number;
  path: string;
  profileId: number | null;
  remote: string | null;
  push: boolean;
};
export type Library = {
  version: number;
  nextId: number;
  repos: Repo[];
  profiles: Profile[];
};
export type Endpoint = {
  transport: Transport;
  host: string;
  port: number | null;
  path: string;
  user: string | null;
  scp: boolean;
};
export type Remote = {
  name: string;
  fetch: (Endpoint | null)[];
  push: (Endpoint | null)[];
  issue: string | null;
  configuredUsername: string | null;
  helper: string | null;
  dedicated: boolean;
};
export type Identity = { name: string; email: string };
export type Snapshot = {
  author: Identity | null;
  committer: Identity | null;
  nameSource: string | null;
  emailSource: string | null;
  branch: string | null;
  defaultRemote: string | null;
  remotes: Remote[];
  shared: boolean;
  identityLocked: boolean;
  hiddenRemotes: number;
};
export type Tools = {
  version: string | null;
  location: string | null;
  helper: string | null;
  discovery: {
    status:
      "available" | "noEntries" | "unsupported" | "unavailable" | "failed";
    host: string;
    labels: string[];
    error: string | null;
  };
};
export type Row = {
  snapshot: Snapshot | null;
  error: string | null;
  ms: number;
  changes?: string[];
};
// Compare only the safe data already sent by Rust. No historical URLs go to disk.
export function changesSince(
  previous: Snapshot | null | undefined,
  next: Snapshot | null,
) {
  if (!previous || !next) return [];
  const changes: string[] = [];
  if (
    identity(previous.author) !== identity(next.author) ||
    identity(previous.committer) !== identity(next.committer) ||
    previous.nameSource !== next.nameSource ||
    previous.emailSource !== next.emailSource
  )
    changes.push("commit identity");
  if (
    previous.branch !== next.branch ||
    previous.defaultRemote !== next.defaultRemote
  )
    changes.push("branch or default remote");
  if (JSON.stringify(previous.remotes) !== JSON.stringify(next.remotes))
    changes.push("remote or push settings");
  if (
    previous.shared !== next.shared ||
    previous.identityLocked !== next.identityLocked
  )
    changes.push("configuration scope");
  return changes;
}
export type Progress =
  | ({ type: "row"; id: number } & Row)
  | { type: "tools"; tools: Tools }
  | { type: "done"; ms: number; peak: number };
export type Preview = {
  ticket: number;
  fields: { key: string; before: string | null; after: string }[];
  current: Snapshot;
  remote: string | null;
  endpoint: Endpoint | null;
};
export type Outcome = {
  verified: string[];
  restored: string[];
  unresolved: string[];
  saved: boolean;
  failure: string | null;
  inspectionError: string | null;
  snapshot: Snapshot | null;
};
export const message = (e: unknown) =>
  (
    ({
      gitUnavailable: "Git unavailable. Install Git and restart the app.",
      missing: "Folder missing. Restore it or remove this registration.",
      permission: "Access denied. Check folder permissions and Git ownership.",
      notRepository:
        "No supported Git working tree here. Choose a repository or a folder inside it.",
      timeout: "The command timed out. Try Refresh All.",
      gitFailed:
        "Git could not complete this operation. Check the repository configuration and locks.",
      malformed:
        "Git returned unreadable data. Check configuration and file encoding.",
      unsupported:
        "These settings cannot be changed safely. Check host, port, rewrite rules and included settings.",
      duplicate: "This working tree is already registered.",
      invalid:
        "Check all fields. Use a unique profile label, valid email, host and account preference.",
      referenced: "Profile references have changed. Review them again.",
      shared:
        "Shared configuration is read-only. Changes could affect other worktrees.",
      stale:
        "The preview is out of date. Refresh and preview the changes again.",
      storage:
        "Cannot save or access the library. Check available space and permissions in your app data folder.",
      incompatible:
        "The library is damaged or from another version. Close the app, back up library.json, then restore a compatible copy or rename it to start fresh. The original file was preserved.",
      busy: "Library busy. Close other instances and try again.",
    }) as Record<string, string>
  )[String(e)] ??
  "Could not reach the desktop service. Reopen the app and try again.";
export const issueText: Record<string, string> = {
  multiple: "Multiple push destinations. Only commit identity can be changed.",
  unsafe: "Sensitive or unsupported endpoint. URL withheld.",
  rewrite: "Git rewrites this endpoint. Push changes are disabled.",
  inherited: "Push configuration is inherited or included.",
  unavailable: "Git could not resolve this endpoint.",
};
export const discoveryText = {
  available: "Available",
  noEntries: "No entries",
  unsupported: "Unsupported helper",
  unavailable: "Detection unavailable",
  failed: "Discovery failed",
};
export function nameOf(repo: Repo) {
  return repo.path.split(/[\\/]/).at(-1) || repo.path;
}
export function identity(id: Identity | null) {
  return id ? id.name + " <" + id.email + ">" : "Unknown";
}
export function address(e?: Endpoint | null) {
  if (!e) return "Withheld or unknown";
  return (
    (e.scp ? "" : e.transport + "://") +
    (e.user ? e.user.replaceAll("@", "%40") + "@" : "") +
    e.host +
    (e.port ? ":" + e.port : "") +
    (e.scp ? ":" : "/") +
    e.path
  );
}
export function account(remote?: Remote) {
  const end = remote?.push[0];
  if (!end || remote?.push.length !== 1) return "Unknown";
  return end.transport === "ssh"
    ? "Configured SSH alias · " + end.host
    : "Configured username · " + (remote.configuredUsername || "Unknown");
}
export function scoped(
  r: Remote | undefined,
  p: Preference | null | undefined,
) {
  const end = r?.push[0];
  if (
    !r ||
    r.issue ||
    !p ||
    !end ||
    p.transport !== end.transport ||
    p.port !== end.port
  )
    return false;
  const fetch = r.fetch[0];
  return (
    end.host.toLowerCase() === p.host.toLowerCase() ||
    (p.transport === "ssh" &&
      (end.host === p.value ||
        (fetch?.transport === "ssh" &&
          fetch.host.toLowerCase() === p.host.toLowerCase() &&
          fetch.port === p.port &&
          fetch.path === end.path)))
  );
}
export function selected(s: Snapshot, r: Repo) {
  return (
    s.remotes.find((m) => m.name === (r.remote ?? s.defaultRemote)) ??
    (!r.remote ? s.remotes[0] : undefined)
  );
}
export function status(
  repo: Repo,
  row: Row | undefined,
  profile: Profile | undefined,
) {
  const s = row?.snapshot;
  if (!s) return row?.error ? "Inspection failed" : "Inspecting";
  if (s.shared || s.identityLocked) return "Read-only";
  if (!profile) return "Unassigned";
  const same = [s.author, s.committer].every(
    (id) => id?.name === profile.name && id.email === profile.email,
  );
  const r = selected(s, repo);
  const p = profile.preference;
  if (repo.remote && !r) return "Remote missing";
  if (
    repo.push &&
    (!scoped(r, p) ||
      !r?.dedicated ||
      (p?.transport === "ssh" ? r.push[0]?.host : r.push[0]?.user) !== p?.value)
  )
    return "Drift detected";
  return same ? "Matches profile" : "Drift detected";
}
