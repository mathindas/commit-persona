use crate::{
    endpoint::label,
    inspect::helper_name,
    model::*,
    runner::{resolve, run, Git},
};
use serde::Serialize;
use std::{process::Command, time::Duration};

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Available,
    NoEntries,
    Unsupported,
    Unavailable,
    Failed,
}

#[derive(Clone, Serialize)]
pub struct Discovery {
    pub status: Status,
    pub host: &'static str,
    pub labels: Vec<String>,
    pub error: Option<Error>,
}
#[derive(Serialize)]
pub struct Tools {
    pub version: Option<String>,
    pub location: Option<String>,
    pub helper: Option<&'static str>,
    pub discovery: Discovery,
}
pub trait Adapter: Sync {
    fn list(&self, git: &Git) -> Discovery;
}
pub struct Github;
impl Discovery {
    pub fn empty(status: Status) -> Self {
        Self {
            status,
            host: "github.com",
            labels: vec![],
            error: None,
        }
    }
    pub fn parse(output: Result<(i32, String)>) -> Self {
        match output {
            Ok((0, text)) => {
                let mut labels: Vec<_> = text
                    .lines()
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect();
                if labels.iter().any(|s| !label(s)) {
                    return Self::empty(Status::Failed);
                }
                labels.sort();
                labels.dedup();
                let status = if labels.is_empty() {
                    Status::NoEntries
                } else {
                    Status::Available
                };
                Self {
                    labels,
                    ..Self::empty(status)
                }
            }
            Ok((129, _)) => Self::empty(Status::Unsupported),
            Err(error) => Self {
                error: Some(error),
                ..Self::empty(Status::Failed)
            },
            _ => Self::empty(Status::Failed),
        }
    }
}
impl Adapter for Github {
    fn list(&self, git: &Git) -> Discovery {
        let Some(dir) = git.exe.parent() else {
            return Discovery::empty(Status::Unavailable);
        };
        let bundled = dir.join("git-credential-manager.exe");
        let path = if cfg!(windows) && bundled.is_file() {
            dunce::canonicalize(&bundled).ok()
        } else {
            resolve("git-credential-manager")
        };
        let Some(path) = path else {
            return Discovery::empty(Status::Unavailable);
        };
        let mut cmd = Command::new(path);
        cmd.current_dir(dir)
            .args(["github", "list", "--no-ui", "--url", "https://github.com"]);
        Discovery::parse(run(cmd, Duration::from_secs(4)))
    }
}
impl Tools {
    pub fn check(git: Option<&Git>, adapter: &dyn Adapter) -> Self {
        let Some(git) = git else {
            return Self {
                version: None,
                location: None,
                helper: None,
                discovery: Discovery::empty(Status::Unavailable),
            };
        };
        let dir = git.exe.parent().unwrap_or(&git.exe);
        let version = git.get(dir, &["--version"]).ok().and_then(|s| {
            s.trim()
                .strip_prefix("git version ")
                .filter(|v| v.len() < 100)
                .map(str::to_owned)
        });
        let helper = git
            .optional(dir, &["config", "--get", "credential.helper"])
            .ok()
            .flatten()
            .as_deref()
            .map(helper_name);
        let mut discovery = adapter.list(git);
        if discovery.status == Status::Unavailable
            && helper.is_some_and(|h| h != "Git Credential Manager")
        {
            discovery.status = Status::Unsupported;
        }
        Self {
            version,
            location: git.exe.to_str().map(str::to_owned),
            helper,
            discovery,
        }
    }
}
