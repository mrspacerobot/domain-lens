//! A small repository for tests that need their own history.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use domain_lens::git::{Entry, Git, Inventory, inventory};
use domain_lens::model::review::CommitId;

use super::{TempDir, git, init, runner};

/// A repository whose base is `HEAD` after the given files were committed.
pub struct Repo {
    pub temp: TempDir,
    pub dir: PathBuf,
}

impl Repo {
    pub fn new(files: &[(&str, &str)]) -> Self {
        let temp = TempDir::new();
        let dir = temp.path().join("repo");
        init(&dir);
        let repo = Self { temp, dir };
        repo.commit(files);
        repo
    }

    pub fn commit(&self, files: &[(&str, &str)]) {
        for (name, content) in files {
            self.write(name, content.as_bytes());
        }
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "--message", "files"]);
    }

    /// Commits what is staged, without adding anything.
    pub fn commit_index(&self, message: &str) {
        self.git(&["commit", "--quiet", "--message", message]);
    }

    pub fn git(&self, arguments: &[&str]) -> String {
        git(&self.dir, arguments)
    }

    pub fn head(&self) -> CommitId {
        CommitId::new(self.git(&["rev-parse", "HEAD"])).unwrap()
    }

    pub fn write(&self, name: &str, content: &[u8]) {
        let path = self.dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// Changes a file's timestamp, so that Git has to look at its content.
    pub fn touch(&self, name: &str) {
        let file = fs::File::options()
            .append(true)
            .open(self.dir.join(name))
            .unwrap();
        file.set_modified(std::time::SystemTime::UNIX_EPOCH)
            .unwrap();
    }

    pub fn list_with(&self, git: &Git, base: &CommitId) -> Inventory {
        inventory(git, &self.dir, base, &self.head()).unwrap()
    }

    /// Changes since `HEAD`.
    pub fn list(&self) -> Inventory {
        self.list_with(&runner(&self.dir), &self.head())
    }
}

pub fn path(entry: &Entry) -> &str {
    let path = entry.state().path().unwrap();
    path.portable().unwrap().as_str()
}

pub fn only(inventory: &Inventory) -> &Entry {
    let paths: Vec<_> = inventory.entries.iter().map(path).collect();
    assert_eq!(inventory.entries.len(), 1, "{paths:?}");
    &inventory.entries[0]
}

/// Permissions do not stop root, which would make these tests prove nothing.
pub fn make_unreadable(path: &Path) {
    fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
    assert!(fs::read(path).is_err(), "run the tests as an ordinary user");
}
