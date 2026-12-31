use crate::{
    endpoint::label,
    model::*,
    runner::{file_error, Git},
    store::same_root,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

const KEYS: &str = r"^(user\.(name|email)|author\.(name|email)|committer\.(name|email)|remote\..*\.(url|pushurl)|branch\..*\.(pushremote|remote)|remote\.pushdefault|url\..*\.(insteadof|pushinsteadof)|credential(\..*)?\.(helper|username|usehttppath))$";

// Private comparison material. Raw config never implements Serialize or Debug.
#[derive(Clone, PartialEq, Eq)]
struct Entry {
    scope: String,
    origin: String,
    key: String,
    value: String,
}
#[derive(Clone, PartialEq, Eq)]
pub struct Reading {
    pub snapshot: Snapshot,
    config: Vec<Entry>,
    pub target: PathBuf,
}
fn parse_config(bytes: &str) -> Result<Vec<Entry>> {
    let mut parts = bytes.split_terminator('\0');
    let mut values = vec![];
    while let Some(scope) = parts.next() {
        let origin = parts.next().ok_or(Error::Malformed)?;
        let entry = parts.next().ok_or(Error::Malformed)?;
        let (key, value) = entry.split_once('\n').unwrap_or((entry, ""));
        values.push(Entry {
            scope: scope.into(),
            origin: origin.into(),
            key: key.into(),
            value: value.into(),
        });
    }
    Ok(values)
}
fn last<'a>(config: &'a [Entry], key: &str) -> Option<&'a str> {
    config
        .iter()
        .rev()
        .find(|e| e.key == key)
        .map(|e| e.value.as_str())
}
fn source(config: &[Entry], key: &str) -> Option<String> {
    config
        .iter()
        .rev()
        .find(|e| e.key == key)
        .map(|e| e.scope.clone())
}
fn direct(dir: &Path, target: &Path, entry: &Entry) -> bool {
    entry.scope == "local"
        && entry
            .origin
            .strip_prefix("file:")
            .is_some_and(|file| dunce::canonicalize(dir.join(file)).is_ok_and(|p| p == target))
}
fn blocked(config: &[Entry], key: &str, dir: &Path, target: &Path) -> bool {
    let mut entries = config
        .iter()
        .filter(|e| e.key == key && matches!(e.scope.as_str(), "local" | "worktree"));
    entries.next().is_some_and(|e| {
        !valid_text(&e.value) || !direct(dir, target, e) || entries.next().is_some()
    })
}

pub(crate) fn plain(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & REPARSE_POINT != 0 {
            return false;
        }
    }
    !meta.file_type().is_symlink()
}

// Only an ordinary worktree's own config is writable. A gitfile, junction,
// commondir or worktree registry can put other trees in the write scope.
pub(crate) fn isolated(dir: &Path, target: &Path) -> bool {
    let git = dir.join(".git");
    let file = git.join("config");
    target == file
        && fs::symlink_metadata(&git).is_ok_and(|m| plain(&m) && m.is_dir())
        && fs::symlink_metadata(&file).is_ok_and(|m| plain(&m) && m.is_file())
        && dunce::canonicalize(&file).is_ok_and(|p| p == target)
        && ["commondir", "worktrees"].iter().all(|entry| {
            fs::symlink_metadata(git.join(entry))
                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
        })
}
impl Reading {
    pub fn prior(&self, key: &str) -> Option<String> {
        self.config
            .iter()
            .find(|e| e.scope == "local" && e.key == key)
            .map(|e| e.value.clone())
    }
    pub fn rewrites(&self, url: &str) -> bool {
        self.config
            .iter()
            .any(|e| e.key.starts_with("url.") && url.starts_with(&e.value))
    }
}
pub fn helper_name(s: &str) -> &'static str {
    match s.trim() {
        "manager" | "manager-core" => "Git Credential Manager",
        "osxkeychain" => "macOS Keychain",
        "wincred" => "Windows Credential Manager",
        "libsecret" => "Secret Service",
        "store" => "Git store",
        "cache" => "Git cache",
        "" => "No helper",
        _ => "Custom helper",
    }
}
impl Git {
    fn identity(&self, path: &Path, key: &str) -> Result<Option<Identity>> {
        let (code, line) = self.raw(path, &["var", key])?;
        if code == 128 || code == 1 {
            return Ok(None);
        }
        if code != 0 {
            return Err(Error::GitFailed);
        }
        let (person, _) = line.rsplit_once("> ").ok_or(Error::Malformed)?;
        let (name, email) = person.rsplit_once(" <").ok_or(Error::Malformed)?;
        if !valid_text(name) || !valid_text(email) {
            return Ok(None);
        }
        Ok(Some(Identity {
            name: name.into(),
            email: email.into(),
        }))
    }
    pub fn inspect(&self, repo: &Repo) -> Result<Reading> {
        let dir = Path::new(&repo.path);
        if !dir.is_absolute() || !fs::metadata(dir).map_err(file_error)?.is_dir() {
            return Err(Error::NotRepository);
        }
        let paths = self.get(
            dir,
            &[
                "rev-parse",
                "--path-format=absolute",
                "--show-toplevel",
                "--git-common-dir",
            ],
        )?;
        let mut lines = paths.lines();
        let root = Path::new(lines.next().ok_or(Error::Malformed)?);
        let common = Path::new(lines.next().ok_or(Error::Malformed)?);
        if !root.is_absolute() || lines.next().is_some() {
            return Err(Error::Malformed);
        }
        let root = dunce::canonicalize(root).map_err(file_error)?;
        if !same_root(root.to_str().ok_or(Error::Malformed)?, &repo.path) {
            return Err(Error::NotRepository);
        }
        if !common.is_absolute() {
            return Err(Error::Malformed);
        }
        let file = common.join("config");
        let target = dunce::canonicalize(&file).map_err(file_error)?;
        let shared = !isolated(dir, &target);
        let text = self
            .optional(
                dir,
                &[
                    "config",
                    "-z",
                    "--show-scope",
                    "--show-origin",
                    "--get-regexp",
                    KEYS,
                ],
            )?
            .unwrap_or_default();
        let config = parse_config(&text)?;
        let branch = self
            .optional(dir, &["symbolic-ref", "--quiet", "--short", "HEAD"])?
            .map(|s| s.trim_end().to_owned())
            .filter(|s| valid_text(s));
        let mut hidden_remotes = 0;
        let mut remotes = vec![];
        let mut names = std::collections::BTreeSet::new();
        for entry in &config {
            if let Some((name, _)) = entry
                .key
                .strip_prefix("remote.")
                .and_then(|k| k.rsplit_once('.'))
            {
                names.insert(name);
                if names.len() > 64 {
                    return Err(Error::Unsupported);
                }
            }
        }
        for name in names {
            if !remote_name(name) {
                hidden_remotes += 1;
                continue;
            }
            remotes.push(self.inspect_remote(dir, &target, &config, name)?);
        }
        let branch_value = |field: &str| {
            branch
                .as_ref()
                .and_then(|b| last(&config, &format!("branch.{b}.{field}")))
        };
        let default_remote = branch_value("pushremote")
            .or_else(|| last(&config, "remote.pushdefault"))
            .or_else(|| branch_value("remote"))
            .or_else(|| {
                if remotes.len() == 1 && hidden_remotes == 0 {
                    Some(&remotes[0].name)
                } else if remotes.iter().any(|r| r.name == "origin") {
                    Some("origin")
                } else {
                    None
                }
            })
            .filter(|s| remote_name(s) || *s == ".")
            .map(str::to_string);
        let snapshot = Snapshot {
            author: self.identity(dir, "GIT_AUTHOR_IDENT")?,
            committer: self.identity(dir, "GIT_COMMITTER_IDENT")?,
            name_source: source(&config, "user.name"),
            email_source: source(&config, "user.email"),
            branch,
            default_remote,
            shared,
            hidden_remotes,
            remotes,
            identity_locked: ["user.name", "user.email"]
                .iter()
                .any(|k| blocked(&config, k, dir, &target)),
        };
        Ok(Reading {
            snapshot,
            config,
            target,
        })
    }

    fn inspect_remote(
        &self,
        dir: &Path,
        target: &Path,
        config: &[Entry],
        name: &str,
    ) -> Result<Remote> {
        let url_key = format!("remote.{name}.url");
        let push_key = format!("remote.{name}.pushurl");
        let urls: Vec<_> = config
            .iter()
            .filter(|e| e.key == url_key)
            .map(|e| e.value.as_str())
            .collect();
        let explicit: Vec<_> = config.iter().filter(|e| e.key == push_key).collect();
        let dedicated = !explicit.is_empty();
        let raw: Vec<_> = if dedicated {
            explicit.iter().map(|e| e.value.as_str()).collect()
        } else {
            urls.clone()
        };
        let mut remote = Remote {
            name: name.into(),
            fetch: vec![],
            push: vec![],
            issue: None,
            configured_username: None,
            helper: None,
            dedicated,
        };
        if urls.len() > 64 || raw.len() > 64 {
            return Err(Error::Unsupported);
        }
        if urls.is_empty()
            || urls
                .iter()
                .chain(raw.iter())
                .any(|s| s.chars().any(char::is_control))
        {
            remote.issue = Some("unsafe");
            return Ok(remote);
        }
        // Without rewrite rules the configured fetch URLs are already effective.
        let (fetch_code, fetch) = if config.iter().any(|e| e.key.starts_with("url.")) {
            self.raw(dir, &["remote", "get-url", "--all", name])?
        } else {
            (0, urls.join("\n"))
        };
        let (push_code, push) = self.raw(dir, &["remote", "get-url", "--push", "--all", name])?;
        if fetch_code != 0 || push_code != 0 {
            remote.issue = Some("unavailable");
            return Ok(remote);
        }
        remote.fetch = fetch.lines().map(Endpoint::parse).collect();
        remote.push = push.lines().map(Endpoint::parse).collect();
        remote.issue = if raw.len() != 1 || remote.push.len() != 1 {
            Some("multiple")
        } else if remote.push[0].is_none() || Endpoint::parse(raw[0]).is_none() {
            Some("unsafe")
        } else if push.lines().next() != Some(raw[0]) || fetch.lines().ne(urls.iter().copied()) {
            Some("rewrite")
        } else if explicit.iter().any(|e| !direct(dir, target, e)) {
            Some("inherited")
        } else {
            None
        };
        if let [Some(end)] = remote.push.as_slice() {
            if end.transport == Transport::Https {
                let mut base = end.clone();
                base.user = None;
                let url = base.url();
                let matched = |key: &str| -> Result<Option<String>> {
                    let suffix = key.strip_prefix("credential").ok_or(Error::Invalid)?;
                    if !config
                        .iter()
                        .any(|e| e.key.starts_with("credential.") && e.key.ends_with(suffix))
                    {
                        return Ok(None);
                    }
                    Ok(self
                        .optional(dir, &["config", "--get-urlmatch", key, &url])?
                        .map(|s| s.trim_end().to_owned()))
                };
                remote.configured_username = end.user.clone().or_else(|| {
                    matched("credential.username")
                        .ok()
                        .flatten()
                        .filter(|s| label(s))
                });
                remote.helper = matched("credential.helper")
                    .ok()
                    .flatten()
                    .as_deref()
                    .map(helper_name);
            }
        }
        Ok(remote)
    }
}
