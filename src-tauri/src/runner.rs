use crate::model::*;
use std::{
    env, fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};
use wait_timeout::ChildExt;

#[derive(Clone)]
pub struct Git {
    pub exe: PathBuf,
    pub global: Option<PathBuf>,
}
pub fn file_error(e: io::Error) -> Error {
    match e.kind() {
        io::ErrorKind::NotFound => Error::Missing,
        io::ErrorKind::PermissionDenied => Error::Permission,
        _ => Error::GitFailed,
    }
}
pub(crate) fn executable(dir: &Path, name: &str) -> Option<PathBuf> {
    if !dir.is_absolute() {
        return None;
    }
    let p = dir.join(format!("{name}{}", env::consts::EXE_SUFFIX));
    if !p.is_file() {
        return None;
    }
    let path = dunce::canonicalize(p).ok()?;
    if path
        .ancestors()
        .skip(1)
        .any(|dir| dir.join(".git").exists())
    {
        return None;
    }
    Some(path)
}

pub fn resolve(name: &str) -> Option<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(windows)]
    for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Some(p) = env::var_os(var) {
            let root = PathBuf::from(p);
            dirs.extend([root.join("Git/cmd"), root.join("Programs/Git/cmd")]);
        }
    }
    #[cfg(not(windows))]
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"].map(PathBuf::from));
    dirs.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
    dirs.iter().find_map(|d| executable(d, name))
}

fn drain(mut pipe: impl Read + Send + 'static) -> mpsc::Receiver<io::Result<Vec<u8>>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = vec![];
        let result = pipe
            .by_ref()
            .take(1_048_577)
            .read_to_end(&mut bytes)
            .map(|_| bytes);
        let _ = tx.send(result);
    });
    rx
}
pub(crate) fn prepare(cmd: &mut Command) {
    for (name, _) in env::vars_os() {
        let key = name.to_string_lossy().to_ascii_uppercase();
        if key == "GCM_CREDENTIAL_STORE"
            && env::var_os(&name).as_deref() == Some(std::ffi::OsStr::new("none"))
        {
            continue;
        }
        let redirected = (key.starts_with("GIT_")
            && !matches!(
                key.as_str(),
                "GIT_AUTHOR_NAME"
                    | "GIT_AUTHOR_EMAIL"
                    | "GIT_COMMITTER_NAME"
                    | "GIT_COMMITTER_EMAIL"
            ))
            || key.starts_with("GCM_")
            || matches!(
                key.as_str(),
                "SSH_ASKPASS"
                    | "SSH_ASKPASS_REQUIRE"
                    | "GH_TOKEN"
                    | "GITHUB_TOKEN"
                    | "GITHUB_ENTERPRISE_TOKEN"
            );
        if redirected && !cmd.get_envs().any(|(n, _)| n == name) {
            cmd.env_remove(name);
        }
    }
    cmd.env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GCM_INTERACTIVE", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
}
pub fn run(mut cmd: Command, timeout: Duration) -> Result<(i32, String)> {
    prepare(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            Error::GitUnavailable
        } else {
            file_error(e)
        }
    })?;
    let stdout = drain(child.stdout.take().ok_or(Error::GitFailed)?);
    let stderr = drain(child.stderr.take().ok_or(Error::GitFailed)?);
    let status = match child.wait_timeout(timeout) {
        Ok(Some(status)) => status,
        _ => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Timeout);
        }
    };
    let read = |rx: mpsc::Receiver<io::Result<Vec<u8>>>| {
        let bytes = rx
            .recv_timeout(Duration::from_millis(500))
            .map_err(|_| Error::Timeout)?
            .map_err(file_error)?;
        if bytes.len() > 1_048_576 {
            Err(Error::Malformed)
        } else {
            Ok(bytes)
        }
    };
    let out = read(stdout)?;
    let err = read(stderr)?;
    if !status.success() {
        let message = String::from_utf8_lossy(&err).to_ascii_lowercase();
        if [
            "permission denied",
            "dubious ownership",
            "access is denied",
            "operation not permitted",
        ]
        .iter()
        .any(|v| message.contains(v))
        {
            return Err(Error::Permission);
        }
        if message.contains("not a git repository") {
            return Err(Error::NotRepository);
        }
        if message.contains("bad config") {
            return Err(Error::Malformed);
        }
    }
    Ok((
        status.code().unwrap_or(-1),
        String::from_utf8(out).map_err(|_| Error::Malformed)?,
    ))
}

impl Git {
    pub fn find() -> Result<Self> {
        Ok(Self {
            exe: {
                let launcher = resolve("git").ok_or(Error::GitUnavailable)?;
                // Git for Windows' cmd wrapper launches another process for every query.
                #[cfg(windows)]
                if let Some(dir) = launcher.parent().filter(|d| d.ends_with("cmd")) {
                    if let Some(exe) = executable(&dir.join("../mingw64/bin"), "git") {
                        return Ok(Self { exe, global: None });
                    }
                }
                launcher
            },
            global: None,
        })
    }
    pub fn raw(&self, dir: &Path, args: &[&str]) -> Result<(i32, String)> {
        let mut cmd = Command::new(&self.exe);
        cmd.current_dir(self.exe.parent().ok_or(Error::GitUnavailable)?)
            .arg("--no-pager")
            .arg("-C")
            .arg(dir)
            .args(args);
        if let Some(path) = &self.global {
            cmd.env("GIT_CONFIG_GLOBAL", path)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_ATTR_NOSYSTEM", "1")
                .env_remove("EMAIL")
                .env_remove("GIT_AUTHOR_NAME")
                .env_remove("GIT_AUTHOR_EMAIL")
                .env_remove("GIT_COMMITTER_NAME")
                .env_remove("GIT_COMMITTER_EMAIL");
        }
        run(cmd, Duration::from_secs(8))
    }
    pub fn get(&self, dir: &Path, args: &[&str]) -> Result<String> {
        match self.raw(dir, args)? {
            (0, v) => Ok(v),
            _ => Err(Error::GitFailed),
        }
    }
    pub fn optional(&self, dir: &Path, args: &[&str]) -> Result<Option<String>> {
        match self.raw(dir, args)? {
            (0, v) => Ok(Some(v)),
            (1, _) => Ok(None),
            _ => Err(Error::GitFailed),
        }
    }
    pub fn root(&self, dir: &Path) -> Result<PathBuf> {
        if !dir.is_absolute() || !fs::metadata(dir).map_err(file_error)?.is_dir() {
            return Err(Error::NotRepository);
        }
        let s = self.get(dir, &["rev-parse", "--show-toplevel"])?;
        let path = Path::new(s.trim_end_matches(['\r', '\n']));
        if !path.is_absolute()
            || path
                .to_str()
                .is_none_or(|p| p.chars().any(char::is_control))
        {
            return Err(Error::Malformed);
        }
        let root = dunce::canonicalize(path).map_err(file_error)?;
        if !dunce::canonicalize(dir)
            .map_err(file_error)?
            .starts_with(&root)
        {
            return Err(Error::NotRepository);
        }
        Ok(root)
    }
}
