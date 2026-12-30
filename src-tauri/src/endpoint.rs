use crate::model::*;

pub fn host(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 253
        && s.split('.').all(|part| {
            !part.is_empty()
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
        })
}

// Only accept simple labels. Never pass password-bearing userinfo to the UI.
pub fn label(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    valid_text(s)
        && s.len() <= 100
        && !s.starts_with('-')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.+@".contains(c))
        && ![
            "ghp_",
            "gho_",
            "ghs_",
            "ghu_",
            "ghr_",
            "github_pat_",
            "glpat-",
            "gitea_",
            "bearer",
            "sk-",
            "x-access-token",
        ]
        .iter()
        .any(|p| lower.starts_with(p))
        && !["token", "secret", "password", "passwd"]
            .iter()
            .any(|word| lower.contains(word))
        && !s.split(['@', '.']).any(|v| v.len() >= 30)
}

impl Preference {
    pub fn valid(&self) -> bool {
        host(&self.host)
            && self.port != Some(0)
            && match self.transport {
                Transport::Https => label(&self.value),
                Transport::Ssh => host(&self.value),
            }
    }
}
impl Endpoint {
    pub fn parse(raw: &str) -> Option<Self> {
        if raw.len() > 4096 || raw.contains(['?', '#', '\\']) || raw.chars().any(char::is_control) {
            return None;
        }
        let (transport, rest, scp) = if let Some(s) = raw.strip_prefix("https://") {
            (Transport::Https, s, false)
        } else if let Some(s) = raw.strip_prefix("ssh://") {
            (Transport::Ssh, s, false)
        } else if !raw.contains("://") {
            (Transport::Ssh, raw, true)
        } else {
            return None;
        };
        let (authority, path) = rest.split_once(if scp { ':' } else { '/' })?;
        if path.is_empty()
            || path.starts_with('/') && scp && authority.len() == 1
            || path.split('/').any(|v| {
                matches!(v, "." | "..")
                    || ["ghp_", "gho_", "github_pat_", "glpat-"]
                        .iter()
                        .any(|prefix| v.starts_with(prefix))
            })
            || !path
                .replace("%20", " ")
                .chars()
                .all(|c| c.is_alphanumeric() || " _-./~+".contains(c))
        {
            return None;
        }
        let (user, server) = match authority.split_once('@') {
            Some((u, h)) => {
                let v = if transport == Transport::Https {
                    u.replace("%40", "@")
                } else {
                    u.to_string()
                };
                if !label(&v) || (transport == Transport::Ssh && v.contains('@')) {
                    return None;
                }
                (Some(v), h)
            }
            None => (None, authority),
        };
        let (name, port) = match server.split_once(':') {
            None => (server, None),
            Some((h, p)) => {
                let n = p.parse::<u16>().ok()?;
                if n == 0 || n.to_string() != p {
                    return None;
                }
                (h, Some(n))
            }
        };
        if !host(name) {
            return None;
        }
        Some(Self {
            transport,
            host: name.to_string(),
            port,
            user,
            path: path.to_string(),
            scp,
        })
    }
    pub fn url(&self) -> String {
        let scheme = match self.transport {
            Transport::Https => "https://",
            Transport::Ssh if self.scp => "",
            _ => "ssh://",
        };
        let user = self
            .user
            .as_ref()
            .map(|s| format!("{}@", s.replace('@', "%40")))
            .unwrap_or_default();
        let port = self.port.map(|p| format!(":{p}")).unwrap_or_default();
        format!(
            "{scheme}{user}{}{port}{}{}",
            self.host,
            if self.scp { ":" } else { "/" },
            self.path
        )
    }
    pub fn proposed(&self, pref: &Preference, original: Option<&Endpoint>) -> Result<Self> {
        if self.transport != pref.transport || self.port != pref.port || !pref.valid() {
            return Err(Error::Unsupported);
        }
        let same_origin = original.is_some_and(|o| {
            o.host.eq_ignore_ascii_case(&pref.host)
                && o.port == pref.port
                && o.transport == pref.transport
                && o.path == self.path
        });
        if !(self.host.eq_ignore_ascii_case(&pref.host)
            || self.transport == Transport::Ssh && (same_origin || self.host == pref.value))
        {
            return Err(Error::Unsupported);
        }
        let mut next = self.clone();
        match self.transport {
            Transport::Https => next.user = Some(pref.value.clone()),
            Transport::Ssh => next.host = pref.value.clone(),
        }
        Ok(next)
    }
}
