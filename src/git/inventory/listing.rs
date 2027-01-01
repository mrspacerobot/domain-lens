//! Asks Git what the commits and the index hold and which paths differ.

use std::collections::{BTreeMap, BTreeSet};

use super::draft::{IndexReading, Reading};
use super::error::InventoryError;
use super::records::{self, IndexRecord, StatusRecord};
use crate::git::{DiffCommand, Git, GitOutput};
use crate::model::review::{CommitId, FileMode};

/// Passed explicitly so that configuration cannot change which renames are
/// found. The values are Git's own defaults: half the content must be kept,
/// and at most this many candidates are compared by content.
const RENAME_OPTIONS: [&str; 4] = ["-M50%", "-l7000", "--name-status", "-z"];
const NAMES_ONLY: [&str; 3] = ["--no-renames", "--name-status", "-z"];
/// Comparisons with the working tree must not look inside submodules: Git runs
/// `status` there without checking who owns them. Every registered one is
/// inspected separately.
const NOT_INTO_SUBMODULES: &str = "--ignore-submodules=all";
/// Without this, `git add --intent-to-add` reads as a staged empty file.
const INTENT_IS_INVISIBLE: &str = "--ita-invisible-in-index";

pub(super) type Paths = BTreeSet<Vec<u8>>;
/// Old path to new path.
pub(super) type Renames = BTreeMap<Vec<u8>, Vec<u8>>;

/// The renames of each step: from the base to `HEAD`, from `HEAD` to the index
/// and from the index to the working tree.
#[derive(Debug, Default)]
pub(super) struct RenameSets {
    pub head: Renames,
    pub index: Renames,
    pub worktree: Renames,
}

#[derive(Debug, Default)]
pub(super) struct Listing {
    pub base: BTreeMap<Vec<u8>, Reading>,
    pub head: BTreeMap<Vec<u8>, Reading>,
    /// Intent-to-add entries are left out: nothing of them is staged.
    pub index: BTreeMap<Vec<u8>, IndexReading>,
    pub assume_unchanged: Paths,
    pub skip_worktree: Paths,
    pub intent_to_add: Paths,
    /// Paths whose working file Git reports as differing from the index.
    /// `None` when Git could not tell, so every file has to be read.
    pub unstaged: Option<Paths>,
    pub untracked: Paths,
    pub renames: RenameSets,
    pub warnings: Vec<String>,
}

pub(super) fn collect(
    git: &Git,
    base: &CommitId,
    head: &CommitId,
) -> Result<Listing, InventoryError> {
    let mut listing = Listing {
        base: tree(git, base)?,
        head: tree(git, head)?,
        ..Listing::default()
    };
    read_index(git, &mut listing)?;
    find_intent_to_add(git, head, &mut listing)?;
    listing.unstaged = unstaged(git)?;
    listing.untracked = untracked(git, &mut listing.warnings)?;
    find_renames(git, base, head, &mut listing)?;
    Ok(listing)
}

impl Listing {
    /// Paths that may differ somewhere. Every other path is the same in all four
    /// representations.
    pub fn candidates(&self) -> Paths {
        let mut paths = self.committed_or_staged_differences();
        paths.extend(self.untracked.iter().cloned());
        paths.extend(self.assume_unchanged.iter().cloned());
        paths.extend(self.skip_worktree.iter().cloned());
        paths.extend(self.intent_to_add.iter().cloned());
        paths.extend(self.submodules());
        match &self.unstaged {
            Some(unstaged) => paths.extend(unstaged.iter().cloned()),
            None => paths.extend(self.index.keys().cloned()),
        }
        paths
    }

    /// Always inspected: the comparisons with the working tree skip them.
    fn submodules(&self) -> impl Iterator<Item = Vec<u8>> {
        let is_submodule = |reading: &Reading| {
            let mode = reading.stored().map(|stored| stored.mode);
            mode == Some(FileMode::Submodule)
        };
        let entries = self.index.iter();
        entries
            .filter(move |(_, entry)| match entry {
                IndexReading::Staged(reading) => is_submodule(reading),
                IndexReading::Conflicted(sides) => sides.iter().flatten().any(is_submodule),
            })
            .map(|(path, _)| path.clone())
    }

    fn committed_or_staged_differences(&self) -> Paths {
        let every = self.base.keys().chain(self.head.keys());
        every
            .chain(self.index.keys())
            .filter(|path| !self.is_same_in_base_head_and_index(path))
            .cloned()
            .collect()
    }

    fn is_same_in_base_head_and_index(&self, path: &[u8]) -> bool {
        let index = match self.index.get(path) {
            Some(IndexReading::Staged(reading)) => Some(reading),
            Some(IndexReading::Conflicted(_)) => return false,
            None => None,
        };
        self.base.get(path) == self.head.get(path) && self.head.get(path) == index
    }
}

fn tree(git: &Git, commit: &CommitId) -> Result<BTreeMap<Vec<u8>, Reading>, InventoryError> {
    let arguments = ["ls-tree", "-r", "-z", "--full-tree", commit.as_str()];
    let output = git.run(&arguments)?.into_success()?;
    let records = records::tree(&output.stdout)?.into_iter();
    Ok(records
        .map(|record| (record.path, Reading::Blob(record.stored)))
        .collect())
}

fn read_index(git: &Git, listing: &mut Listing) -> Result<(), InventoryError> {
    let arguments = ["ls-files", "-v", "--stage", "-z"];
    let output = git.run(&arguments)?.into_success()?;
    for record in records::index(&output.stdout)? {
        if record.assume_unchanged {
            listing.assume_unchanged.insert(record.path.clone());
        }
        if record.skip_worktree {
            listing.skip_worktree.insert(record.path.clone());
        }
        add_to_index(&mut listing.index, record)?;
    }
    Ok(())
}

fn add_to_index(
    index: &mut BTreeMap<Vec<u8>, IndexReading>,
    record: IndexRecord,
) -> Result<(), InventoryError> {
    let reading = Reading::Blob(record.stored);
    if record.stage == 0 {
        index.insert(record.path, IndexReading::Staged(reading));
        return Ok(());
    }
    let entry = index
        .entry(record.path)
        .or_insert_with(|| IndexReading::Conflicted(Default::default()));
    match entry {
        IndexReading::Conflicted(sides) if record.stage <= 3 => {
            sides[usize::from(record.stage) - 1] = Some(reading);
            Ok(())
        }
        _ => Err(InventoryError::malformed("index listing", &[record.stage])),
    }
}

/// An intent-to-add entry is in the index listing, but a comparison that ignores
/// intent shows it as not being there.
fn find_intent_to_add(
    git: &Git,
    head: &CommitId,
    listing: &mut Listing,
) -> Result<(), InventoryError> {
    let options = [
        "--cached",
        INTENT_IS_INVISIBLE,
        "--no-renames",
        "--name-status",
        "-z",
    ];
    let arguments = [&options[..], &[head.as_str(), "--"]].concat();
    let output = git
        .run_diff(DiffCommand::DiffIndex, &arguments)?
        .into_success()?;
    let changes: BTreeMap<_, _> = records::statuses(&output.stdout)?
        .into_iter()
        .map(|record| (record.path, record.status))
        .collect();
    let is_intent = |path: &Vec<u8>| match changes.get(path) {
        Some(status) => *status == b'D',
        None => !listing.head.contains_key(path),
    };
    let staged = listing.index.iter();
    listing.intent_to_add = staged
        .filter(|(_, entry)| matches!(entry, IndexReading::Staged(_)))
        .filter(|(path, _)| is_intent(path))
        .map(|(path, _)| path.clone())
        .collect();
    for path in &listing.intent_to_add {
        listing.index.remove(path);
    }
    Ok(())
}

/// `diff-files` also names unchanged files whose timestamps differ; reading
/// them settles it. The porcelain `diff` would rewrite the index instead.
///
/// It gives up on the first file it cannot convert, and leaves out one it cannot
/// reach, such as below an unreadable directory, with only a message. Both give
/// `None`.
fn unstaged(git: &Git) -> Result<Option<Paths>, InventoryError> {
    let arguments = [&NAMES_ONLY[..], &[NOT_INTO_SUBMODULES]].concat();
    let output = git.run_diff(DiffCommand::DiffFiles, &arguments)?;
    if !output.status.success() || has_errors(&output) {
        return Ok(None);
    }
    let records = records::statuses(&output.stdout)?.into_iter();
    Ok(Some(records.map(|record| record.path).collect()))
}

fn has_errors(output: &GitOutput) -> bool {
    let messages = output.stderr_text();
    messages.lines().any(|line| !line.starts_with("warning:"))
}

/// A repository inside the worktree is listed as `dir/`.
fn untracked(git: &Git, warnings: &mut Vec<String>) -> Result<Paths, InventoryError> {
    let arguments = ["ls-files", "--others", "--exclude-standard", "-z"];
    let output = git.run(&arguments)?.into_success()?;
    // Git skips a directory it cannot open and only says so.
    let messages = output.stderr_text();
    let skipped = messages
        .lines()
        .map(|line| format!("untracked files may be missing: {line}"));
    warnings.extend(skipped);
    let paths = records::fields("untracked listing", &output.stdout)?.into_iter();
    Ok(paths
        .map(|path| path.strip_suffix(b"/").unwrap_or(path).to_vec())
        .collect())
}

fn find_renames(
    git: &Git,
    base: &CommitId,
    head: &CommitId,
    listing: &mut Listing,
) -> Result<(), InventoryError> {
    let (base, head) = (base.as_str(), head.as_str());
    let warnings = &mut listing.warnings;
    let committed = compare(git, DiffCommand::DiffTree, &["-r"], &[base, head])?;
    listing.renames.head = renames(committed, "HEAD", warnings)?;

    let cached = ["--cached", INTENT_IS_INVISIBLE];
    let staged = compare(git, DiffCommand::DiffIndex, &cached, &[head])?;
    listing.renames.index = renames(staged, "the index", warnings)?;

    // Only an intent-to-add file is new in this comparison, so without one
    // there is nothing to pair, and no filter need run.
    if !listing.intent_to_add.is_empty() {
        let options = [INTENT_IS_INVISIBLE, NOT_INTO_SUBMODULES];
        let unstaged = compare(git, DiffCommand::DiffFiles, &options, &[])?;
        listing.renames.worktree = renames(unstaged, "the working tree", warnings)?;
    }
    Ok(())
}

fn compare(
    git: &Git,
    command: DiffCommand,
    options: &[&str],
    revisions: &[&str],
) -> Result<GitOutput, InventoryError> {
    let arguments = [options, &RENAME_OPTIONS, revisions, &["--"]].concat();
    Ok(git.run_diff(command, &arguments)?)
}

/// Rename detection reads content, which can fail: a filter breaks or an object
/// is missing. The paths are listed regardless, so that only costs the pairing.
fn renames(
    output: GitOutput,
    place: &str,
    warnings: &mut Vec<String>,
) -> Result<Renames, InventoryError> {
    if !output.status.success() || has_errors(&output) {
        warnings.push(format!(
            "renames in {place} could not be detected: {}",
            output.stderr_text()
        ));
        return Ok(Renames::new());
    }
    // Git skips the content comparison above its limit and only warns.
    let skipped = "some renames may be listed as a deletion and an addition: \
                   there are too many files to compare";
    let warned = output
        .stderr_text()
        .contains("rename detection was skipped");
    if warned && !warnings.iter().any(|warning| warning == skipped) {
        warnings.push(skipped.to_owned());
    }
    let records = records::statuses(&output.stdout)?.into_iter();
    Ok(records.filter_map(rename).collect())
}

fn rename(record: StatusRecord) -> Option<(Vec<u8>, Vec<u8>)> {
    Some((record.path, record.renamed_to?))
}
