//! Reads what is on disk for every path that may have changed.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;

use super::content::{self, Content};
use super::disk::{Kind, absolute, probe};
use super::draft::{IndexReading, Reading, unreadable};
use super::error::InventoryError;
use super::hashing;
use super::listing::Listing;
use super::records::Stored;
use crate::git::{Git, GitError};
use crate::model::review::FileMode;

/// Appended to a submodule's commit when its own files have changes, as Git
/// does in its comparisons.
const DIRTY_SUFFIX: &str = "-dirty";

/// A regular file whose ID still has to be computed.
struct Unhashed {
    path: Vec<u8>,
    mode: FileMode,
    content: Content,
}

struct Scan<'a> {
    git: &'a Git,
    listing: &'a Listing,
    settings: Settings,
    found: BTreeMap<Vec<u8>, Reading>,
    unhashed: Vec<Unhashed>,
}

/// Whether this filesystem's executable bits and symlinks can be believed.
struct Settings {
    file_mode: bool,
    symlinks: bool,
}

/// Paths that are absent on disk have no reading in the result.
pub(super) fn read(
    git: &Git,
    listing: &Listing,
) -> Result<BTreeMap<Vec<u8>, Reading>, InventoryError> {
    let mut scan = Scan {
        git,
        listing,
        settings: Settings::read(git)?,
        found: BTreeMap::new(),
        unhashed: Vec::new(),
    };
    for path in listing.candidates() {
        scan.visit(path)?;
    }
    scan.hash_files()?;
    Ok(scan.found)
}

impl Scan<'_> {
    fn visit(&mut self, path: Vec<u8>) -> Result<(), InventoryError> {
        let reading = match probe(self.git.dir(), &path) {
            Ok(Kind::File(mode)) => return self.visit_file(path, mode),
            Ok(Kind::Symlink) => Some(self.symlink(&path)?),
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

    fn visit_file(&mut self, path: Vec<u8>, mode: FileMode) -> Result<(), InventoryError> {
        let content = match content::of_file(&absolute(self.git.dir(), &path)) {
            Ok(content) => content,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) => {
                self.found.insert(path, unreadable(error.to_string()));
                return Ok(());
            }
        };
        let mode = self.believed_mode(&path, mode);
        match self.trusted(&path) {
            Some(indexed) => {
                let oid = indexed.oid.clone();
                let reading = Reading::Disk(Stored { oid, mode }, content);
                self.found.insert(path, reading);
            }
            None => self.unhashed.push(Unhashed {
                path,
                mode,
                content,
            }),
        }
        Ok(())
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

    /// Every version of this path that Git stores.
    fn stored_versions(&self, path: &[u8]) -> impl Iterator<Item = &Stored> {
        let (indexed, sides) = match self.listing.index.get(path) {
            Some(IndexReading::Staged(reading)) => (Some(reading), None),
            Some(IndexReading::Conflicted(sides)) => (None, Some(sides)),
            None => (None, None),
        };
        let committed = [self.listing.head.get(path), self.listing.base.get(path)];
        indexed
            .into_iter()
            .chain(sides.into_iter().flatten().flatten())
            .chain(committed.into_iter().flatten())
            .filter_map(Reading::stored)
    }

    /// The mode to record for a regular file: what is on disk, unless this
    /// repository says that its filesystem cannot express it.
    fn believed_mode(&self, path: &[u8], on_disk: FileMode) -> FileMode {
        let known = self.stored_versions(path).next().map(|stored| stored.mode);
        if known == Some(FileMode::Symlink) && !self.settings.symlinks {
            return FileMode::Symlink;
        }
        if self.settings.file_mode {
            return on_disk;
        }
        match known {
            Some(FileMode::Executable) => FileMode::Executable,
            _ => FileMode::Regular,
        }
    }

    fn is_submodule(&self, path: &[u8]) -> bool {
        self.indexed(path)
            .is_some_and(|stored| stored.mode == FileMode::Submodule)
    }

    /// A symlink's content is its target text, which `hash-object` would follow.
    fn symlink(&self, path: &[u8]) -> Result<Reading, InventoryError> {
        let target = match fs::read_link(absolute(self.git.dir(), path)) {
            Ok(target) => target.into_os_string().into_encoded_bytes(),
            Err(error) => return Ok(unreadable(error.to_string())),
        };
        let oid = match self.trusted(path) {
            Some(indexed) => indexed.oid.clone(),
            None => hashing::bytes(self.git, &target)?,
        };
        let mode = FileMode::Symlink;
        Ok(Reading::Disk(
            Stored { oid, mode },
            content::of_bytes(&target),
        ))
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

    /// Hashes the remaining files with Git's conversions. A result that matches
    /// nothing stored is checked again without them, because `hash-object` does
    /// not look at the index: it would convert line endings that `git add` keeps.
    fn hash_files(&mut self) -> Result<(), InventoryError> {
        let files = std::mem::take(&mut self.unhashed);
        let paths: Vec<&[u8]> = files.iter().map(|file| file.path.as_slice()).collect();
        let converted = hashing::files(self.git, &paths, hashing::Conversion::Git)?;
        let mut unmatched = Vec::new();
        for (file, result) in files.into_iter().zip(converted) {
            match result {
                Ok(oid) if self.is_stored(&file.path, &oid) => self.record(file, oid),
                Ok(oid) => unmatched.push((file, oid)),
                Err(reason) => {
                    self.found.insert(file.path, Reading::Unreadable(reason));
                }
            }
        }
        self.match_unconverted(unmatched)
    }

    fn match_unconverted(&mut self, files: Vec<(Unhashed, String)>) -> Result<(), InventoryError> {
        let paths: Vec<&[u8]> = files.iter().map(|(file, _)| file.path.as_slice()).collect();
        let raw = hashing::files(self.git, &paths, hashing::Conversion::None)?;
        for ((file, converted), raw) in files.into_iter().zip(raw) {
            let oid = match raw {
                Ok(raw) if self.is_stored(&file.path, &raw) => raw,
                _ => converted,
            };
            self.record(file, oid);
        }
        Ok(())
    }

    fn is_stored(&self, path: &[u8], oid: &str) -> bool {
        self.stored_versions(path).any(|stored| stored.oid == oid)
    }

    fn record(&mut self, file: Unhashed, oid: String) {
        let mode = file.mode;
        let reading = Reading::Disk(Stored { oid, mode }, file.content);
        self.found.insert(file.path, reading);
    }
}

impl Settings {
    fn read(git: &Git) -> Result<Self, GitError> {
        Ok(Self {
            file_mode: enabled(git, "core.fileMode")?,
            symlinks: enabled(git, "core.symlinks")?,
        })
    }
}

/// A boolean setting that Git takes as true when it is not set.
fn enabled(git: &Git, name: &str) -> Result<bool, GitError> {
    let output = git.run(&["config", "--type=bool", "--get", name])?;
    match output.status.code() {
        Some(0) => Ok(output.stdout.starts_with(b"true")),
        Some(1) => Ok(true),
        _ => Err(output.into_error()),
    }
}
