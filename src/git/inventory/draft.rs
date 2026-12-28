//! Lines up the representations of each file, following renames.

use std::collections::{BTreeMap, BTreeSet};

use super::listing::{Listing, Paths, RenameSets, Renames};
use super::records::Stored;
use crate::model::NonBlankText;
use crate::model::review::ContentKind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Reading {
    /// Stored in Git. Its content has not been examined yet.
    Blob(Stored),
    /// Read from the working tree.
    Disk(Stored, ContentKind),
    Unreadable(NonBlankText),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum IndexReading {
    Staged(Reading),
    /// Ancestor, ours and theirs.
    Conflicted([Option<Reading>; 3]),
}

#[derive(Debug)]
pub(super) struct At<T> {
    pub path: Vec<u8>,
    pub reading: T,
}

/// One file of the inventory before its content is classified.
#[derive(Debug)]
pub(super) struct Draft {
    pub base: Option<At<Reading>>,
    pub head: Option<At<Reading>>,
    pub index: Option<At<IndexReading>>,
    pub worktree: Option<At<Reading>>,
}

pub(super) fn unreadable_reason(reason: impl Into<String>) -> NonBlankText {
    NonBlankText::new(reason)
        .or_else(|_| NonBlankText::new("no reason was given"))
        .expect("the fallback is not blank")
}

pub(super) fn unreadable(reason: impl Into<String>) -> Reading {
    Reading::Unreadable(unreadable_reason(reason))
}

impl Reading {
    /// `None` when unreadable.
    pub fn stored(&self) -> Option<&Stored> {
        match self {
            Self::Blob(stored) | Self::Disk(stored, _) => Some(stored),
            Self::Unreadable(_) => None,
        }
    }
}

/// The four representations by path, with entries removed as they are placed.
struct Unplaced {
    base: BTreeMap<Vec<u8>, Reading>,
    head: BTreeMap<Vec<u8>, Reading>,
    index: BTreeMap<Vec<u8>, IndexReading>,
    worktree: BTreeMap<Vec<u8>, Reading>,
}

/// One draft for each changed file, sorted by path bytes.
pub(super) fn merge(listing: &mut Listing, worktree: BTreeMap<Vec<u8>, Reading>) -> Vec<Draft> {
    let candidates = listing.candidates();
    let mut renames = std::mem::take(&mut listing.renames);
    drop_reused_paths(&mut renames, &worktree);
    let mut unplaced = Unplaced {
        base: only(&mut listing.base, &candidates),
        head: only(&mut listing.head, &candidates),
        index: only(&mut listing.index, &candidates),
        worktree,
    };
    drop_claims_on_unchanged_names(&mut renames, &unplaced);
    let mut drafts = renamed_drafts(&mut unplaced, &renames);
    drafts.extend(remaining_drafts(unplaced, &candidates));
    drafts.retain(Draft::is_change);
    drafts.sort_by(|first, second| first.sort_key().cmp(&second.sort_key()));
    drafts
}

/// Like Git, sees no rename while something is still at the old path.
fn drop_reused_paths(renames: &mut RenameSets, worktree: &BTreeMap<Vec<u8>, Reading>) {
    for set in [&mut renames.head, &mut renames.index, &mut renames.worktree] {
        set.retain(|old, _| !worktree.contains_key(old));
    }
}

/// Git pairs each representation with the base on its own, so a later one can
/// give a name to another file than an earlier one did. While the content under
/// that name is unchanged, it is still the same file.
fn drop_claims_on_unchanged_names(renames: &mut RenameSets, unplaced: &Unplaced) {
    let head = |path: &[u8]| unplaced.head.get(path).and_then(Reading::stored);
    let index = |path: &[u8]| match unplaced.index.get(path) {
        Some(IndexReading::Staged(reading)) => reading.stored(),
        _ => None,
    };
    let worktree = |path: &[u8]| unplaced.worktree.get(path).and_then(Reading::stored);

    renames.index.retain(|old, new| {
        let another = named_by(&renames.head, new).is_some_and(|owner| owner != old);
        !(another && index(new) == head(new))
    });
    renames.worktree.retain(|old, new| {
        let owner = named_by(&renames.index, new).or_else(|| named_by(&renames.head, new));
        let another = owner.is_some_and(|owner| owner != old);
        let before = index(new).or_else(|| head(new));
        !(another && worktree(new) == before)
    });
}

/// The old path of the file renamed to `new`.
fn named_by<'a>(renames: &'a Renames, new: &[u8]) -> Option<&'a Vec<u8>> {
    let mut pairs = renames.iter();
    pairs.find_map(|(old, name)| (name == new).then_some(old))
}

fn only<T>(all: &mut BTreeMap<Vec<u8>, T>, paths: &Paths) -> BTreeMap<Vec<u8>, T> {
    paths
        .iter()
        .filter_map(|path| all.remove_entry(path))
        .collect()
}

fn renamed_drafts(unplaced: &mut Unplaced, renames: &RenameSets) -> Vec<Draft> {
    let old_paths: BTreeSet<&Vec<u8>> = [&renames.head, &renames.index, &renames.worktree]
        .into_iter()
        .flat_map(BTreeMap::keys)
        .collect();
    old_paths
        .into_iter()
        .map(|old| renamed_draft(unplaced, renames, old))
        .collect()
}

/// One base file has one new name, the earliest representation's: `HEAD` before
/// the index before the working tree. A later one has its own only where the
/// earlier name no longer exists, which is a second rename. Without a new name
/// the file is under the old one, else under the name the representation before
/// it uses.
fn renamed_draft(unplaced: &mut Unplaced, renames: &RenameSets, old: &[u8]) -> Draft {
    let head = path_in(&unplaced.head, &renames.head, old, old);
    let index = path_in(&unplaced.index, &renames.index, old, &head);
    let worktree = path_in(&unplaced.worktree, &renames.worktree, old, &index);
    Draft {
        base: take(&mut unplaced.base, old.to_vec()),
        head: take(&mut unplaced.head, head),
        index: take(&mut unplaced.index, index),
        worktree: take(&mut unplaced.worktree, worktree),
    }
}

fn path_in<T>(
    present: &BTreeMap<Vec<u8>, T>,
    renames: &Renames,
    old: &[u8],
    previous: &[u8],
) -> Vec<u8> {
    // Another file can have been moved onto the earlier name since.
    let claimed = named_by(renames, previous).is_some_and(|owner| owner != old);
    // Git can pair the old path with a mere copy of an already renamed file.
    let still_renamed = previous != old && present.contains_key(previous) && !claimed;
    if still_renamed {
        return previous.to_vec();
    }
    if let Some(new) = renames.get(old) {
        return new.clone();
    }
    // Another file's new name is not this file.
    let taken = named_by(renames, previous).is_some();
    let follow = !present.contains_key(old) && !taken;
    if follow { previous } else { old }.to_vec()
}

fn take<T>(from: &mut BTreeMap<Vec<u8>, T>, path: Vec<u8>) -> Option<At<T>> {
    let reading = from.remove(&path)?;
    Some(At { path, reading })
}

fn remaining_drafts(mut unplaced: Unplaced, candidates: &Paths) -> impl Iterator<Item = Draft> {
    candidates.iter().map(move |path| Draft {
        base: take(&mut unplaced.base, path.clone()),
        head: take(&mut unplaced.head, path.clone()),
        index: take(&mut unplaced.index, path.clone()),
        worktree: take(&mut unplaced.worktree, path.clone()),
    })
}

/// Where a file is and what it holds, for telling representations apart.
type Identity<'a> = Option<(&'a [u8], Option<&'a Stored>)>;

fn path_of(at: &Option<At<Reading>>) -> Option<&[u8]> {
    at.as_ref().map(|at| at.path.as_slice())
}

fn identity(at: &Option<At<Reading>>) -> Identity<'_> {
    at.as_ref()
        .map(|at| (at.path.as_slice(), at.reading.stored()))
}

impl Draft {
    /// Whether any two representations differ, or one cannot be compared.
    fn is_change(&self) -> bool {
        let index = match &self.index {
            Some(At {
                path,
                reading: IndexReading::Staged(reading),
            }) => Some((path.as_slice(), reading.stored())),
            Some(_) => return true,
            None => None,
        };
        let base = identity(&self.base);
        let unreadable = [base, index, identity(&self.head), identity(&self.worktree)]
            .iter()
            .any(|found| matches!(found, Some((_, None))));
        let differs = [identity(&self.head), index, identity(&self.worktree)]
            .iter()
            .any(|other| *other != base);
        unreadable || differs
    }

    /// The listing path, then the base path for two files listed alike.
    fn sort_key(&self) -> (Option<&[u8]>, Option<&[u8]>) {
        let path = path_of(&self.worktree)
            .or_else(|| self.index.as_ref().map(|at| at.path.as_slice()))
            .or_else(|| path_of(&self.head))
            .or_else(|| path_of(&self.base));
        (path, path_of(&self.base))
    }
}
