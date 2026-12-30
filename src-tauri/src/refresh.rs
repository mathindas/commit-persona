use crate::{
    discovery::{Adapter, Tools},
    model::*,
    runner::Git,
};
use serde::Serialize;
use std::{
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::Instant,
};

pub const WORKERS: usize = 4;
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Progress {
    Tools {
        tools: Tools,
    },
    Row {
        id: u32,
        snapshot: Option<Snapshot>,
        error: Option<Error>,
        ms: u64,
    },
    Done {
        ms: u64,
        peak: usize,
    },
}
pub fn refresh(
    repos: &[Repo],
    git: Option<&Git>,
    adapter: &dyn Adapter,
    send: impl Fn(Progress) + Sync,
) {
    let start = Instant::now();
    let queue = AtomicUsize::new(0);
    let active = AtomicUsize::new(0);
    let peak = AtomicUsize::new(0);
    thread::scope(|scope| {
        scope.spawn(|| {
            send(Progress::Tools {
                tools: Tools::check(git, adapter),
            })
        });
        for _ in 0..WORKERS.min(repos.len()) {
            scope.spawn(|| {
                while let Some(repo) = repos.get(queue.fetch_add(1, Ordering::Relaxed)) {
                    let now = Instant::now();
                    peak.fetch_max(
                        active.fetch_add(1, Ordering::Relaxed) + 1,
                        Ordering::Relaxed,
                    );
                    let result = git
                        .ok_or(Error::GitUnavailable)
                        .and_then(|g| g.inspect(repo));
                    active.fetch_sub(1, Ordering::Relaxed);
                    let error = result.as_ref().err().copied();
                    send(Progress::Row {
                        id: repo.id,
                        snapshot: result.ok().map(|r| r.snapshot),
                        error,
                        ms: now.elapsed().as_millis() as u64,
                    });
                }
            });
        }
    });
    send(Progress::Done {
        ms: start.elapsed().as_millis() as u64,
        peak: peak.load(Ordering::Relaxed),
    });
}
