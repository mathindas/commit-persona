use crate::model::*;
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

struct LibraryLock(File);

impl Drop for LibraryLock {
    fn drop(&mut self) {
        // A descriptor inherited between fork and exec can outlive the Store.
        // Explicitly release the lock before closing our handle.
        let _ = self.0.unlock();
    }
}

pub struct Store {
    path: PathBuf,
    _lock: LibraryLock,
    original: Option<Vec<u8>>,
    pub data: Library,
}

const MAX_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_RECORDS: usize = 4096;

#[cfg(all(test, unix))]
#[test]
fn closing_store_releases_lock_even_with_a_duplicated_descriptor() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    // A concurrent fork can keep a duplicate open until exec.
    let duplicate = store._lock.0.try_clone().unwrap();
    assert_eq!(Store::open(dir.path()).err(), Some(Error::Busy));
    drop(store);
    let reopened = Store::open(dir.path()).unwrap();
    drop(duplicate);
    assert_eq!(Store::open(dir.path()).err(), Some(Error::Busy));
    drop(reopened);
}

fn plain_file(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() && crate::inspect::plain(&m) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        _ => Err(Error::Storage),
    }
}

fn read_library(path: &Path) -> Result<Option<Vec<u8>>> {
    if !plain_file(path)? {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| Error::Storage)?;
    if bytes.len() > MAX_BYTES {
        return Err(Error::Incompatible);
    }
    Ok(Some(bytes))
}

pub fn same_root(a: &str, b: &str) -> bool {
    a == b || (cfg!(windows) && a.to_lowercase() == b.to_lowercase())
}
impl Library {
    pub fn validate(&self) -> Result<()> {
        if self.version != 1
            || self.next_id == 0
            || self.profiles.len() > MAX_RECORDS
            || self.repos.len() > MAX_RECORDS
        {
            return Err(Error::Incompatible);
        }
        let mut ids = HashSet::new();
        let mut labels = HashSet::new();
        for p in &self.profiles {
            if p.id == 0
                || p.id >= self.next_id
                || !ids.insert(p.id)
                || !labels.insert(p.label.to_lowercase())
                || !valid_text(&p.label)
                || p.username
                    .as_deref()
                    .is_some_and(|s| !crate::endpoint::label(s))
                || !valid_text(&p.name)
                || !valid_email(&p.email)
                || p.preference.as_ref().is_some_and(|v| !v.valid())
            {
                return Err(Error::Invalid);
            }
        }
        let profile_ids = ids.clone();
        let mut roots = HashSet::new();
        for r in &self.repos {
            if r.id == 0
                || r.id >= self.next_id
                || !ids.insert(r.id)
                || !Path::new(&r.path).is_absolute()
                || r.path.len() > 32768
                || r.path.chars().any(unsafe_display)
                || Path::new(&r.path)
                    .components()
                    .any(|part| part == std::path::Component::ParentDir)
                || !roots.insert(if cfg!(windows) {
                    r.path.to_lowercase()
                } else {
                    r.path.clone()
                })
                || r.profile_id.is_some_and(|id| !profile_ids.contains(&id))
                || r.remote.as_ref().is_some_and(|n| !remote_name(n))
                || (r.push && (r.profile_id.is_none() || r.remote.is_none()))
            {
                return Err(Error::Invalid);
            }
        }
        Ok(())
    }
    fn allocate(&mut self) -> Result<u32> {
        let id = self.next_id;
        self.next_id = id.checked_add(1).ok_or(Error::Invalid)?;
        Ok(id)
    }
    pub fn register(&mut self, root: &Path) -> Result<()> {
        let path = root.to_str().ok_or(Error::Unsupported)?.to_owned();
        if self.repos.len() >= MAX_RECORDS
            || !root.is_absolute()
            || path.len() > 32768
            || path.chars().any(unsafe_display)
        {
            return Err(Error::Invalid);
        }
        if self.repos.iter().any(|r| same_root(&r.path, &path)) {
            return Err(Error::Duplicate);
        }
        let id = self.allocate()?;
        self.repos.push(Repo {
            id,
            path,
            profile_id: None,
            remote: None,
            push: false,
        });
        Ok(())
    }
    pub fn save_profile(&mut self, mut p: Profile) -> Result<()> {
        if p.id == 0 {
            p.id = self.allocate()?;
            self.profiles.push(p)
        } else {
            let id = p.id;
            *self
                .profiles
                .iter_mut()
                .find(|a| a.id == id)
                .ok_or(Error::Invalid)? = p;
        }
        self.validate()
    }
    pub fn remove_profile(&mut self, id: u32, references: &[u32]) -> Result<()> {
        let actual: Vec<_> = self
            .repos
            .iter()
            .filter(|r| r.profile_id == Some(id))
            .map(|r| r.id)
            .collect();
        if actual != references {
            return Err(Error::Referenced);
        }
        let index = self
            .profiles
            .iter()
            .position(|p| p.id == id)
            .ok_or(Error::Invalid)?;
        self.profiles.remove(index);
        for repo in &mut self.repos {
            if repo.profile_id == Some(id) {
                repo.profile_id = None;
                repo.push = false;
            }
        }
        Ok(())
    }
    pub fn repo(&self, id: u32) -> Result<&Repo> {
        self.repos.iter().find(|r| r.id == id).ok_or(Error::Invalid)
    }
}
impl Store {
    pub fn open(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir).map_err(|_| Error::Storage)?;
        if !crate::inspect::plain(&fs::symlink_metadata(dir).map_err(|_| Error::Storage)?) {
            return Err(Error::Storage);
        }
        let dir = dunce::canonicalize(dir).map_err(|_| Error::Storage)?;
        plain_file(&dir.join("library.lock"))?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("library.lock"))
            .map_err(|_| Error::Storage)?;
        lock.try_lock().map_err(|_| Error::Busy)?;
        let lock = LibraryLock(lock);
        let path = dir.join("library.json");
        let original = read_library(&path)?;
        let data: Library = match &original {
            Some(bytes) => serde_json::from_slice(bytes).map_err(|_| Error::Incompatible)?,
            None => Library::default(),
        };
        data.validate().map_err(|_| Error::Incompatible)?;
        Ok(Self {
            path,
            original,
            _lock: lock,
            data,
        })
    }
    pub(crate) fn check_current(&self) -> Result<()> {
        let dir = self.path.parent().ok_or(Error::Storage)?;
        if dunce::canonicalize(dir).map_err(|_| Error::Storage)? != dir
            || !plain_file(&dir.join("library.lock"))?
            || read_library(&self.path)? != self.original
        {
            return Err(Error::Storage);
        }
        Ok(())
    }
    pub fn update(&mut self, change: impl FnOnce(&mut Library) -> Result<()>) -> Result<Library> {
        let mut next = self.data.clone();
        change(&mut next)?;
        next.validate()?;
        let dir = self.path.parent().ok_or(Error::Storage)?;
        let bytes = serde_json::to_vec_pretty(&next).map_err(|_| Error::Storage)?;
        if bytes.len() > MAX_BYTES {
            return Err(Error::Storage);
        }
        self.check_current()?;
        let mut file = NamedTempFile::new_in(dir).map_err(|_| Error::Storage)?;
        file.write_all(&bytes).map_err(|_| Error::Storage)?;
        file.flush()
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| Error::Storage)?;
        self.check_current()?;
        file.persist(&self.path).map_err(|_| Error::Storage)?;
        self.original = Some(bytes);
        #[cfg(unix)]
        if let Ok(parent) = File::open(dir) {
            let _ = parent.sync_all();
        }
        self.data = next.clone();
        Ok(next)
    }
}
