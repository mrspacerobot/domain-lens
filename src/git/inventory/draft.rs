//! Lines up the representations of each file by following it one step at a
//! time: base, `HEAD`, index, working tree.

use std::collections::{BTreeMap, BTreeSet};

use super::listing::{Listing, Paths, Renames};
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
#[derive(Debug, Default)]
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

/// Says which file every path belongs to, one representation after another.
/// Files are numbered in the order they are first seen.
#[derive(Default)]
struct Files {
    /// The files of the representation reached, by path.
    present: BTreeMap<Vec<u8>, usize>,
    /// Files that are no longer there, by the name each had last. A file that
    /// leaves later takes the name over.
    gone: BTreeMap<Vec<u8>, usize>,
    /// Which file the base has at each of its paths.
    at_base: BTreeMap<Vec<u8>, usize>,
    /// The name each file had last.
    names: Vec<Vec<u8>>,
}

impl Files {
    fn in_base<'a>(paths: impl Iterator<Item = &'a Vec<u8>>) -> Self {
        let mut files = Self::default();
        files.follow(paths, &Renames::new());
        files.at_base = files.present.clone();
        files
    }

    /// Moves on to the next representation, which has `paths`, given Git's
    /// renames for this one step.
    fn follow<'a>(&mut self, paths: impl Iterator<Item = &'a Vec<u8>>, renames: &Renames) {
        let paths: BTreeSet<&Vec<u8>> = paths.collect();
        let mut next = Step::default();
        // A path that stays is the same file, whatever it holds.
        for &path in &paths {
            if let Some(&file) = self.present.get(path) {
                next.place(path, file);
            }
        }
        for (old, new) in renames {
            let moved = !paths.contains(old) && paths.contains(new) && next.is_free(new);
            if let Some(&file) = self.present.get(old).filter(|_| moved) {
                next.place(new, file);
            }
        }
        // A file that had gone is back under its last name, or else under its
        // base path.
        for &path in &paths {
            next.bring_back(path, self.gone.get(path));
        }
        for &path in &paths {
            next.bring_back(path, self.at_base.get(path));
        }
        for &path in &paths {
            if next.is_free(path) {
                next.place(path, self.names.len());
                self.names.push(path.clone());
            }
        }
        self.arrive(next);
    }

    /// Takes `next` as the representation reached.
    fn arrive(&mut self, next: Step) {
        for (path, &file) in &self.present {
            if !next.placed.contains(&file) {
                self.gone.insert(path.clone(), file);
            }
        }
        for (path, &file) in &next.owners {
            let last = &mut self.names[file];
            if self.gone.get(last) == Some(&file) {
                self.gone.remove(last);
            }
            last.clone_from(path);
        }
        self.present = next.owners;
    }
}

/// The next representation while its paths are being given to files.
#[derive(Default)]
struct Step {
    owners: BTreeMap<Vec<u8>, usize>,
    placed: BTreeSet<usize>,
}

impl Step {
    fn is_free(&self, path: &[u8]) -> bool {
        !self.owners.contains_key(path)
    }

    fn place(&mut self, path: &[u8], file: usize) {
        self.owners.insert(path.to_vec(), file);
        self.placed.insert(file);
    }

    /// Gives a free path to the file, unless that is somewhere else already.
    fn bring_back(&mut self, path: &[u8], file: Option<&usize>) {
        let Some(&file) = file else {
            return;
        };
        if self.is_free(path) && !self.placed.contains(&file) {
            self.place(path, file);
        }
    }
}

/// One draft for each changed file, sorted by path bytes.
pub(super) fn merge(listing: &mut Listing, worktree: BTreeMap<Vec<u8>, Reading>) -> Vec<Draft> {
    let candidates = listing.candidates();
    let renames = std::mem::take(&mut listing.renames);
    let base = only(&mut listing.base, &candidates);
    let head = only(&mut listing.head, &candidates);
    let index = only(&mut listing.index, &candidates);

    let mut files = Files::in_base(base.keys());
    let mut drafts = Vec::new();
    place(&mut drafts, &files, base, |draft| &mut draft.base);
    files.follow(head.keys(), &renames.head);
    place(&mut drafts, &files, head, |draft| &mut draft.head);
    files.follow(index.keys(), &renames.index);
    place(&mut drafts, &files, index, |draft| &mut draft.index);
    files.follow(worktree.keys(), &renames.worktree);
    place(&mut drafts, &files, worktree, |draft| &mut draft.worktree);

    drafts.retain(Draft::is_change);
    drafts.sort_by(|first, second| first.sort_key().cmp(&second.sort_key()));
    drafts
}

/// Puts each reading of the representation `files` has reached into its draft.
fn place<T>(
    drafts: &mut Vec<Draft>,
    files: &Files,
    readings: BTreeMap<Vec<u8>, T>,
    slot: fn(&mut Draft) -> &mut Option<At<T>>,
) {
    drafts.resize_with(files.names.len(), Draft::default);
    for (path, reading) in readings {
        let file = files.present[&path];
        *slot(&mut drafts[file]) = Some(At { path, reading });
    }
}

fn only<T>(all: &mut BTreeMap<Vec<u8>, T>, paths: &Paths) -> BTreeMap<Vec<u8>, T> {
    paths
        .iter()
        .filter_map(|path| all.remove_entry(path))
        .collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<Vec<u8>> {
        names.iter().map(|name| name.as_bytes().to_vec()).collect()
    }

    /// The paths of a representation and Git's renames for the step to it.
    type Listed<'a> = (&'a [&'a str], &'a [(&'a str, &'a str)]);

    /// The file at each path after following base and then every step.
    fn followed(base: &[&str], steps: &[Listed]) -> Vec<(String, usize)> {
        let mut files = Files::in_base(paths(base).iter());
        for (names, renames) in steps {
            let renames: Renames = renames
                .iter()
                .map(|(old, new)| (old.as_bytes().to_vec(), new.as_bytes().to_vec()))
                .collect();
            files.follow(paths(names).iter(), &renames);
        }
        let text = |path: &Vec<u8>| String::from_utf8_lossy(path).into_owned();
        let present = files.present.iter();
        present.map(|(path, &file)| (text(path), file)).collect()
    }

    fn owners(expected: &[(&str, usize)]) -> Vec<(String, usize)> {
        let owned = expected.iter();
        owned.map(|&(path, file)| (path.to_owned(), file)).collect()
    }

    #[test]
    fn a_file_that_had_gone_is_back_under_its_last_name() {
        let steps: &[Listed] = &[(&["b"], &[("a", "b")]), (&[], &[]), (&["b"], &[])];

        assert_eq!(followed(&["a"], steps), owners(&[("b", 0)]));
    }

    #[test]
    fn a_file_that_had_gone_is_back_under_its_base_path() {
        let steps: &[Listed] = &[(&["b"], &[("a", "b")]), (&[], &[]), (&["a"], &[])];

        assert_eq!(followed(&["a"], steps), owners(&[("a", 0)]));
    }

    #[test]
    fn a_base_path_is_not_returned_to_while_the_file_is_elsewhere() {
        let steps: &[Listed] = &[(&["b"], &[("a", "b")]), (&["a", "b"], &[])];

        assert_eq!(followed(&["a"], steps), owners(&[("a", 1), ("b", 0)]));
    }

    #[test]
    fn a_returning_name_that_is_a_rename_target_belongs_to_the_renamed_file() {
        let steps: &[Listed] = &[(&["b"], &[]), (&["a"], &[("b", "a")])];

        assert_eq!(followed(&["a", "b"], steps), owners(&[("a", 1)]));
    }

    #[test]
    fn a_name_left_twice_returns_the_file_that_had_it_last() {
        let steps: &[Listed] = &[
            (&["b"], &[]),
            (&["a"], &[("b", "a")]),
            (&[], &[]),
            (&["a"], &[]),
        ];

        assert_eq!(followed(&["a", "b"], steps), owners(&[("a", 1)]));
    }

    /// Looking through every rename for every file would take hours at this
    /// size, so no time limit is needed to notice.
    #[test]
    fn many_renames_are_followed_without_comparing_every_pair() {
        const FILES: usize = 100_000;
        let name = |directory: &str, number| format!("{directory}/{number:06}").into_bytes();
        let old: Vec<_> = (0..FILES).map(|number| name("old", number)).collect();
        let new: Vec<_> = (0..FILES).map(|number| name("new", number)).collect();
        let renames: Renames = old.iter().cloned().zip(new.iter().cloned()).collect();

        let mut files = Files::in_base(old.iter());
        files.follow(new.iter(), &renames);
        files.follow(new.iter(), &Renames::new());

        assert_eq!(files.names.len(), FILES);
        assert!(files.present.values().copied().eq(0..FILES));
    }
}
