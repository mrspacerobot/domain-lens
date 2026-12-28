//! The disposable copy that the demo edits. Saving can only reach this copy:
//! no path from the command line is ever written.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug)]
pub struct Fixture {
    directory: PathBuf,
    file: PathBuf,
    keep: bool,
    removed: Removed,
}

/// Set once the copy is cleaned up. Saving holds the lock while it writes, so
/// cleanup waits for it and nothing is written afterwards.
type Removed = Arc<Mutex<bool>>;

fn lock(removed: &Removed) -> MutexGuard<'_, bool> {
    removed.lock().unwrap_or_else(PoisonError::into_inner)
}

const SOURCE: &str = "source";
const STAGED: &str = "save.tmp";
/// Neovim's private home, inside the directory so one cleanup removes both.
const HOME: &str = "nvim-home";
const RECOVERED: &str = "unsaved-edits";

impl Fixture {
    /// Makes a new private directory under `parent` holding `contents`.
    /// Refuses a parent inside a Git working tree, so a redirected TMPDIR
    /// cannot put the copy among repository files.
    pub fn create(parent: &Path, name: &str, contents: &[u8]) -> io::Result<Self> {
        let mut parts = Path::new(name).components();
        if !matches!(
            (parts.next(), parts.next()),
            (Some(Component::Normal(_)), None)
        ) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected a file name",
            ));
        }
        let parent = parent.canonicalize()?;
        if parent.ancestors().any(|dir| dir.join(".git").exists()) {
            let message = format!("{} is inside a Git repository", parent.display());
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, message));
        }
        let directory = parent.join(unique_name()?);
        DirBuilder::new().mode(0o700).create(&directory)?;
        let file = directory.join(SOURCE).join(name);
        let fixture = Self {
            directory,
            file,
            keep: false,
            removed: Removed::default(),
        };
        fs::create_dir(fixture.directory.join(SOURCE))?;
        fixture.save(contents)?;
        Ok(fixture)
    }

    pub fn path(&self) -> &Path {
        &self.file
    }

    pub fn home(&self) -> PathBuf {
        self.directory.join(HOME)
    }

    /// Keeps edits that could not be saved, and the directory they are in.
    pub fn recover(&mut self, contents: &[u8]) -> io::Result<PathBuf> {
        let path = self.directory.join(RECOVERED);
        let _ = fs::remove_file(&path);
        write_new(&path, contents)?;
        self.keep();
        Ok(path)
    }

    /// Writes a new file and renames it over the copy. Renaming replaces a
    /// symlink planted at that name instead of writing through it.
    pub fn save(&self, contents: &[u8]) -> io::Result<()> {
        let removed = lock(&self.removed);
        if *removed {
            return Err(io::Error::other("the copy was already removed"));
        }
        let staged = self.directory.join(STAGED);
        let written = write_new(&staged, contents);
        let saved = written.and_then(|()| fs::rename(&staged, &self.file));
        if saved.is_err() {
            let _ = fs::remove_file(&staged);
        }
        saved
    }

    /// What another thread needs to remove the copy.
    pub fn cleanup(&self) -> Cleanup {
        Cleanup {
            directory: self.directory.clone(),
            file: self.file.clone(),
            keep: self.keep,
            removed: Arc::clone(&self.removed),
        }
    }

    /// Leaves the copy on disk for inspection.
    pub fn keep(&mut self) {
        self.keep = true;
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.cleanup().remove();
    }
}

pub struct Cleanup {
    directory: PathBuf,
    file: PathBuf,
    keep: bool,
    removed: Removed,
}

impl Cleanup {
    // Removes only what the fixture created; `remove_dir` fails, harmlessly,
    // if anything else appeared in the directory.
    pub fn remove(&self) {
        let mut removed = lock(&self.removed);
        *removed = true;
        let _ = fs::remove_file(self.directory.join(STAGED));
        // Does not follow symlinks out of the directory.
        let _ = fs::remove_dir_all(self.directory.join(HOME));
        if !self.keep {
            let _ = fs::remove_file(&self.file);
            let _ = fs::remove_dir(self.directory.join(SOURCE));
            let _ = fs::remove_dir(&self.directory);
        }
    }
}

fn write_new(path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(contents)?;
    file.sync_all()
}

fn unique_name() -> io::Result<String> {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH);
    let nanos = elapsed.map_err(io::Error::other)?.as_nanos();
    Ok(format!("neovim-editor-{}-{nanos}", std::process::id()))
}
