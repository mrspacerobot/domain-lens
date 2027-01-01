//! Reads what is on disk for every path that may have changed.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;

use super::content;
use super::disk::{Kind, absolute, probe};
use super::draft::{IndexReading, Reading, unreadable};
use super::error::InventoryError;
use super::listing::Listing;
use super::records::{self, Stored};
use super::staging;
use crate::git::{Git, GitOutput};
use crate::model::review::{ContentKind, FileMode};

/// Appended to a submodule's commit when its own files have changes, as Git
/// does in its comparisons.
const DIRTY_SUFFIX: &str = "-dirty";

const UNCHECKED_SUBMODULE: &str = "local changes were not checked: the index no longer \
                                   has this submodule; add it again to compare it";

/// A file or symlink that Git still has to identify.
struct Unrecorded {
    path: Vec<u8>,
    content: ContentKind,
}

struct Scan<'a> {
    git: &'a Git,
    listing: &'a Listing,
    found: BTreeMap<Vec<u8>, Reading>,
    unrecorded: Vec<Unrecorded>,
}

/// The commit checked out in the repository at the runner's directory.
fn checked_out(git: &Git) -> Result<Result<String, String>, InventoryError> {
    let output = git.run(&["rev-parse", "--show-prefix", "HEAD"])?;
    if !output.status.success() {
        return Ok(Err(cannot_read(&output)));
    }
    // An empty first line is an empty prefix. Anything else means Git passed
    // over a broken `.git` and found the repository around it.
    let Some(rest) = output.stdout.strip_prefix(b"\n") else {
        return Ok(Err(
            "cannot read the repository: its .git is not valid".to_owned()
        ));
    };
    // Without a commit, Git prints `HEAD` back where a file has that name.
    let commit = records::object_id(rest.strip_suffix(b"\n").unwrap_or(rest));
    Ok(commit.ok_or_else(|| "cannot read the repository: it has no commit".to_owned()))
}

fn has_local_changes(git: &Git) -> Result<Result<bool, String>, InventoryError> {
    let arguments = [
        "status",
        "--porcelain",
        "-z",
        "--untracked-files=normal",
        "--ignore-submodules=none",
    ];
    let output = git.run(&arguments)?;
    if !output.status.success() {
        return Ok(Err(cannot_read(&output)));
    }
    Ok(Ok(!output.stdout.is_empty()))
}

fn cannot_read(output: &GitOutput) -> String {
    format!("cannot read the repository: {}", output.stderr_text())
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
        let listed = self.listing.index.contains_key(&path)
            || self.listing.intent_to_add.contains(&path)
            || self.listing.untracked.contains(&path);
        // A former submodule may still have a checkout even if Git ignores its
        // path. Other files absent from the current Git listing are out of scope.
        if !listed && !self.committed_submodule(&path) {
            return Ok(());
        }
        let reading = match probe(self.git.dir(), &path) {
            Ok(Kind::File) if listed => return self.visit_file(path),
            Ok(Kind::Symlink) if listed => return self.visit_symlink(path),
            Ok(Kind::Repository) => Some(self.repository(&path)?),
            // A submodule that was never checked out is an ordinary directory.
            Ok(Kind::Directory) if self.submodule_entry(&path).is_some() => {
                let entry = self.submodule_entry(&path).cloned();
                entry.map(Reading::Blob)
            }
            // Git does not check out a skip-worktree file; that is no deletion.
            Ok(Kind::Absent) if self.listing.skip_worktree.contains(&path) => {
                self.as_indexed(&path)
            }
            Ok(_) => None,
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
    fn identify(&mut self, path: Vec<u8>, content: ContentKind) {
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
        // Submodules are left out of that comparison, so it says nothing here.
        self.indexed(path)
            .filter(|stored| stored.mode != FileMode::Submodule)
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

    /// The submodule the index registers here. In a conflict ours stands for
    /// it, or theirs where ours is something else.
    fn submodule_entry(&self, path: &[u8]) -> Option<&Stored> {
        let readings = match self.listing.index.get(path)? {
            IndexReading::Staged(reading) => [Some(reading), None],
            IndexReading::Conflicted([_, ours, theirs]) => [ours.as_ref(), theirs.as_ref()],
        };
        let mut stored = readings.into_iter().flatten().filter_map(Reading::stored);
        stored.find(|stored| stored.mode == FileMode::Submodule)
    }

    /// Whether the base or `HEAD` has a submodule here.
    fn committed_submodule(&self, path: &[u8]) -> bool {
        let committed = [self.listing.base.get(path), self.listing.head.get(path)];
        let mut stored = committed.into_iter().flatten().filter_map(Reading::stored);
        stored.any(|stored| stored.mode == FileMode::Submodule)
    }

    /// A submodule or a repository nested in the worktree is recorded by the
    /// commit it has checked out.
    ///
    /// Only a registered submodule is asked about local changes. `git status`
    /// runs the filter programs a repository's configuration names, so it must
    /// not run in one that merely happens to be in the worktree, such as an
    /// unpacked archive. A submodule the index no longer registers can then
    /// not be compared, since its files may differ from any commit.
    fn repository(&self, path: &[u8]) -> Result<Reading, InventoryError> {
        let registered = self.submodule_entry(path).is_some();
        if !registered && self.committed_submodule(path) {
            return Ok(unreadable(UNCHECKED_SUBMODULE));
        }
        // Git finds the repository itself, so that it checks who owns it.
        let git = self.git.at(absolute(self.git.dir(), path));
        let mut oid = match checked_out(&git)? {
            Ok(oid) => oid,
            Err(reason) => return Ok(unreadable(reason)),
        };
        if registered {
            match has_local_changes(&git)? {
                Ok(true) => oid.push_str(DIRTY_SUFFIX),
                Ok(false) => {}
                Err(reason) => return Ok(unreadable(reason)),
            }
        }
        let mode = FileMode::Submodule;
        Ok(Reading::Disk(
            Stored { oid, mode },
            ContentKind::NotExamined,
        ))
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
