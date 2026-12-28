//! What `git add` would record for working files, asked of Git on a throwaway
//! index outside the repository.
//!
//! `hash-object` will not do: it does not read the index, so it converts line
//! endings that `git add` keeps and misses attributes that only the index has.
//! The index here holds just the entries those two rules need. `--info-only`
//! writes no objects, and the repository's index is never opened.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use super::draft::{IndexReading, Reading, unreadable_reason};
use super::error::InventoryError;
use super::listing::Listing;
use super::private_dir::PrivateDir;
use super::records::{self, Stored};
use crate::git::context::os_string;
use crate::git::{Git, GitOutput};
use crate::model::NonBlankText;
use crate::model::review::FileMode;

/// The ID and mode, or why the file could not be read.
pub(super) type Recorded = Result<Stored, NonBlankText>;

/// Keeps writing the throwaway index from writing anything into the repository:
/// a shared index, tree objects for a sparse index, or whatever a hook does.
const SETTINGS: [(&str, &str); 3] = [
    ("core.splitIndex", "false"),
    ("index.sparse", "false"),
    ("core.hooksPath", "/dev/null"),
];

struct Scratch {
    /// The entries to start every attempt from.
    seed: PathBuf,
    index: PathBuf,
    git: Git,
    _dir: PrivateDir,
}

/// One result for each of the paths.
pub(super) fn record(
    git: &Git,
    listing: &Listing,
    paths: &[&[u8]],
) -> Result<BTreeMap<Vec<u8>, Recorded>, InventoryError> {
    let mut results = BTreeMap::new();
    if !paths.is_empty() {
        let scratch = Scratch::new(git, listing, paths)?;
        scratch.record(paths, &mut results)?;
    }
    Ok(results)
}

impl Scratch {
    fn new(git: &Git, listing: &Listing, paths: &[&[u8]]) -> Result<Self, InventoryError> {
        let dir = PrivateDir::new().map_err(InventoryError::Scratch)?;
        let seed = dir.path().join("seed");
        let index = dir.path().join("index");
        let git = configured(git)?;
        let entries = seed_entries(listing, paths);
        let arguments = ["update-index", "-z", "--index-info"];
        git.clone()
            .env("GIT_INDEX_FILE", &seed)
            .run_with_input(&arguments, &entries)?
            .into_success()?;
        Ok(Self {
            git: git.env("GIT_INDEX_FILE", &index),
            seed,
            index,
            _dir: dir,
        })
    }

    /// One file that fails stops the whole command, so a failed group is split
    /// until the file is found.
    fn record(
        &self,
        paths: &[&[u8]],
        results: &mut BTreeMap<Vec<u8>, Recorded>,
    ) -> Result<(), InventoryError> {
        match self.attempt(paths)? {
            Ok(mut recorded) => {
                let found = paths.iter().filter_map(|path| recorded.remove_entry(*path));
                results.extend(found.map(|(path, stored)| (path, Ok(stored))));
            }
            Err(message) if paths.len() == 1 => {
                results.insert(paths[0].to_vec(), Err(unreadable_reason(message)));
            }
            Err(_) => {
                let (first, second) = paths.split_at(paths.len() / 2);
                self.record(first, results)?;
                self.record(second, results)?;
            }
        }
        Ok(())
    }

    /// The new index entries, or Git's message when a file failed.
    fn attempt(
        &self,
        paths: &[&[u8]],
    ) -> Result<Result<BTreeMap<Vec<u8>, Stored>, String>, InventoryError> {
        self.reset().map_err(InventoryError::Scratch)?;
        let input: Vec<u8> = paths.iter().flat_map(|path| terminated(path)).collect();
        let arguments = [
            "update-index",
            "--add",
            "--replace",
            "--info-only",
            "-z",
            "--stdin",
        ];
        let output = self.git.run_with_input(&arguments, &input)?;
        if failed(&output) {
            return Ok(Err(output.stderr_text()));
        }
        let arguments = ["ls-files", "-v", "--stage", "-z"];
        let listing = self.git.run(&arguments)?.into_success()?;
        let entries = records::index(&listing.stdout)?.into_iter();
        let merged = entries.filter(|record| record.stage == 0);
        Ok(Ok(merged.map(|r| (r.path, r.stored)).collect()))
    }

    fn reset(&self) -> std::io::Result<()> {
        match fs::copy(&self.seed, &self.index) {
            Ok(_) => Ok(()),
            // No entry to seed leaves no file, which Git reads as empty.
            Err(error) if error.kind() == ErrorKind::NotFound => {
                match fs::remove_file(&self.index) {
                    Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
                    _ => Ok(()),
                }
            }
            Err(error) => Err(error),
        }
    }
}

/// A filter or encoding that fails often leaves a zero status, with the content
/// unconverted and only a message.
fn failed(output: &GitOutput) -> bool {
    let messages = output.stderr_text();
    let reports_failure = messages
        .lines()
        .any(|line| line.starts_with("error:") || line.starts_with("fatal:"));
    !output.status.success() || reports_failure
}

/// A runner with [`SETTINGS`] and every filter required, since Git says nothing
/// at all when a filter that is not required refuses a file.
fn configured(git: &Git) -> Result<Git, InventoryError> {
    let mut settings: Vec<(OsString, &str)> = SETTINGS
        .iter()
        .map(|(key, value)| (OsString::from(key), *value))
        .collect();
    let required = filter_names(git)?.into_iter().map(|name| {
        let key = [b"filter.", name.as_slice(), b".required"].concat();
        (os_string(&key), "true")
    });
    settings.extend(required);
    let mut git = git
        .clone()
        .env("GIT_CONFIG_COUNT", settings.len().to_string());
    for (number, (key, value)) in settings.into_iter().enumerate() {
        git = git
            .env(format!("GIT_CONFIG_KEY_{number}"), key)
            .env(format!("GIT_CONFIG_VALUE_{number}"), value);
    }
    Ok(git)
}

/// Filters that convert files on their way into Git.
fn filter_names(git: &Git) -> Result<BTreeSet<Vec<u8>>, InventoryError> {
    let pattern = r"^filter\..*\.(clean|process)$";
    let arguments = ["config", "-z", "--name-only", "--get-regexp", pattern];
    let output = git.run(&arguments)?;
    if output.status.code() == Some(1) {
        return Ok(BTreeSet::new());
    }
    let output = output.into_success()?;
    let keys = records::fields("configuration", &output.stdout)?.into_iter();
    Ok(keys.filter_map(filter_name).collect())
}

/// The `name` in `filter.name.clean`.
fn filter_name(key: &[u8]) -> Option<Vec<u8>> {
    let rest = key.strip_prefix(b"filter.")?;
    let end = rest.iter().rposition(|byte| *byte == b'.')?;
    Some(rest[..end].to_vec())
}

/// The index entries of the paths, and of every `.gitattributes`, in the format
/// of `update-index --index-info`.
fn seed_entries(listing: &Listing, paths: &[&[u8]]) -> Vec<u8> {
    let wanted: BTreeSet<&[u8]> = paths.iter().copied().collect();
    let needed = listing.index.iter().filter(|(path, _)| {
        let name = path.rsplit(|byte| *byte == b'/').next();
        wanted.contains(path.as_slice()) || name == Some(b".gitattributes")
    });
    let mut input = Vec::new();
    for (path, entry) in needed {
        match entry {
            IndexReading::Staged(reading) => input.extend(seed_entry(path, reading, 0)),
            IndexReading::Conflicted(sides) => {
                for (side, stage) in sides.iter().zip(1..) {
                    input.extend(side.iter().flat_map(|r| seed_entry(path, r, stage)));
                }
            }
        }
    }
    input
}

/// Empty for a reading without an ID.
fn seed_entry(path: &[u8], reading: &Reading, stage: u8) -> Vec<u8> {
    let Some(stored) = reading.stored() else {
        return Vec::new();
    };
    let mode = match stored.mode {
        FileMode::Regular => "100644",
        FileMode::Executable => "100755",
        FileMode::Symlink => "120000",
        FileMode::Submodule => "160000",
    };
    let details = format!("{mode} {} {stage}\t", stored.oid);
    [details.as_bytes(), &terminated(path)].concat()
}

fn terminated(path: &[u8]) -> Vec<u8> {
    [path, b"\0"].concat()
}
