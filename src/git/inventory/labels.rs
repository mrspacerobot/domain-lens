//! What can be said about one changed file. The labels are independent facts.

use super::Entry;
use crate::model::review::{
    ContentKind, FileMode, FileState, FileVersion, IndexState, InventoryPath, Stage,
};

/// The order is the order they are listed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    /// Not in the base, but in the working tree.
    Added,
    /// In the base, but not in the working tree.
    Deleted,
    /// The working tree's content differs from the base's.
    Modified,
    Renamed,
    /// The executable bit differs between base and working tree.
    ModeChanged,
    /// File, symlink or submodule in the base, and another in the working tree.
    TypeChanged,
    Binary,
    UnsupportedEncoding,
    TooLarge,
    Conflicted,
    Untracked,
    Unreadable,
    /// `HEAD` differs from the base.
    Committed,
    /// The index differs from `HEAD`.
    Staged,
    /// The working tree differs from the index.
    Unstaged,
}

/// Whether the working tree differs from the base at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetChange {
    Differs,
    /// Listed only for what happens in between.
    Same(Undone),
    /// A version needed to say this could not be read.
    Unknown,
}

/// Where a difference remains although the working tree matches the base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undone {
    Conflict,
    /// The index still differs from the base.
    InIndex,
    /// Only `HEAD` differs from the base.
    InCommits,
}

impl Entry {
    pub fn labels(&self) -> Vec<Label> {
        let facts = [self.net_facts(), self.content_facts(), self.state_facts()];
        let holding = facts.concat().into_iter().filter(|(_, holds)| *holds);
        holding.map(|(label, _)| label).collect()
    }

    /// What the working tree shows against the base.
    fn net_facts(&self) -> Vec<(Label, bool)> {
        let (base, worktree) = (self.state().base(), self.state().worktree());
        vec![
            (Label::Added, is_absent(base) && !is_absent(worktree)),
            (Label::Deleted, !is_absent(base) && is_absent(worktree)),
            (Label::Modified, both(base, worktree, content_differs)),
            (Label::Renamed, self.rename().is_some()),
            (Label::ModeChanged, both(base, worktree, mode_differs)),
            (Label::TypeChanged, both(base, worktree, type_differs)),
        ]
    }

    /// What any version of the file holds.
    fn content_facts(&self) -> Vec<(Label, bool)> {
        let stages = every_stage(self.state());
        let has = |kind| {
            stages
                .iter()
                .filter_map(Stage::file)
                .any(|f| f.content == kind)
        };
        vec![
            (Label::Binary, has(ContentKind::Binary)),
            (
                Label::UnsupportedEncoding,
                has(ContentKind::UnsupportedEncoding),
            ),
            (Label::TooLarge, self.is_too_large()),
        ]
    }

    /// Whether some version of a file was over [`super::CONTENT_LIMIT`], so
    /// that its content was not examined.
    pub fn is_too_large(&self) -> bool {
        every_stage(self.state())
            .iter()
            .filter_map(Stage::file)
            .any(|file| {
                file.content == ContentKind::NotExamined && file.mode != FileMode::Submodule
            })
    }

    /// Where the file stands and which steps hold a difference.
    fn state_facts(&self) -> Vec<(Label, bool)> {
        let state = self.state();
        let index = index_stage(state.index());
        let staged = index
            .as_ref()
            .is_some_and(|index| differs(state.head(), index));
        // A file that is not in the index is untracked or deleted, not unstaged.
        let unstaged = index
            .as_ref()
            .is_some_and(|index| !is_absent(index) && differs(index, state.worktree()));
        vec![
            (Label::Conflicted, index.is_none()),
            (Label::Untracked, state.is_untracked()),
            (Label::Unreadable, !self.unreadable_reasons().is_empty()),
            (Label::Committed, differs(state.base(), state.head())),
            (Label::Staged, staged),
            (Label::Unstaged, unstaged),
        ]
    }

    pub fn net(&self) -> NetChange {
        let state = self.state();
        let (base, worktree) = (state.base(), state.worktree());
        if is_unreadable(base) || is_unreadable(worktree) {
            return NetChange::Unknown;
        }
        if differs(base, worktree) {
            return NetChange::Differs;
        }
        self.where_undone()
    }

    /// For a working tree that matches the base.
    fn where_undone(&self) -> NetChange {
        let state = self.state();
        let Some(index) = index_stage(state.index()) else {
            return NetChange::Same(Undone::Conflict);
        };
        if is_unreadable(&index) || is_unreadable(state.head()) {
            NetChange::Unknown
        } else if differs(state.base(), &index) {
            NetChange::Same(Undone::InIndex)
        } else if differs(state.base(), state.head()) {
            NetChange::Same(Undone::InCommits)
        } else {
            NetChange::Unknown
        }
    }

    /// The base path and the current name, when some representation renames it.
    pub fn rename(&self) -> Option<(&InventoryPath, &InventoryPath)> {
        let state = self.state();
        let from = state.base().path()?;
        let later = [
            state.worktree().path(),
            state.index().path(),
            state.head().path(),
        ];
        let to = later.into_iter().flatten().find(|path| *path != from)?;
        Some((from, to))
    }

    /// Why versions could not be read, each reason once.
    pub fn unreadable_reasons(&self) -> Vec<String> {
        let stages = every_stage(self.state()).into_iter();
        let mut reasons: Vec<String> = stages
            .filter_map(|stage| match stage {
                Stage::Unreadable { reason, .. } => Some(reason.as_str().to_owned()),
                _ => None,
            })
            .collect();
        reasons.sort_unstable();
        reasons.dedup();
        reasons
    }
}

/// The index as an ordinary stage. A conflict has none.
fn index_stage(index: &IndexState) -> Option<Stage> {
    match index {
        IndexState::Absent {} => Some(Stage::Absent {}),
        IndexState::Present { file } => Some(Stage::Present { file: file.clone() }),
        IndexState::Unreadable { path, reason } => Some(Stage::Unreadable {
            path: path.clone(),
            reason: reason.clone(),
        }),
        IndexState::Conflicted(_) => None,
    }
}

/// All representations, with the sides of a conflict in place of the index.
fn every_stage(state: &FileState) -> Vec<Stage> {
    let mut stages = vec![
        state.base().clone(),
        state.head().clone(),
        state.worktree().clone(),
    ];
    match state.index() {
        IndexState::Conflicted(c) => {
            stages.extend([c.ancestor(), c.ours(), c.theirs()].map(Stage::clone));
        }
        index => stages.extend(index_stage(index)),
    }
    stages
}

fn is_absent(stage: &Stage) -> bool {
    matches!(stage, Stage::Absent {})
}

fn is_unreadable(stage: &Stage) -> bool {
    matches!(stage, Stage::Unreadable { .. })
}

/// Whether the two are known to differ in existence, path, content or mode.
/// Nothing is known about an unreadable one that exists on both sides.
fn differs(first: &Stage, second: &Stage) -> bool {
    match (first.file(), second.file()) {
        (Some(one), Some(other)) => {
            (&one.path, &one.content_id, one.mode) != (&other.path, &other.content_id, other.mode)
        }
        _ => is_absent(first) != is_absent(second),
    }
}

/// Whether both are readable files for which `test` holds.
fn both(first: &Stage, second: &Stage, test: fn(&FileVersion, &FileVersion) -> bool) -> bool {
    match (first.file(), second.file()) {
        (Some(one), Some(other)) => test(one, other),
        _ => false,
    }
}

fn content_differs(one: &FileVersion, other: &FileVersion) -> bool {
    one.content_id != other.content_id
}

fn mode_differs(one: &FileVersion, other: &FileVersion) -> bool {
    one.mode != other.mode && !type_differs(one, other)
}

fn type_differs(one: &FileVersion, other: &FileVersion) -> bool {
    let is_file = |mode| matches!(mode, FileMode::Regular | FileMode::Executable);
    let same_type = one.mode == other.mode || is_file(one.mode) && is_file(other.mode);
    !same_type
}
