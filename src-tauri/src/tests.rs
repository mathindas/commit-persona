use crate::{discovery, model::*, plan::*, refresh, refresh::Progress, runner::Git, store::Store};
use crate::{
    discovery::{Adapter, Discovery, Status},
    refresh::WORKERS,
};
use std::sync::{atomic::Ordering, Mutex};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicUsize,
    time::Instant,
};
use tempfile::TempDir;

struct Fixture {
    tmp: TempDir,
    git: Git,
    data: Library,
}
impl Fixture {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let global = tmp.path().join("global");
        fs::write(
            &global,
            "[user]\n name = Inherited\n email = inherited@example.test\n",
        )
        .unwrap();
        let mut git = Git::find().unwrap();
        git.global = Some(global);
        let mut data = Library::default();
        data.save_profile(Profile {
            id: 0,
            label: "Personal".into(),
            name: "Alex Example".into(),
            email: "alex@example.test".into(),
            preference: None,
        })
        .unwrap();
        Self { tmp, git, data }
    }
    fn repo(&mut self, name: &str) -> PathBuf {
        let dir = self.tmp.path().join(name);
        fs::create_dir(&dir).unwrap();
        self.git.get(&dir, &["init", "-q", "-b", "main"]).unwrap();
        let root = self.git.root(&dir).unwrap();
        self.data.register(&root).unwrap();
        root
    }
    fn select(&self, push: bool) -> Selection {
        Selection {
            repo_id: 2,
            profile_id: 1,
            remote: push.then(|| "origin".into()),
            push,
        }
    }
    fn plan(&self, push: bool) -> Result<Plan> {
        Plan::build(&self.git, &self.data, self.select(push), 1)
    }
    fn preference(&mut self, transport: Transport, host: &str, port: Option<u16>, value: &str) {
        self.data.profiles[0].preference = Some(Preference {
            transport,
            host: host.into(),
            port,
            value: value.into(),
        });
    }
    fn config(&self, dir: &Path, key: &str, value: &str) {
        self.git
            .get(dir, &["config", "--local", key, value])
            .unwrap();
    }
    fn read(&self) -> Snapshot {
        self.git.inspect(&self.data.repos[0]).unwrap().snapshot
    }
}
#[test]
fn personal_apply_preserves_other_repo_and_global_and_detects_drift() {
    let mut f = Fixture::new();
    let a = f.repo("a");
    let _b = f.repo("b");
    let before = fs::read(f.git.global.as_ref().unwrap()).unwrap();
    let plan = f.plan(false).unwrap();
    assert_eq!(plan.view.current.name_source.as_deref(), Some("global"));
    let out = plan.execute(&f.git, &f.data).unwrap();
    assert_eq!(out.verified.len(), 2);
    assert_eq!(out.snapshot.unwrap().author.unwrap().name, "Alex Example");
    assert_eq!(
        f.git
            .inspect(&f.data.repos[1])
            .unwrap()
            .snapshot
            .author
            .unwrap()
            .name,
        "Inherited"
    );
    assert_eq!(fs::read(f.git.global.as_ref().unwrap()).unwrap(), before);
    let plan = f.plan(false).unwrap();
    f.config(&a, "user.name", "Terminal");
    assert!(matches!(plan.execute(&f.git, &f.data), Err(Error::Stale)));
    assert_eq!(f.read().author.unwrap().name, "Terminal");
}
#[test]
fn providers_share_push_path_and_respect_branch() {
    let mut f = Fixture::new();
    let dir = f.repo("fork");
    f.config(
        &dir,
        "remote.upstream.url",
        "ssh://git@other.test:2022/upstream.git",
    );
    f.config(&dir, "branch.main.pushRemote", "upstream");
    f.config(&dir, "remote.pushDefault", "origin");
    for (host, port) in [
        ("github.com", None),
        ("gitlab.corp.test", Some(8443)),
        ("code.private.test", Some(9443)),
    ] {
        let tail = format!(
            "{host}{}/org/sub/team.git",
            port.map(|p| format!(":{p}")).unwrap_or_default()
        );
        let url = format!("https://{tail}");
        f.config(&dir, "remote.origin.url", &url);
        f.preference(Transport::Https, host, port, "alex");
        let plan = f.plan(true).unwrap();
        assert_eq!(
            plan.view.current.default_remote.as_deref(),
            Some("upstream")
        );
        let out = plan.execute(&f.git, &f.data).unwrap();
        assert_eq!(out.verified.len(), 3);
        let read = out.snapshot.unwrap();
        assert_eq!(
            read.remotes[0].push[0].as_ref().unwrap().url(),
            format!("https://alex@{tail}")
        );
        assert_eq!(read.remotes[0].fetch[0].as_ref().unwrap().url(), url);
        assert_eq!(read.remotes[1].push[0].as_ref().unwrap().host, "other.test");
        f.git
            .get(&dir, &["config", "--unset", "remote.origin.pushurl"])
            .unwrap();
    }
}
#[test]
fn ssh_switch_preserves_path_user_port_and_fetch() {
    for (url, port) in [
        ("git@lab:org/team.git", None),
        ("ssh://git@lab:2200/group/team.git", Some(2200)),
    ] {
        let mut f = Fixture::new();
        let dir = f.repo("ssh");
        f.config(&dir, "remote.origin.url", url);
        f.preference(Transport::Ssh, "lab", port, "lab-work");
        let plan = f.plan(true).unwrap();
        let out = plan.execute(&f.git, &f.data).unwrap();
        let r = &out.snapshot.unwrap().remotes[0];
        assert_eq!(r.fetch[0].as_ref().unwrap().url(), url);
        assert_eq!(
            r.push[0].as_ref().unwrap().url(),
            url.replace("lab", "lab-work")
        );
        assert_eq!(out.verified.len(), 3);
    }
}
#[test]
fn credentials_are_withheld_and_manual_identity_survives() {
    let mut f = Fixture::new();
    let dir = f.repo("masked");
    let marker = ["demo", "private", "value"].join("_");
    for url in [
        format!("https://name:{marker}@code.test/org.git"),
        format!("https://code.test/org?key={marker}"),
        format!("https://ghp_{marker}@code.test/org.git"),
    ] {
        f.config(&dir, "remote.origin.url", &url);
        let preview = f.plan(false).unwrap();
        for bytes in [
            serde_json::to_string(&preview.view).unwrap(),
            serde_json::to_string(&f.data).unwrap(),
        ] {
            assert!(!bytes.contains(&marker));
        }
        assert!(preview.view.current.remotes[0].push[0].is_none());
        assert!(matches!(f.plan(true), Err(Error::Unsupported)));
    }
    assert_eq!(
        f.plan(false)
            .unwrap()
            .execute(&f.git, &f.data)
            .unwrap()
            .verified
            .len(),
        2
    );
}
#[test]
fn rejects_multiple_destinations_rewrites_and_unrelated_preferences() {
    let mut f = Fixture::new();
    let dir = f.repo("unsafe");
    let url = "https://code.test/grp/repo";
    f.config(&dir, "remote.origin.url", url);
    f.preference(Transport::Https, "other.test", None, "user");
    assert!(matches!(f.plan(true), Err(Error::Unsupported)));
    f.preference(Transport::Https, "code.test", None, "user");
    f.config(
        &dir,
        "url.https://new.test/.pushInsteadOf",
        "https://code.test/",
    );
    assert_eq!(f.read().remotes[0].issue, Some("rewrite"));
    f.config(&dir, "remote.origin.pushurl", url);
    f.git
        .get(
            &dir,
            &[
                "config",
                "--add",
                "remote.origin.pushurl",
                "ssh://mirror.test/repo",
            ],
        )
        .unwrap();
    assert_eq!(f.read().remotes[0].issue, Some("multiple"));
    assert!(matches!(f.plan(true), Err(Error::Unsupported)));
    assert!(f.plan(false).is_ok());
}
#[test]
fn worktrees_and_included_local_values_are_protected() {
    let mut f = Fixture::new();
    let dir = f.repo("main");
    fs::write(dir.join(".git/shared.inc"), "[user]\nname = Shared\n").unwrap();
    f.config(&dir, "include.path", "shared.inc");
    assert!(f.read().identity_locked);
    f.git
        .get(
            &dir,
            &["worktree", "add", "--orphan", "-b", "linked", "../linked"],
        )
        .unwrap();
    assert!(f.read().shared);
    assert!(matches!(f.plan(false), Err(Error::Shared)));
}
#[test]
fn rollback_restores_only_our_unchanged_writes() {
    for external in [false, true] {
        let mut f = Fixture::new();
        let dir = f.repo("restore");
        f.config(&dir, "user.name", "Before");
        let out = f
            .plan(false)
            .unwrap()
            .execute_with(&f.git, &f.data, |i, _| {
                if i == 1 {
                    if external {
                        f.config(&dir, "user.name", "External")
                    }
                    return Err(Error::Permission);
                }
                Ok(())
            })
            .unwrap();
        assert_eq!(out.failure, Some(Error::Permission));
        assert_eq!(out.restored.len(), usize::from(!external));
        assert_eq!(
            out.snapshot.unwrap().author.unwrap().name,
            if external { "External" } else { "Before" }
        );
    }
}
#[test]
fn unicode_nested_duplicate_missing_and_non_repository() {
    let mut f = Fixture::new();
    let dir = f.repo("部門 Å folder");
    let sub = dir.join("child");
    fs::create_dir(&sub).unwrap();
    assert_eq!(
        f.data.register(&f.git.root(&sub).unwrap()),
        Err(Error::Duplicate)
    );
    assert_eq!(f.git.root(f.tmp.path()), Err(Error::NotRepository));
    assert_eq!(f.git.root(&dir.join("missing")), Err(Error::Missing));
}
#[test]
fn persistence_replacement_restart_reference_checks_and_corruption() {
    let mut f = Fixture::new();
    f.repo("saved");
    f.data.repos[0].profile_id = Some(1);
    let path = f.tmp.path().join("db");
    let mut store = Store::open(&path).unwrap();
    assert!(matches!(Store::open(&path), Err(Error::Busy)));
    store
        .update(|d| {
            *d = f.data.clone();
            Ok(())
        })
        .unwrap();
    assert_eq!(
        store.update(|d| d.remove_profile(1, &[])),
        Err(Error::Referenced)
    );
    store
        .update(|d| {
            d.profiles[0].label = "Edited".into();
            Ok(())
        })
        .unwrap();
    let expected = store.data.clone();
    drop(store);
    fs::write(path.join(".interrupted"), "{").unwrap();
    let mut store = Store::open(&path).unwrap();
    assert_eq!(store.data, expected);
    assert!(
        store.update(|d| d.remove_profile(1, &[2])).unwrap().repos[0]
            .profile_id
            .is_none()
    );
    drop(store);
    for invalid in ["{", r#"{"version":7,"nextId":1,"profiles":[],"repos":[]}"#] {
        let file = path.join("library.json");
        fs::write(&file, invalid).unwrap();
        assert!(matches!(Store::open(&path), Err(Error::Incompatible)));
        assert_eq!(fs::read_to_string(file).unwrap(), invalid);
    }
}

struct Fake(Status, AtomicUsize);
impl Adapter for Fake {
    fn list(&self, _: &Git) -> Discovery {
        self.1.fetch_add(1, Ordering::SeqCst);
        Discovery::empty(self.0.clone())
    }
}
#[test]
fn metadata_only_and_adapter_failure_are_independent() {
    assert_eq!(
        Discovery::parse(Ok((0, "".into()))).status,
        Status::NoEntries
    );
    assert_eq!(
        Discovery::parse(Ok((0, "oauth2\n".into()))).labels,
        ["oauth2"]
    );
    assert_eq!(Discovery::parse(Err(Error::Timeout)).status, Status::Failed);
    assert_eq!(
        Discovery::parse(Ok((0, "invalid:value".into()))).status,
        Status::Failed
    );
    let mut f = Fixture::new();
    let dir = f.repo("manual");
    f.config(
        &dir,
        "remote.origin.url",
        "https://other.test/group/repo.git",
    );
    f.config(&dir, "credential.https://other.test.username", "manual");
    f.preference(Transport::Https, "other.test", None, "synthetic");
    for status in [
        Status::Unsupported,
        Status::Unavailable,
        Status::NoEntries,
        Status::Failed,
    ] {
        let adapter = Fake(status.clone(), AtomicUsize::new(0));
        assert_eq!(
            discovery::Tools::check(Some(&f.git), &adapter)
                .discovery
                .status,
            status
        );
        assert_eq!(
            f.plan(true).unwrap().view.current.remotes[0]
                .configured_username
                .as_deref(),
            Some("manual")
        );
    }
    assert_eq!(
        f.plan(true)
            .unwrap()
            .execute(&f.git, &f.data)
            .unwrap()
            .verified
            .len(),
        3
    );
}
#[test]
fn mixed_hundred() {
    let mut f = Fixture::new();
    for i in 0..100 {
        if i % 10 < 2 {
            let dir = f.tmp.path().join(format!("broken-{i}"));
            if i % 10 == 1 {
                fs::create_dir(&dir).unwrap();
            }
            f.data.register(&dir).unwrap();
        } else {
            let dir = f.repo(&format!("project-{i}"));
            f.config(
                &dir,
                "remote.origin.url",
                "https://code.test:8443/group/nested/project.git",
            );
        }
    }
    let adapter = Fake(Status::Unavailable, AtomicUsize::new(0));
    let results = Mutex::new(vec![]);
    let now = Instant::now();
    refresh::refresh(&f.data.repos, Some(&f.git), &adapter, |e| {
        results.lock().unwrap().push((now.elapsed(), e))
    });
    let results = results.into_inner().unwrap();
    let mut times = vec![];
    let mut missing = 0;
    let mut failed = 0;
    let mut first = None;
    for (elapsed, event) in &results {
        if let Progress::Row { error, ms, .. } = event {
            first.get_or_insert(elapsed.as_millis());
            match error {
                None => times.push(*ms),
                Some(Error::Missing) => missing += 1,
                Some(Error::NotRepository) => failed += 1,
                _ => panic!("unexpected error {error:?}"),
            }
        }
    }
    times.sort_unstable();
    assert_eq!((times.len(), missing, failed), (80, 10, 10));
    assert_eq!(adapter.1.load(Ordering::SeqCst), 1);
    let Some((_, Progress::Done { ms, peak })) = results.last() else {
        panic!()
    };
    assert!(*peak <= WORKERS && *peak > 1 && first.unwrap() < *ms as u128);
    println!("100 repos, 80 healthy, 10 missing, 10 invalid. First {} ms, total {ms} ms, peak {peak}, healthy median {} ms, p95 {} ms",first.unwrap(),times[40],times[75]);
}

#[test]
fn separate_push_host_and_nested_path_are_the_authority() {
    let mut f = Fixture::new();
    let dir = f.repo("dual");
    f.config(
        &dir,
        "remote.origin.url",
        "https://read.test/other/repo.git",
    );
    f.config(
        &dir,
        "remote.origin.pushurl",
        "https://old@write.test:8443/group/fork.git",
    );
    f.preference(
        Transport::Https,
        "write.test",
        Some(8443),
        "new@example.test",
    );
    let plan = f.plan(true).unwrap();
    assert_eq!(
        plan.view.fields[2].after,
        "https://new%40example.test@write.test:8443/group/fork.git"
    );
    let out = plan.execute(&f.git, &f.data).unwrap();
    assert_eq!(out.verified.len(), 3);
    assert_eq!(
        out.snapshot.unwrap().remotes[0].fetch[0]
            .as_ref()
            .unwrap()
            .host,
        "read.test"
    );
}

#[test]
fn a_rewrite_of_only_the_proposed_url_prevents_writing() {
    let mut f = Fixture::new();
    let dir = f.repo("future-rewrite");
    f.config(&dir, "remote.origin.url", "https://code.test/team/repo");
    f.config(
        &dir,
        "url.ssh://other.test/.insteadOf",
        "https://alex@code.test/",
    );
    f.preference(Transport::Https, "code.test", None, "alex");
    assert!(matches!(f.plan(true), Err(Error::Unsupported)));
    assert!(f.plan(false).is_ok());
}

#[test]
fn hostile_or_ambiguous_inputs_fail_closed() {
    for url in [
        "https://u:p@code.test/r",
        "https://dummy_token@code.test/r",
        "https://u%3Ap@code.test/r",
        "https://code.test:0/r",
        "https://code.test/group#fragment",
        "file:///tmp/r",
        "ssh://-option/r",
        "ext::command",
    ] {
        assert!(Endpoint::parse(url).is_none());
    }
    assert!(!remote_name("--upload-pack"));
    assert!(!remote_name("branch\nname"));
    assert!(!crate::endpoint::host("-proxy"));
    assert!(!crate::endpoint::label("a:b"));
    assert!(!crate::endpoint::label("user@host/path"));
}

#[test]
fn timeout_terminates_a_stalled_metadata_process() {
    use std::{process::Command, time::Duration};
    if std::env::var_os("GIM_TEST_STALL").is_some() {
        std::thread::sleep(Duration::from_secs(5));
        return;
    }
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.env("GIM_TEST_STALL", "1").args([
        "--exact",
        "tests::timeout_terminates_a_stalled_metadata_process",
    ]);
    assert_eq!(
        crate::runner::run(cmd, Duration::from_millis(150)),
        Err(Error::Timeout)
    );
}
