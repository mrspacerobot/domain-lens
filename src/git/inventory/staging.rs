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
use std::path::{Path, PathBuf};

use super::draft::{IndexReading, Reading, unreadable_reason};
use super::error::InventoryError;
use super::listing::Listing;
use super::private_dir::PrivateDir;
use super::records::{self, Stored};
use crate::git::context::os_string;
use crate::git::{Git, GitOutput};
use crate::model::NonBlankText;
use crate::model::review::FileMode;

const SHA1_EMPTY_BLOB: &str = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";
const SHA256_EMPTY_BLOB: &str = "473a0f4c3be8a93681a267e3b1e9a7dcda1185436fe141f7749120a303721813";

/// The ID and mode, or why the file could not be read.
pub(super) type Recorded = Result<Stored, NonBlankText>;

/// The first keeps `--add` from skipping a changed file: it would mark every
/// seeded entry as assume-unchanged. The others keep writing the throwaway index
/// from writing anything into the repository: a shared index, tree objects for a
/// sparse index, or whatever a hook does.
const SETTINGS: [(&str, &str); 4] = [
    ("core.ignoreStat", "false"),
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
        let dir = private_dir_outside(git.dir())?;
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

/// Inside the worktree the temporary files would be untracked files.
fn private_dir_outside(worktree: &Path) -> Result<PrivateDir, InventoryError> {
    let dir = PrivateDir::new().map_err(InventoryError::Scratch)?;
    if dir.is_inside(worktree).map_err(InventoryError::Scratch)? {
        return Err(InventoryError::ScratchInWorktree(worktree.to_owned()));
    }
    Ok(dir)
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

/// A runner with [`SETTINGS`] and every filter that would run required, since
/// Git says nothing at all when a filter that is not required refuses a file.
fn configured(git: &Git) -> Result<Git, InventoryError> {
    let mut settings: Vec<(OsString, &str)> = SETTINGS
        .iter()
        .map(|(key, value)| (OsString::from(key), *value))
        .collect();
    let required = active_filters(git)?.into_iter().map(|name| {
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

/// The commands a filter has for converting files on their way into Git.
#[derive(Default)]
struct FilterCommands {
    clean: Vec<u8>,
    process: Option<Vec<u8>>,
}

impl FilterCommands {
    /// Git uses `process` instead of `clean` once it is set, even to nothing,
    /// and runs no empty command.
    fn runs_one(&self) -> bool {
        let command = self.process.as_ref().unwrap_or(&self.clean);
        !command.is_empty()
    }
}

/// The names of the filters that run a command. Requiring one that is turned off
/// with an empty command would fail every file it covers.
fn active_filters(git: &Git) -> Result<Vec<Vec<u8>>, InventoryError> {
    let pattern = r"^filter\..*\.(clean|process)$";
    let output = git.run(&["config", "-z", "--get-regexp", pattern])?;
    if output.status.code() == Some(1) {
        return Ok(Vec::new());
    }
    let output = output.into_success()?;
    let mut filters: BTreeMap<Vec<u8>, FilterCommands> = BTreeMap::new();
    // In configuration order, so that the last value of a key wins.
    for setting in records::fields("configuration", &output.stdout)? {
        record_command(&mut filters, setting);
    }
    let active = filters
        .into_iter()
        .filter(|(_, commands)| commands.runs_one());
    Ok(active.map(|(name, _)| name).collect())
}

/// Takes one `filter.name.key` and its value, separated by a newline.
fn record_command(filters: &mut BTreeMap<Vec<u8>, FilterCommands>, setting: &[u8]) {
    let mut parts = setting.splitn(2, |byte| *byte == b'\n');
    let key = parts.next().unwrap_or_default();
    let value = parts.next().unwrap_or_default().to_vec();
    let Some(rest) = key.strip_prefix(b"filter.") else {
        return;
    };
    let Some(dot) = rest.iter().rposition(|byte| *byte == b'.') else {
        return;
    };
    let commands = filters.entry(rest[..dot].to_vec()).or_default();
    match &rest[dot + 1..] {
        b"process" => commands.process = Some(value),
        _ => commands.clean = value,
    }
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
            IndexReading::Staged(reading) => {
                let stored = reading.stored();
                input.extend(
                    stored
                        .map(|stored| seed_entry(path, stored))
                        .unwrap_or_default(),
                );
            }
            IndexReading::Conflicted(sides) => input.extend(seed_conflict(path, sides)),
        }
    }
    input
}

/// One entry that stands for a conflict, since `update-index --add` overlooks
/// unmerged ones. It holds what `git add` takes from them: the mode of ours,
/// else of the ancestor, else of theirs, and for line endings the content of
/// ours only.
fn seed_conflict(path: &[u8], sides: &[Option<Reading>; 3]) -> Vec<u8> {
    let [ancestor, ours, theirs] = sides
        .each_ref()
        .map(|side| side.as_ref().and_then(Reading::stored));
    let Some(mode_from) = ours.or(ancestor).or(theirs) else {
        return Vec::new();
    };
    let oid = match ours {
        Some(ours) => ours.oid.clone(),
        None => empty_blob(&mode_from.oid).to_owned(),
    };
    let mode = mode_from.mode;
    seed_entry(path, &Stored { oid, mode })
}

/// The ID of no content, in the hash of the repository `like` comes from.
fn empty_blob(like: &str) -> &'static str {
    if like.len() == SHA1_EMPTY_BLOB.len() {
        SHA1_EMPTY_BLOB
    } else {
        SHA256_EMPTY_BLOB
    }
}

fn seed_entry(path: &[u8], stored: &Stored) -> Vec<u8> {
    let mode = match stored.mode {
        FileMode::Regular => "100644",
        FileMode::Executable => "100755",
        FileMode::Symlink => "120000",
        FileMode::Submodule => "160000",
    };
    let details = format!("{mode} {}\t", stored.oid);
    [details.as_bytes(), &terminated(path)].concat()
}

fn terminated(path: &[u8]) -> Vec<u8> {
    [path, b"\0"].concat()
}
