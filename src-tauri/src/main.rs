#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use git_identity_manager::{
    discovery, model::*, plan::*, refresh, refresh::Progress, runner::Git, store::Store,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use tauri::{ipc::Channel, Manager, State};
use tauri_plugin_dialog::DialogExt;

struct Session {
    store: Result<Store>,
    plan: Option<Plan>,
    ticket: u32,
}
impl Session {
    fn store(&mut self) -> Result<&mut Store> {
        self.store.as_mut().map_err(|e| *e)
    }
    fn update(&mut self, f: impl FnOnce(&mut Library) -> Result<()>) -> Result<Library> {
        let data = self.store()?.update(f)?;
        self.plan = None;
        Ok(data)
    }
}
struct Backend {
    session: Mutex<Session>,
    refreshing: AtomicBool,
}
impl Backend {
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Session>> {
        self.session.lock().map_err(|_| Error::Busy)
    }
}

#[tauri::command(async)]
fn load_library(state: State<'_, Backend>) -> Result<Library> {
    Ok(state.lock()?.store()?.data.clone())
}

#[tauri::command(async)]
fn add_folder(app: tauri::AppHandle, state: State<'_, Backend>) -> Result<Option<Library>> {
    let Some(path) = app
        .dialog()
        .file()
        .set_title("Add a Git repository")
        .blocking_pick_folder()
    else {
        return Ok(None);
    };
    let dir = path.into_path().map_err(|_| Error::Unsupported)?;
    let root = Git::find()?.root(&dir)?;
    state.lock()?.update(|data| data.register(&root)).map(Some)
}
#[tauri::command(async)]
fn save_profile(state: State<'_, Backend>, profile: Profile) -> Result<Library> {
    state.lock()?.update(|data| data.save_profile(profile))
}
#[tauri::command(async)]
fn remove_profile(state: State<'_, Backend>, id: u32, references: Vec<u32>) -> Result<Library> {
    state
        .lock()?
        .update(|data| data.remove_profile(id, &references))
}
#[tauri::command(async)]
fn forget_repo(state: State<'_, Backend>, id: u32) -> Result<Library> {
    state.lock()?.update(|data| {
        data.repo(id)?;
        data.repos.retain(|r| r.id != id);
        Ok(())
    })
}
#[tauri::command(async)]
fn preview(state: State<'_, Backend>, selection: Selection) -> Result<Preview> {
    let mut session = state.lock()?;
    session.plan = None;
    session.ticket = session.ticket.checked_add(1).ok_or(Error::Busy)?;
    let ticket = session.ticket;
    let plan = Plan::build(&Git::find()?, &session.store()?.data, selection, ticket)?;
    let view = plan.view.clone();
    session.plan = Some(plan);
    Ok(view)
}
#[tauri::command(async)]
fn apply(state: State<'_, Backend>, ticket: u32) -> Result<Outcome> {
    let mut session = state.lock()?;
    let plan = session
        .plan
        .take()
        .filter(|p| p.view.ticket == ticket)
        .ok_or(Error::Stale)?;
    let mut out = plan.execute(&Git::find()?, &session.store()?.data)?;
    if out.failure.is_none() {
        if let Err(e) = session.update(|data| {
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
            out.failure = Some(e)
        } else {
            out.saved = true
        }
    }
    Ok(out)
}
#[tauri::command]
async fn refresh(app: tauri::AppHandle, progress: Channel<Progress>) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Backend>();
        let repos = state.lock()?.store()?.data.repos.clone();
        if state.refreshing.swap(true, Ordering::AcqRel) {
            return Err(Error::Busy);
        }
        refresh::refresh(
            &repos,
            Git::find().ok().as_ref(),
            &discovery::Github,
            |ev| {
                let _ = progress.send(ev);
            },
        );
        state.refreshing.store(false, Ordering::Release);
        Ok(())
    })
    .await
    .map_err(|_| Error::Busy)?
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let store = app
                .path()
                .app_data_dir()
                .map_err(|_| Error::Storage)
                .and_then(|p| Store::open(&p));
            app.manage(Backend {
                session: Mutex::new(Session {
                    store,
                    plan: None,
                    ticket: 0,
                }),
                refreshing: AtomicBool::new(false),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load_library,
            add_folder,
            save_profile,
            remove_profile,
            forget_repo,
            preview,
            apply,
            refresh
        ])
        .run(tauri::generate_context!())
        .expect("Desktop initialization failed");
}
