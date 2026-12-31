use crate::{inspect::Reading, model::*, runner::Git};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    time::{Duration, Instant},
};

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Selection {
    pub repo_id: u32,
    pub profile_id: u32,
    pub remote: Option<String>,
    pub push: bool,
}
#[derive(Clone, Serialize)]
pub struct Field {
    pub key: String,
    pub before: Option<String>,
    pub after: String,
}
#[derive(Clone, Serialize)]
pub struct Preview {
    pub ticket: u32,
    pub fields: Vec<Field>,
    pub current: Snapshot,
    pub remote: Option<String>,
    pub endpoint: Option<Endpoint>,
}
pub struct Plan {
    pub selection: Selection,
    pub view: Preview,
    pub repo: Repo,
    pub profile: Profile,
    observed: Reading,
}

#[derive(Serialize)]
pub struct Review {
    pub id: u32,
    pub preview: Option<Preview>,
    pub error: Option<Error>,
}

// Each review replaces the entire previous batch. Each ticket is redeemable
// once, and covers only the repository inspected for that preview.
#[derive(Default)]
pub struct Plans {
    pending: HashMap<u32, Plan>,
    last_ticket: u32,
    reviewed_at: Option<Instant>,
}
const REVIEW_LIFETIME: Duration = Duration::from_secs(30 * 60);
impl Plans {
    pub fn clear(&mut self) {
        self.pending.clear();
        self.reviewed_at = None;
    }
    pub fn preview(
        &mut self,
        git: &Git,
        data: &Library,
        selections: Vec<Selection>,
    ) -> Result<Vec<Review>> {
        self.clear();
        let mut seen = HashSet::new();
        let profile = selections.first().ok_or(Error::Invalid)?.profile_id;
        if selections.len() > data.repos.len()
            || selections.len() > 512
            || selections.iter().any(|s| {
                s.profile_id != profile
                    || !seen.insert(s.repo_id)
                    || s.remote.as_deref().is_some_and(|name| !remote_name(name))
                    || (s.push && s.remote.is_none())
            })
        {
            return Err(Error::Invalid);
        }
        let mut reviews = Vec::with_capacity(selections.len());
        for selection in selections {
            let id = selection.repo_id;
            self.last_ticket = self.last_ticket.checked_add(1).ok_or(Error::Busy)?;
            let result = Plan::build(git, data, selection, self.last_ticket);
            let error = result.as_ref().err().copied();
            let preview = result.ok().map(|plan| {
                let view = plan.view.clone();
                self.pending.insert(view.ticket, plan);
                view
            });
            reviews.push(Review { id, preview, error });
        }
        self.reviewed_at = Some(Instant::now());
        Ok(reviews)
    }
    pub fn apply(
        &mut self,
        git: &Git,
        store: &mut crate::store::Store,
        ticket: u32,
    ) -> Result<Outcome> {
        if self
            .reviewed_at
            .is_none_or(|at| at.elapsed() >= REVIEW_LIFETIME)
        {
            self.clear();
            return Err(Error::Stale);
        }
        let plan = self.pending.remove(&ticket).ok_or(Error::Stale)?;
        store.check_current()?;
        let mut out = plan.execute(git, &store.data)?;
        if out.failure.is_none() {
            // A sibling ticket stays valid only if its own repo and profile
            // are unchanged. Plan::execute checks both again before writing.
            match store.update(|data| {
                let repo = data
                    .repos
                    .iter_mut()
                    .find(|r| r.id == plan.repo.id)
                    .ok_or(Error::Stale)?;
                repo.profile_id = Some(plan.profile.id);
                repo.remote = plan.selection.remote;
                repo.push = plan.selection.push;
                Ok(())
            }) {
                Ok(_) => out.saved = true,
                Err(e) => out.failure = Some(e),
            }
        }
        Ok(out)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub verified: Vec<String>,
    pub unresolved: Vec<String>,
    pub restored: Vec<String>,
    pub failure: Option<Error>,
    pub snapshot: Option<Snapshot>,
    pub inspection_error: Option<Error>,
    pub saved: bool,
}
impl Plan {
    pub fn build(git: &Git, data: &Library, selection: Selection, ticket: u32) -> Result<Self> {
        let repo = data.repo(selection.repo_id)?.clone();
        let profile = data
            .profiles
            .iter()
            .find(|p| p.id == selection.profile_id)
            .ok_or(Error::Invalid)?
            .clone();
        let observed = git.inspect(&repo)?;
        let current = observed.snapshot.clone();
        if current.shared {
            return Err(Error::Shared);
        }
        if current.identity_locked {
            return Err(Error::Unsupported);
        }
        let field = |key: &str, next: &str| Field {
            key: key.into(),
            before: observed.prior(key),
            after: next.into(),
        };
        let mut fields = vec![
            field("user.name", &profile.name),
            field("user.email", &profile.email),
        ];
        let remote = selection.remote.clone();
        let selected = remote
            .as_ref()
            .map(|name| {
                current
                    .remotes
                    .iter()
                    .find(|r| r.name == *name)
                    .ok_or(Error::Invalid)
            })
            .transpose()?;
        let mut endpoint = None;
        if selection.push {
            let r = selected.ok_or(Error::Invalid)?;
            if r.issue.is_some() {
                return Err(Error::Unsupported);
            }
            let old = r
                .push
                .first()
                .and_then(Option::as_ref)
                .ok_or(Error::Unsupported)?;
            let pref = profile.preference.as_ref().ok_or(Error::Invalid)?;
            let new = old.proposed(pref, r.fetch.first().and_then(Option::as_ref))?;
            let url = new.url();
            if observed.rewrites(&url) {
                return Err(Error::Unsupported);
            }
            fields.push(field(&format!("remote.{}.pushurl", r.name), &url));
            endpoint = Some(new);
        }
        Ok(Self {
            selection,
            repo,
            profile,
            observed,
            view: Preview {
                ticket,
                fields,
                current,
                remote,
                endpoint,
            },
        })
    }
    fn effective(&self, s: &Snapshot, key: &str) -> bool {
        if key == "user.name" || key == "user.email" {
            [&s.author, &s.committer].iter().all(|id| {
                id.as_ref().is_some_and(|v| {
                    if key == "user.name" {
                        v.name == self.profile.name
                    } else {
                        v.email == self.profile.email
                    }
                })
            })
        } else {
            s.remotes.iter().any(|r| {
                Some(&r.name) == self.selection.remote.as_ref()
                    && r.issue.is_none()
                    && r.dedicated
                    && r.push.as_slice() == [self.view.endpoint.clone()]
            })
        }
    }
    pub fn execute(&self, git: &Git, data: &Library) -> Result<Outcome> {
        self.execute_with(git, data, |_, _| Ok(()))
    }
    pub fn execute_with(
        &self,
        git: &Git,
        data: &Library,
        before: impl Fn(usize, &Field) -> Result<()>,
    ) -> Result<Outcome> {
        if data.repo(self.repo.id)? != &self.repo
            || !data.profiles.contains(&self.profile)
            || git.inspect(&self.repo)? != self.observed
        {
            return Err(Error::Stale);
        }
        let dir = Path::new(&self.repo.path);
        let file = self.observed.target.to_str().ok_or(Error::Unsupported)?;
        let mut written = vec![];
        let mut failure = None;
        let mut restored = vec![];
        for (i, field) in self.view.fields.iter().enumerate() {
            if field.before.as_ref() == Some(&field.after) {
                continue;
            }
            let write = before(i, field).and_then(|_| {
                git.change(
                    dir,
                    file,
                    &field.key,
                    field.before.as_deref(),
                    Some(&field.after),
                )
            });
            if let Err(error) = write {
                failure = Some(error);
                if error == Error::Timeout
                    && git.local(dir, file, &field.key).ok().flatten().as_ref()
                        == Some(&field.after)
                {
                    written.push(field)
                }
                break;
            }
            written.push(field);
        }
        let mut actual = git.inspect(&self.repo);
        if failure.is_none() {
            match &actual {
                Err(error) => failure = Some(*error),
                Ok(r)
                    if r.target != self.observed.target
                        || r.snapshot.shared
                        || r.snapshot.identity_locked
                        || (self.selection.push && !self.effective(&r.snapshot, "pushurl"))
                        || self
                            .view
                            .fields
                            .iter()
                            .any(|f| r.prior(&f.key).as_ref() != Some(&f.after)) =>
                {
                    failure = Some(Error::Stale)
                }
                _ => (),
            }
        }
        if failure.is_some() {
            for field in written.into_iter().rev() {
                if git
                    .change(
                        dir,
                        file,
                        &field.key,
                        Some(&field.after),
                        field.before.as_deref(),
                    )
                    .is_ok()
                {
                    restored.push(field.key.clone());
                }
            }
            actual = git.inspect(&self.repo);
        }
        restored.retain(|key| {
            actual.as_ref().is_ok_and(|r| {
                r.target == self.observed.target
                    && !r.snapshot.shared
                    && r.prior(key) == self.observed.prior(key)
            })
        });
        let mut verified = vec![];
        let mut unresolved = vec![];
        for f in &self.view.fields {
            if actual.as_ref().is_ok_and(|r| {
                r.target == self.observed.target
                    && !r.snapshot.shared
                    && r.prior(&f.key).as_ref() == Some(&f.after)
                    && self.effective(&r.snapshot, &f.key)
            }) {
                verified.push(f.key.clone());
            } else if !restored.contains(&f.key) {
                unresolved.push(f.key.clone())
            }
        }
        let inspection_error = actual.as_ref().err().copied();
        Ok(Outcome {
            failure,
            verified,
            unresolved,
            restored,
            snapshot: actual.ok().map(|r| r.snapshot),
            inspection_error,
            saved: false,
        })
    }
}
impl Git {
    fn local(&self, dir: &Path, file: &str, key: &str) -> Result<Option<String>> {
        let raw = self.optional(
            dir,
            &[
                "config",
                "--file",
                file,
                "--no-includes",
                "-z",
                "--get-all",
                key,
            ],
        )?;
        raw.map(|s| {
            s.strip_suffix('\0')
                .filter(|s| !s.contains('\0'))
                .map(str::to_owned)
                .ok_or(Error::Stale)
        })
        .transpose()
    }
    fn change(
        &self,
        dir: &Path,
        file: &str,
        key: &str,
        expected: Option<&str>,
        desired: Option<&str>,
    ) -> Result<()> {
        if !crate::inspect::isolated(dir, Path::new(file))
            || self.local(dir, file, key)?.as_deref() != expected
            || !crate::inspect::isolated(dir, Path::new(file))
        {
            return Err(Error::Stale);
        }
        let mut args = vec!["config", "--file", file, "--no-includes"];
        match (expected, desired) {
            (None, Some(value)) => args.extend(["--add", key, value]),
            (Some(old), Some(value)) => {
                args.extend(["--fixed-value", "--replace-all", key, value, old])
            }
            (Some(old), None) => args.extend(["--fixed-value", "--unset", key, old]),
            (None, None) => return Err(Error::Invalid),
        }
        self.get(dir, &args)?;
        Ok(())
    }
}

#[cfg(test)]
mod review_tests {
    use super::*;

    #[test]
    fn expired_review_clears_entire_batch() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("repo");
        std::fs::create_dir(&dir).unwrap();
        let mut git = Git::find().unwrap();
        git.global = Some(temp.path().join("global"));
        git.get(&dir, &["init", "-q"]).unwrap();
        let mut store = crate::store::Store::open(&temp.path().join("data")).unwrap();
        store
            .update(|d| {
                d.register(&git.root(&dir)?)?;
                d.save_profile(Profile {
                    id: 0,
                    label: "Sample".into(),
                    username: None,
                    name: "Sample".into(),
                    email: "sample@example.test".into(),
                    preference: None,
                })
            })
            .unwrap();
        let selection = Selection {
            repo_id: 1,
            profile_id: 2,
            remote: None,
            push: false,
        };
        let mut plans = Plans::default();
        let reviews = plans.preview(&git, &store.data, vec![selection]).unwrap();
        let ticket = reviews[0].preview.as_ref().unwrap().ticket;
        plans.reviewed_at = Some(Instant::now() - REVIEW_LIFETIME);
        assert!(matches!(
            plans.apply(&git, &mut store, ticket),
            Err(Error::Stale)
        ));
        assert!(plans.pending.is_empty());
        assert_eq!(
            git.optional(&dir, &["config", "--local", "user.name"])
                .unwrap(),
            None
        );
    }
}
