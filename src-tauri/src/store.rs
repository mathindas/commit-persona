use crate::model::*;
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub struct Store {
    path: PathBuf,
    _lock: File,
    pub data: Library,
}

pub fn same_root(a: &str, b: &str) -> bool {
    a == b || (cfg!(windows) && a.to_lowercase() == b.to_lowercase())
}
impl Library {
    pub fn validate(&self) -> Result<()> {
        if self.version != 1 || self.next_id == 0 {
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
                || !valid_text(&p.name)
                || !valid_text(&p.email)
                || !p
                    .email
                    .split_once('@')
                    .is_some_and(|(u, d)| !u.is_empty() && !d.is_empty() && !d.contains('@'))
                || p.email.chars().any(char::is_whitespace)
                || p.preference.as_ref().is_some_and(|v| !v.valid())
            {
                return Err(Error::Invalid);
            }
        }
        for (i, r) in self.repos.iter().enumerate() {
            if r.id == 0
                || r.id >= self.next_id
                || !ids.insert(r.id)
                || !Path::new(&r.path).is_absolute()
                || r.path.chars().any(char::is_control)
                || self.repos[..i].iter().any(|a| same_root(&a.path, &r.path))
                || r.profile_id
                    .is_some_and(|id| !self.profiles.iter().any(|p| p.id == id))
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
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("library.lock"))
            .map_err(|_| Error::Storage)?;
        lock.try_lock().map_err(|_| Error::Busy)?;
        let path = dir.join("library.json");
        let data: Library = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| Error::Incompatible)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Library::default(),
            Err(_) => return Err(Error::Storage),
        };
        data.validate().map_err(|_| Error::Incompatible)?;
        Ok(Self {
            path,
            _lock: lock,
            data,
        })
    }
    pub fn update(&mut self, change: impl FnOnce(&mut Library) -> Result<()>) -> Result<Library> {
        let mut next = self.data.clone();
        change(&mut next)?;
        next.validate()?;
        let dir = self.path.parent().ok_or(Error::Storage)?;
        let mut file = NamedTempFile::new_in(dir).map_err(|_| Error::Storage)?;
        serde_json::to_writer_pretty(&mut file, &next).map_err(|_| Error::Storage)?;
        file.flush()
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| Error::Storage)?;
        file.persist(&self.path).map_err(|_| Error::Storage)?;
        #[cfg(unix)]
        if let Ok(parent) = File::open(dir) {
            let _ = parent.sync_all();
        }
        self.data = next.clone();
        Ok(next)
    }
}
