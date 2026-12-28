//! Reads what is on disk for every path that may have changed.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;

use super::content::{self, Content};
use super::disk::{Kind, absolute, probe};
use super::draft::{IndexReading, Reading, unreadable};
use super::error::InventoryError;
use super::listing::Listing;
use super::records::Stored;
use super::staging;
use crate::git::Git;
use crate::model::review::FileMode;

/// Appended to a submodule's commit when its own files have changes, as Git
/// does in its comparisons.
const DIRTY_SUFFIX: &str = "-dirty";

/// A file or symlink that Git still has to identify.
struct Unrecorded {
    path: Vec<u8>,
    content: Content,
}

struct Scan<'a> {
    git: &'a Git,
    listing: &'a Listing,
    found: BTreeMap<Vec<u8>, Reading>,
    unrecorded: Vec<Unrecorded>,
}

/// Paths that are absent on disk have no reading in the result.
pub(super) fn read(
    git: &Git,
    listing: &Listing,
) -> Result<BTreeMap<Vec<u8>, Reading>, InventoryError> {
    let mut scan = Scan {
        git,
        listing,
        found: BTreeMap::new(),
        unrecorded: Vec::new(),
    };
    for path in listing.candidates() {
        scan.visit(path)?;
    }
    scan.record_files()?;
    Ok(scan.found)
}

impl Scan<'_> {
    fn visit(&mut self, path: Vec<u8>) -> Result<(), InventoryError> {
        let reading = match probe(self.git.dir(), &path) {
            Ok(Kind::File) => return self.visit_file(path),
            Ok(Kind::Symlink) => return self.visit_symlink(path),
            Ok(Kind::Repository) => Some(self.submodule(&path)?),
            // A submodule that was never checked out is an ordinary directory.
            Ok(Kind::Directory) if self.is_submodule(&path) => self.as_indexed(&path),
            // Git does not check out a skip-worktree file; that is no deletion.
            Ok(Kind::Absent) if self.listing.skip_worktree.contains(&path) => {
                self.as_indexed(&path)
            }
            Ok(Kind::Absent | Kind::Directory) => None,
            Err(error) => Some(unreadable(error.to_string())),
        };
        if let Some(reading) = reading {
            self.found.insert(path, reading);
        }
        Ok(())
    }

    fn visit_file(&mut self, path: Vec<u8>) -> Result<(), InventoryError> {
        match content::of_file(&absolute(self.git.dir(), &path)) {
            Ok(content) => self.identify(path, content),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => {
                self.found.insert(path, unreadable(error.to_string()));
            }
        }
        Ok(())
    }

    /// A symlink's content is its target text.
    fn visit_symlink(&mut self, path: Vec<u8>) -> Result<(), InventoryError> {
        match fs::read_link(absolute(self.git.dir(), &path)) {
            Ok(target) => {
                let content = content::of_bytes(&target.into_os_string().into_encoded_bytes());
                self.identify(path, content);
            }
            Err(error) => {
                self.found.insert(path, unreadable(error.to_string()));
            }
        }
        Ok(())
    }

    /// Takes the index entry where Git says the file matches it, and otherwise
    /// queues the file.
    fn identify(&mut self, path: Vec<u8>, content: Content) {
        match self.trusted(&path) {
            Some(indexed) => {
                let reading = Reading::Disk(indexed.clone(), content);
                self.found.insert(path, reading);
            }
            None => self.unrecorded.push(Unrecorded { path, content }),
        }
    }

    /// The index entry, when Git has already established that the file matches
    /// it. Git does not look at files with either flag.
    fn trusted(&self, path: &[u8]) -> Option<&Stored> {
        let unstaged = self.listing.unstaged.as_ref()?;
        let flagged = self.listing.assume_unchanged.contains(path)
            || self.listing.skip_worktree.contains(path);
        if flagged || unstaged.contains(path) {
            return None;
        }
        self.indexed(path)
    }

    fn indexed(&self, path: &[u8]) -> Option<&Stored> {
        match self.listing.index.get(path)? {
            IndexReading::Staged(Reading::Blob(stored)) => Some(stored),
            _ => None,
        }
    }

    fn as_indexed(&self, path: &[u8]) -> Option<Reading> {
        let stored = self.indexed(path)?.clone();
        Some(Reading::Blob(stored))
    }

    fn is_submodule(&self, path: &[u8]) -> bool {
        self.indexed(path)
            .is_some_and(|stored| stored.mode == FileMode::Submodule)
    }

    /// A submodule or a repository nested in the worktree is recorded by the
    /// commit it has checked out.
    fn submodule(&self, path: &[u8]) -> Result<Reading, InventoryError> {
        let git = self.git.at(absolute(self.git.dir(), path));
        // Naming the directory keeps Git from finding the outer repository.
        let head = git.run(&["--git-dir=.git", "rev-parse", "--verify", "HEAD"])?;
        let status = [
            "--git-dir=.git",
            "--work-tree=.",
            "status",
            "--porcelain",
            "-z",
            "--untracked-files=normal",
            "--ignore-submodules=none",
        ];
        let status = git.run(&status)?;
        for output in [&head, &status] {
            if !output.status.success() {
                let reason = format!("cannot read the repository: {}", output.stderr_text());
                return Ok(unreadable(reason));
            }
        }
        let mut oid = String::from_utf8_lossy(&head.stdout).trim_end().to_owned();
        if !status.stdout.is_empty() {
            oid.push_str(DIRTY_SUFFIX);
        }
        let mode = FileMode::Submodule;
        Ok(Reading::Disk(Stored { oid, mode }, Content::Text))
    }

    fn record_files(&mut self) -> Result<(), InventoryError> {
        let files = std::mem::take(&mut self.unrecorded);
        let paths: Vec<&[u8]> = files.iter().map(|file| file.path.as_slice()).collect();
        let mut recorded = staging::record(self.git, self.listing, &paths)?;
        for file in files {
            let reading = match recorded.remove(&file.path) {
                Some(Ok(stored)) => Reading::Disk(stored, file.content),
                Some(Err(reason)) => Reading::Unreadable(reason),
                None => unreadable("Git did not record the file"),
            };
            self.found.insert(file.path, reading);
        }
        Ok(())
    }
}
