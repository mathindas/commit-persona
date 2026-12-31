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
            username: None,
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
fn register_without_profiles_and_apply_one_account_to_two_folders() {
    let mut f = Fixture::new();
    let profile = f.data.profiles.remove(0);
    let a = f.repo("one");
    let b = f.repo("two");
    let c = f.repo("other");
    assert!(f.data.profiles.is_empty());
    assert!(f.data.repos.iter().all(|r| r.profile_id.is_none()));
    f.data.validate().unwrap();
    f.data.profiles.push(profile);
    let mut store = Store::open(&f.tmp.path().join("app")).unwrap();
    store
        .update(|d| {
            *d = f.data.clone();
            Ok(())
        })
        .unwrap();
    let mut plans = Plans::default();
    let first = f.select(false);
    let second = Selection {
        repo_id: 3,
        ..first.clone()
    };
    let views = plans
        .preview(&f.git, &store.data, vec![first, second])
        .unwrap();
    assert_eq!(views.len(), 2);
    assert_eq!(
        f.git.get(&a, &["config", "user.name"]).unwrap().trim(),
        "Inherited"
    );
    for row in views {
        let ticket = row.preview.unwrap().ticket;
        assert!(plans.apply(&f.git, &mut store, ticket).unwrap().saved);
        assert!(matches!(
            plans.apply(&f.git, &mut store, ticket),
            Err(Error::Stale)
        ));
    }
    for path in [a, b] {
        assert_eq!(
            f.git
                .get(&path, &["config", "--local", "user.name"])
                .unwrap()
                .trim(),
            "Alex Example"
        );
    }
    assert_eq!(
        f.git.get(&c, &["config", "user.name"]).unwrap().trim(),
        "Inherited"
    );
    drop(store);
    let data = Store::open(&f.tmp.path().join("app")).unwrap().data;
    assert_eq!(
        data.repos.iter().map(|r| r.profile_id).collect::<Vec<_>>(),
        [Some(1), Some(1), None]
    );
}
#[test]
fn bulk_handles_missing_and_stale_independently_and_invalidates_previous_review() {
    let mut f = Fixture::new();
    let a = f.repo("changed");
    f.repo("ready");
    f.repo("missing");
    f.data.repos[2].path.push_str("-gone");
    let mut store = Store::open(&f.tmp.path().join("app")).unwrap();
    store
        .update(|d| {
            *d = f.data.clone();
            Ok(())
        })
        .unwrap();
    let mut plans = Plans::default();
    let first = f.select(false);
    let old = plans
        .preview(&f.git, &store.data, vec![first.clone()])
        .unwrap()[0]
        .preview
        .as_ref()
        .unwrap()
        .ticket;
    assert!(matches!(
        plans.preview(&f.git, &store.data, vec![first.clone(), first.clone()]),
        Err(Error::Invalid)
    ));
    let selections = (2..=4)
        .map(|repo_id| Selection {
            repo_id,
            ..first.clone()
        })
        .collect();
    let views = plans.preview(&f.git, &store.data, selections).unwrap();
    assert_eq!(views[2].error, Some(Error::Missing));
    assert!(views[2].preview.is_none());
    assert!(matches!(
        plans.apply(&f.git, &mut store, old),
        Err(Error::Stale)
    ));
    f.config(&a, "user.name", "External");
    let ticket = |idx: usize| views[idx].preview.as_ref().unwrap().ticket;
    assert!(matches!(
        plans.apply(&f.git, &mut store, ticket(0)),
        Err(Error::Stale)
    ));
    assert!(plans.apply(&f.git, &mut store, ticket(1)).unwrap().saved);
    assert_eq!(
        f.git.get(&a, &["config", "user.name"]).unwrap().trim(),
        "External"
    );
    assert_eq!(store.data.repos[0].profile_id, None);
    assert_eq!(store.data.repos[1].profile_id, Some(1));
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
    // Seed a linked checkout without needing a commit or Git's newer
    // 'worktree add --orphan' option. Verify the layout with Git itself.
    let linked = dir.with_file_name("linked");
    let admin = dir.join(".git/worktrees/linked");
    fs::create_dir(&linked).unwrap();
    fs::create_dir_all(&admin).unwrap();
    fs::write(
        linked.join(".git"),
        format!("gitdir: {}\n", admin.display()),
    )
    .unwrap();
    fs::write(
        admin.join("gitdir"),
        format!("{}\n", linked.join(".git").display()),
    )
    .unwrap();
    fs::write(admin.join("commondir"), "../..\n").unwrap();
    fs::write(admin.join("HEAD"), "ref: refs/heads/linked\n").unwrap();
    let trees = f
        .git
        .get(&dir, &["worktree", "list", "--porcelain"])
        .unwrap();
    assert!(trees.lines().any(|line| line == "branch refs/heads/linked"));
    assert_eq!(f.git.root(&linked).unwrap(), linked);
    let common = f
        .git
        .get(
            &linked,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )
        .unwrap();
    assert_eq!(
        dunce::canonicalize(common.trim_end()).unwrap(),
        dir.join(".git")
    );
    assert!(f.read().shared);
    assert!(matches!(f.plan(false), Err(Error::Shared)));
    f.data.register(&linked).unwrap();
    let mut selection = f.select(false);
    selection.repo_id = f.data.repos[1].id;
    assert!(matches!(
        Plan::build(&f.git, &f.data, selection, 2),
        Err(Error::Shared)
    ));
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
    // Include CJK, an accented character and spaces in the working tree path.
    let dir = f.repo("Project \u{90e8}\u{9580} \u{00c5} folder");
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
fn global_identity_is_distinct_from_github_and_repository_config() {
    struct GithubFixture;
    impl Adapter for GithubFixture {
        fn list(&self, _: &Git) -> Discovery {
            Discovery::parse(Ok((0, "personal-dev\n".into())))
        }
    }
    let mut f = Fixture::new();
    let dir = f.repo("work");
    f.config(&dir, "user.name", "Project Author");
    f.config(&dir, "user.email", "project@example.test");
    let tools = discovery::Tools::check(Some(&f.git), &GithubFixture);
    assert_eq!(tools.discovery.labels, ["personal-dev"]);
    let json = serde_json::to_value(&tools).unwrap();
    assert_eq!(json["globalIdentity"]["email"], "inherited@example.test");
    let global = tools.global_identity.unwrap();
    assert_eq!(global.name, "Inherited");
    assert_eq!(global.username, None);
    assert_eq!(f.read().author.unwrap().email, "project@example.test");
}

#[test]
fn global_identity_uses_only_explicit_fields_even_if_discovery_fails() {
    let f = Fixture::new();
    let file = f.git.global.as_ref().unwrap();
    let adapter = Fake(Status::Failed, AtomicUsize::new(0));
    let read = || discovery::Tools::check(Some(&f.git), &adapter).global_identity;
    fs::write(
        file,
        "[user]\n username = work-user\n email = team@example.test\n email = work@example.test\n",
    )
    .unwrap();
    let result = read().unwrap();
    assert_eq!(result.username.as_deref(), Some("work-user"));
    assert_eq!(result.email, "work@example.test");
    assert!(result.name.is_empty());
    fs::write(
        file,
        "[user]\n username = ghp_blocked\n email = bad\n[credential]\n username = unrelated\n",
    )
    .unwrap();
    assert!(read().is_none());
}

#[test]
fn username_round_trips_without_push_and_legacy_profiles_still_load() {
    let f = Fixture::new();
    let old = serde_json::to_string(&f.data).unwrap();
    assert!(!old.contains("username"));
    let mut lib: Library = serde_json::from_str(&old).unwrap();
    lib.validate().unwrap();
    let mut p = lib.profiles[0].clone();
    p.username = Some("alex-work".into());
    lib.save_profile(p).unwrap();
    let mut reloaded: Library =
        serde_json::from_str(&serde_json::to_string(&lib).unwrap()).unwrap();
    assert_eq!(reloaded.profiles[0].username.as_deref(), Some("alex-work"));
    assert!(reloaded.profiles[0].preference.is_none());
    reloaded.profiles[0].username = Some("ghp_rejected".into());
    assert_eq!(reloaded.validate(), Err(Error::Invalid));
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
    if std::env::var_os("COMMIT_PERSONA_TEST_STALL").is_some() {
        std::thread::sleep(Duration::from_secs(5));
        return;
    }
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.env("COMMIT_PERSONA_TEST_STALL", "1").args([
        "--exact",
        "tests::timeout_terminates_a_stalled_metadata_process",
    ]);
    assert_eq!(
        crate::runner::run(cmd, Duration::from_millis(150)),
        Err(Error::Timeout)
    );
}

#[test]
fn separate_git_directory_is_inspectable_but_read_only() {
    let mut f = Fixture::new();
    let dir = f.tmp.path().join("separate");
    fs::create_dir(&dir).unwrap();
    f.git
        .get(&dir, &["init", "-q", "--separate-git-dir=../metadata"])
        .unwrap();
    f.data
        .register(&dunce::canonicalize(&dir).unwrap())
        .unwrap();
    assert!(f.read().shared);
    assert!(matches!(f.plan(false), Err(Error::Shared)));
}

#[test]
fn existing_metadata_must_be_safe_for_preview() {
    let mut f = Fixture::new();
    let dir = f.repo("metadata");
    let marker = "ghs_fixtureOnly";
    f.config(
        &dir,
        "remote.origin.url",
        &format!("https://example.test/{marker}/repo"),
    );
    f.config(&dir, "user.name", marker);
    let snapshot = f.read();
    assert!(!serde_json::to_string(&snapshot).unwrap().contains(marker));
    assert!(matches!(f.plan(false), Err(Error::Unsupported)));
    for value in ["", "  ", "a\nb", &"x".repeat(201), "abc\u{202e}xyz", marker] {
        assert!(!valid_text(value));
    }
}

#[test]
fn external_library_edits_survive_an_update() {
    let tmp = tempfile::tempdir().unwrap();
    let mut store = Store::open(tmp.path()).unwrap();
    store.update(|_| Ok(())).unwrap();
    let file = tmp.path().join("library.json");
    fs::write(&file, b"incomplete").unwrap();
    assert!(matches!(store.update(|_| Ok(())), Err(Error::Storage)));
    assert_eq!(fs::read(file).unwrap(), b"incomplete");
}

#[test]
fn runtime_scope_change_prevents_writes() {
    let mut f = Fixture::new();
    let dir = f.repo("changing");
    let plan = f.plan(false).unwrap();
    let original = fs::read(dir.join(".git/config")).unwrap();
    let out = plan
        .execute_with(&f.git, &f.data, |i, _| {
            if i == 0 {
                fs::create_dir(dir.join(".git/worktrees")).unwrap();
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(out.failure, Some(Error::Stale));
    assert_eq!(fs::read(dir.join(".git/config")).unwrap(), original);
}

#[test]
fn resource_limits_and_malformed_data_fail_closed() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("library.json");
    let file = fs::File::create(&path).unwrap();
    file.set_len(8 * 1024 * 1024 + 1).unwrap();
    drop(file);
    assert!(matches!(Store::open(temp.path()), Err(Error::Incompatible)));
    assert_eq!(fs::metadata(path).unwrap().len(), 8 * 1024 * 1024 + 1);
    assert_eq!(
        Discovery::parse(Ok((0, "label\n".repeat(513)))).status,
        Status::Failed
    );
    let mut f = Fixture::new();
    let dir = f.repo("bounded");
    let config = dir.join(".git/config");
    let entries: String = (0..65)
        .map(|i| format!("[remote \"r{i}\"]\nurl = https://example.test/r{i}\n"))
        .collect();
    fs::write(&config, entries).unwrap();
    assert!(matches!(f.plan(false), Err(Error::Unsupported)));
    fs::write(&config, "[broken").unwrap();
    assert!(f.plan(false).is_err());
    assert_eq!(fs::read_to_string(&config).unwrap(), "[broken");
}

#[test]
fn output_limit_and_process_errors_are_structured() {
    use std::{io::Write, process::Command, time::Duration};
    if std::env::var_os("COMMIT_PERSONA_TEST_OUTPUT").is_some() {
        let _ = std::io::stdout().write_all(&vec![b'a'; 1_048_577]);
        return;
    }
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.env("COMMIT_PERSONA_TEST_OUTPUT", "1").args([
        "--exact",
        "tests::output_limit_and_process_errors_are_structured",
    ]);
    assert_eq!(
        crate::runner::run(cmd, Duration::from_secs(8)),
        Err(Error::Malformed)
    );
    let temp = tempfile::tempdir().unwrap();
    let missing = Command::new(temp.path().join("missing"));
    assert_eq!(
        crate::runner::run(missing, Duration::from_secs(1)),
        Err(Error::GitUnavailable)
    );
}

#[test]
fn repository_executables_are_not_installations() {
    let mut f = Fixture::new();
    let dir = f.repo("tools");
    let bin = dir.join("bin");
    fs::create_dir(&bin).unwrap();
    fs::write(
        bin.join(format!("git{}", std::env::consts::EXE_SUFFIX)),
        b"fixture",
    )
    .unwrap();
    assert!(crate::runner::executable(&bin, "git").is_none());
    assert!(crate::runner::executable(Path::new("."), "git").is_none());
}

#[cfg(unix)]
#[test]
fn config_and_store_links_do_not_grant_write_access() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let mut f = Fixture::new();
    let dir = f.repo("links");
    let config = dir.join(".git/config");
    let external = f.tmp.path().join("original");
    fs::rename(&config, &external).unwrap();
    symlink(&external, &config).unwrap();
    assert!(matches!(f.plan(false), Err(Error::Shared)));
    let db = f.tmp.path().join("db");
    let mut store = Store::open(&db).unwrap();
    store.update(|_| Ok(())).unwrap();
    let path = db.join("library.json");
    assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
    fs::rename(&path, db.join("real")).unwrap();
    symlink("real", &path).unwrap();
    assert!(matches!(store.update(|_| Ok(())), Err(Error::Storage)));
    drop(store);
    assert_eq!(Store::open(&db).err(), Some(Error::Storage));
}
