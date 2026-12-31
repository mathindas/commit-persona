use crate::{
    endpoint::label,
    inspect::helper_name,
    model::*,
    runner::{prepare, resolve, run, Git},
};
use serde::Serialize;
use std::{
    process::{Command, Stdio},
    sync::atomic::{AtomicU8, Ordering},
    time::{Duration, Instant},
};
use wait_timeout::ChildExt;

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
#[derive(Default, Serialize)]
pub struct GitIdentity {
    pub username: Option<String>,
    pub name: String,
    pub email: String,
}

// A global commit identity has no implied provider or authentication status.
// Request only these keys, never the entire config or credential contents.
fn global_identity(git: &Git) -> Option<GitIdentity> {
    let dir = git.exe.parent()?;
    let data = git
        .optional(
            dir,
            &[
                "config",
                "--global",
                "--includes",
                "--null",
                "--get-regexp",
                r"^user\.(name|email|username)$",
            ],
        )
        .ok()??;
    let mut identity = GitIdentity::default();
    for entry in data.split_terminator('\0') {
        let (key, value) = entry.split_once('\n').unwrap_or((entry, ""));
        match key {
            "user.name" => {
                identity.name = if valid_text(value) {
                    value.into()
                } else {
                    String::new()
                }
            }
            "user.email" => {
                identity.email = if valid_email(value) {
                    value.into()
                } else {
                    String::new()
                }
            }
            "user.username" => identity.username = label(value).then(|| value.into()),
            _ => {}
        }
    }
    (!identity.name.is_empty() || !identity.email.is_empty() || identity.username.is_some())
        .then_some(identity)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tools {
    pub version: Option<String>,
    pub location: Option<String>,
    pub helper: Option<&'static str>,
    pub global_identity: Option<GitIdentity>,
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
                    .take(513)
                    .map(str::to_owned)
                    .collect();
                if labels.len() > 512 || labels.iter().any(|s| !label(s)) {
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

fn manager(git: &Git) -> Option<Command> {
    let dir = git.exe.parent()?;
    let bundled = [
        dir.to_owned(),
        dir.join("../mingw64/bin"),
        dir.join("../mingw32/bin"),
    ];
    let path = bundled
        .iter()
        .filter(|_| cfg!(windows))
        .find_map(|p| crate::runner::executable(p, "git-credential-manager"))
        .or_else(|| resolve("git-credential-manager"))?;
    let mut cmd = Command::new(path);
    cmd.current_dir(dir);
    Some(cmd)
}
impl Adapter for Github {
    fn list(&self, git: &Git) -> Discovery {
        let Some(mut cmd) = manager(git) else {
            return Discovery::empty(Status::Unavailable);
        };
        cmd.args(["github", "list", "--no-ui", "--url", "https://github.com"]);
        Discovery::parse(run(cmd, Duration::from_secs(4)))
    }
}

// Only this explicit user action may open a browser. GCM owns the entire
// authentication exchange. Neither output stream enters the app.
fn browser_login(mut cmd: Command) -> Command {
    prepare(&mut cmd);
    cmd.args([
        "github",
        "login",
        "--browser",
        "--url",
        "https://github.com",
    ])
    .env("GCM_INTERACTIVE", "1")
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    cmd
}
#[derive(Default)]
pub struct Login(AtomicU8);
const IDLE: u8 = 0;
const ACTIVE: u8 = 1;
const CANCEL: u8 = 2;
impl Login {
    pub fn cancel(&self) {
        let _ = self
            .0
            .compare_exchange(ACTIVE, CANCEL, Ordering::AcqRel, Ordering::Acquire);
    }
    pub fn start(&self) -> Result<Discovery> {
        self.run(|| self.authenticate())
    }
    fn run(&self, operation: impl FnOnce() -> Result<Discovery>) -> Result<Discovery> {
        self.0
            .compare_exchange(IDLE, ACTIVE, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| Error::Busy)?;
        let result = operation();
        if self.0.swap(IDLE, Ordering::AcqRel) == CANCEL {
            Err(Error::Cancelled)
        } else {
            result
        }
    }
    fn authenticate(&self) -> Result<Discovery> {
        let git = Git::find()?;
        let cmd = manager(&git).ok_or(Error::SignInFailed)?;
        self.wait(browser_login(cmd))?;
        if self.0.load(Ordering::Acquire) == CANCEL {
            return Err(Error::Cancelled);
        }
        Ok(Github.list(&git))
    }
    fn wait(&self, mut cmd: Command) -> Result<()> {
        if self.0.load(Ordering::Acquire) == CANCEL {
            return Err(Error::Cancelled);
        }
        let mut child = cmd.spawn().map_err(|_| Error::SignInFailed)?;
        let start = Instant::now();
        loop {
            let error = if self.0.load(Ordering::Acquire) == CANCEL {
                Error::Cancelled
            } else if start.elapsed() >= Duration::from_secs(180) {
                Error::Timeout
            } else {
                match child.wait_timeout(Duration::from_millis(150)) {
                    Ok(Some(status)) if status.success() => return Ok(()),
                    Ok(Some(_)) => return Err(Error::SignInFailed),
                    Ok(None) => continue,
                    Err(_) => Error::SignInFailed,
                }
            };
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
    }
}
impl Tools {
    pub fn check(git: Option<&Git>, adapter: &dyn Adapter) -> Self {
        let Some(git) = git else {
            return Self {
                version: None,
                location: None,
                helper: None,
                global_identity: None,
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
            global_identity: global_identity(git),
            location: git.exe.to_str().map(str::to_owned),
            helper,
            discovery,
        }
    }
}

#[cfg(test)]
mod login_tests {
    use super::*;
    #[test]
    fn only_explicit_login_uses_browser_and_fixed_host() {
        let cmd = browser_login(Command::new("fixture"));
        assert!(cmd.get_args().eq([
            "github",
            "login",
            "--browser",
            "--url",
            "https://github.com"
        ]));
        assert!(cmd
            .get_envs()
            .any(|(key, value)| key == "GCM_INTERACTIVE" && value == Some("1".as_ref())));
        let mut cmd = Command::new("fixture");
        prepare(&mut cmd);
        assert!(cmd
            .get_envs()
            .any(|(key, value)| key == "GCM_INTERACTIVE" && value == Some("0".as_ref())));
    }
    #[test]
    fn login_cannot_overlap_and_cancellation_is_scoped() {
        let state = Login::default();
        state.cancel();
        assert_eq!(state.0.load(Ordering::Acquire), IDLE);
        state.0.store(ACTIVE, Ordering::Release);
        assert_eq!(state.start().err(), Some(Error::Busy));
        state.cancel();
        assert_eq!(state.0.load(Ordering::Acquire), CANCEL);
    }
    #[test]
    fn cancel_reaps_mock_helper_and_discards_late_success() {
        let login = Login::default();
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.env("COMMIT_PERSONA_TEST_STALL", "1").args([
            "--exact",
            "tests::timeout_terminates_a_stalled_metadata_process",
        ]);
        prepare(&mut cmd);
        std::thread::scope(|scope| {
            let result = login.run(|| {
                scope.spawn(|| {
                    std::thread::sleep(Duration::from_millis(200));
                    login.cancel();
                });
                login.wait(cmd)?;
                Ok(Discovery::empty(Status::Available))
            });
            assert_eq!(result.err(), Some(Error::Cancelled));
        });
        let result = login.run(|| {
            login.cancel();
            Ok(Discovery::empty(Status::Available))
        });
        assert_eq!(result.err(), Some(Error::Cancelled));
        assert_eq!(login.0.load(Ordering::Acquire), IDLE);
    }
}
