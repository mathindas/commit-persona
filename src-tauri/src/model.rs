use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Error {
    SignInFailed,
    Cancelled,
    GitUnavailable,
    Missing,
    Permission,
    NotRepository,
    Timeout,
    GitFailed,
    Malformed,
    Unsupported,
    Duplicate,
    Invalid,
    Referenced,
    Shared,
    Stale,
    Storage,
    Incompatible,
    Busy,
}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    Https,
    Ssh,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Preference {
    pub transport: Transport,
    pub host: String,
    pub port: Option<u16>,
    pub value: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: u32,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    pub name: String,
    pub email: String,
    pub preference: Option<Preference>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Repo {
    pub id: u32,
    pub path: String,
    pub profile_id: Option<u32>,
    pub remote: Option<String>,
    pub push: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Library {
    pub version: u32,
    pub next_id: u32,
    pub profiles: Vec<Profile>,
    pub repos: Vec<Repo>,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            version: 1,
            next_id: 1,
            profiles: vec![],
            repos: vec![],
        }
    }
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Identity {
    pub name: String,
    pub email: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Remote {
    pub name: String,
    pub fetch: Vec<Option<Endpoint>>,
    pub push: Vec<Option<Endpoint>>,
    pub issue: Option<&'static str>,
    pub configured_username: Option<String>,
    pub helper: Option<&'static str>,
    pub dedicated: bool,
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Endpoint {
    pub transport: Transport,
    pub host: String,
    pub port: Option<u16>,
    pub path: String,
    pub user: Option<String>,
    pub scp: bool,
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub author: Option<Identity>,
    pub committer: Option<Identity>,
    pub name_source: Option<String>,
    pub email_source: Option<String>,
    pub branch: Option<String>,
    pub default_remote: Option<String>,
    pub remotes: Vec<Remote>,
    pub shared: bool,
    pub identity_locked: bool,
    pub hidden_remotes: usize,
}
pub fn unsafe_display(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

// These fields are metadata only. Reject recognizable credential formats even
// in paths or names, before copying values into a serializable model.
pub fn sensitive(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    [
        "ghp_",
        "gho_",
        "ghs_",
        "ghu_",
        "ghr_",
        "github_pat_",
        "glpat-",
        "gitea_",
        "x-access-token",
        "bearer ",
        "private key-----",
        "password=",
        "token=",
        "://",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}
pub fn valid_text(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 200
        && s.trim() == s
        && !s.contains(['<', '>'])
        && !s.chars().any(unsafe_display)
        && !sensitive(s)
}
pub fn valid_email(s: &str) -> bool {
    valid_text(s)
        && s.split_once('@')
            .is_some_and(|(u, d)| !u.is_empty() && !d.is_empty() && !d.contains('@'))
        && !s.chars().any(char::is_whitespace)
}
pub fn remote_name(s: &str) -> bool {
    !s.starts_with(['-', '.'])
        && !s.is_empty()
        && s.len() <= 120
        && !sensitive(s)
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c))
}
