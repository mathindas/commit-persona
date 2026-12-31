#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use commit_persona::{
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
    plans: Plans,
}
impl Session {
    fn store(&mut self) -> Result<&mut Store> {
        self.store.as_mut().map_err(|e| *e)
    }
    fn update(&mut self, f: impl FnOnce(&mut Library) -> Result<()>) -> Result<Library> {
        let data = self.store()?.update(f)?;
        self.plans.clear();
        Ok(data)
    }
}
struct Backend {
    session: Mutex<Session>,
    refreshing: AtomicBool,
    picking: AtomicBool,
    login: discovery::Login,
}

struct InProgress<'a>(&'a AtomicBool);
impl<'a> InProgress<'a> {
    fn enter(flag: &'a AtomicBool) -> Result<Self> {
        if flag.swap(true, Ordering::AcqRel) {
            return Err(Error::Busy);
        }
        Ok(Self(flag))
    }
}
impl Drop for InProgress<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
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
fn github_login(state: State<'_, Backend>) -> Result<discovery::Discovery> {
    state.login.start()
}
#[tauri::command]
fn cancel_login(state: State<'_, Backend>) {
    state.login.cancel()
}

#[derive(serde::Serialize)]
struct Added {
    library: Library,
    ids: Vec<u32>,
    failures: Vec<(String, Error)>,
}
#[tauri::command(async)]
fn add_folder(app: tauri::AppHandle, state: State<'_, Backend>) -> Result<Option<Added>> {
    let _picking = InProgress::enter(&state.picking)?;
    let Some(paths) = app
        .dialog()
        .file()
        .set_title("Add Git folders")
        .blocking_pick_folders()
    else {
        return Ok(None);
    };
    if paths.len() > commit_persona::store::MAX_RECORDS {
        return Err(Error::Invalid);
    }
    let git = Git::find()?;
    let mut roots = Vec::new();
    let mut failures = Vec::new();
    for path in paths {
        let Ok(dir) = path.into_path() else {
            failures.push(("Folder".into(), Error::Unsupported));
            continue;
        };
        let label = dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        match git.root(&dir) {
            Ok(root) => roots.push((label, root)),
            Err(error) => failures.push((label, error)),
        }
    }
    let mut ids = Vec::new();
    let mut session = state.lock()?;
    let library = if roots.is_empty() {
        session.store()?.data.clone()
    } else {
        session.update(|data| {
            for (label, root) in roots {
                match data.register(&root) {
                    Ok(()) => ids.push(data.repos.last().ok_or(Error::Missing)?.id),
                    Err(e) => failures.push((label, e)),
                }
            }
            Ok(())
        })?
    };
    Ok(Some(Added {
        library,
        ids,
        failures,
    }))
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
fn preview(state: State<'_, Backend>, selections: Vec<Selection>) -> Result<Vec<Review>> {
    let mut session = state.lock()?;
    let Session { plans, store } = &mut *session;
    let data = &store.as_ref().map_err(|e| *e)?.data;
    plans.preview(&Git::find()?, data, selections)
}
#[tauri::command(async)]
fn apply(state: State<'_, Backend>, ticket: u32) -> Result<Outcome> {
    let mut session = state.lock()?;
    let Session { plans, store } = &mut *session;
    plans.apply(&Git::find()?, store.as_mut().map_err(|e| *e)?, ticket)
}
#[tauri::command]
async fn refresh(
    app: tauri::AppHandle,
    progress: Channel<Progress>,
    ids: Option<Vec<u32>>,
) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Backend>();
        let _refresh = InProgress::enter(&state.refreshing)?;
        let mut repos = state.lock()?.store()?.data.repos.clone();
        if let Some(ids) = ids {
            if ids.is_empty() || ids.len() > repos.len() {
                return Err(Error::Invalid);
            }
            let requested = ids.len();
            let ids: std::collections::HashSet<_> = ids.into_iter().collect();
            repos.retain(|repo| ids.contains(&repo.id));
            if requested != repos.len() {
                return Err(Error::Invalid);
            }
        }
        refresh::refresh(
            &repos,
            Git::find().ok().as_ref(),
            &discovery::Github,
            |ev| {
                let _ = progress.send(ev);
            },
        );
        Ok(())
    })
    .await
    .map_err(|_| Error::Busy)?
}

fn local_page(url: &tauri::Url, dev: bool) -> bool {
    if !url.username().is_empty()
        || url.password().is_some()
        || !matches!(url.path(), "" | "/" | "/index.html")
    {
        return false;
    }
    let origin = (url.scheme(), url.host_str(), url.port());
    if dev {
        origin == ("http", Some("localhost"), Some(1420))
    } else if cfg!(windows) {
        origin == ("http", Some("tauri.localhost"), None)
    } else {
        origin == ("tauri", Some("localhost"), None)
    }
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
                    plans: Plans::default(),
                }),
                refreshing: AtomicBool::new(false),
                picking: AtomicBool::new(false),
                login: discovery::Login::default(),
            });
            let config = app
                .config()
                .app
                .windows
                .first()
                .ok_or("Missing main window")?;
            tauri::WebviewWindowBuilder::from_config(app, config)?
                .on_navigation(|url| {
                    local_page(
                        url,
                        cfg!(all(debug_assertions, not(feature = "custom-protocol"))),
                    )
                })
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
                .build()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                window.state::<Backend>().login.cancel();
            }
        })
        .invoke_handler(tauri::generate_handler![
            load_library,
            github_login,
            cancel_login,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_navigation_excludes_dev_and_remote_pages() {
        let allowed = |s: &str, dev| local_page(&tauri::Url::parse(s).unwrap(), dev);
        assert!(allowed(
            if cfg!(windows) {
                "http://tauri.localhost/"
            } else {
                "tauri://localhost/index.html"
            },
            false
        ));
        assert!(allowed("http://localhost:1420/", true));
        for url in [
            "http://localhost:1420/",
            "https://example.test/",
            "file:///index.html",
            "http://tauri.localhost:8080/",
            "tauri://localhost/other",
        ] {
            assert!(!allowed(url, false));
        }
    }

    #[test]
    fn operation_guard_releases_on_return() {
        let flag = AtomicBool::new(false);
        let first = InProgress::enter(&flag).unwrap();
        assert!(matches!(InProgress::enter(&flag), Err(Error::Busy)));
        drop(first);
        assert!(InProgress::enter(&flag).is_ok());
    }
}
