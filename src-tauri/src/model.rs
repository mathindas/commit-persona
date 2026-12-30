use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Error {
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
pub fn valid_text(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 200
        && s.trim() == s
        && !s.contains(['<', '>'])
        && !s.chars().any(char::is_control)
}
pub fn remote_name(s: &str) -> bool {
    !s.starts_with(['-', '.'])
        && !s.is_empty()
        && s.len() <= 120
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c))
}
