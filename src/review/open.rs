//! Decides which target and baseline a review uses.
//!
//! A stored baseline changes only on an explicit reset or a different target.

use std::fmt::{Display, Formatter};
use std::path::Path;

use super::identity::context_id;
use super::selection::{Selection, SelectionError, SelectionStore};
use crate::git::{
    ContextError, Git, GitError, Workspace, commit_exists, discover, is_ancestor, merge_base,
    resolve_target,
};
use crate::model::SchemaVersion;
use crate::model::review::{BranchState, CommitId, ReviewContext, TargetRef};

#[derive(Clone, Copy, Debug, Default)]
pub struct OpenRequest<'a> {
    /// The ref the developer named this time, if any.
    pub target: Option<&'a str>,
    pub reset_base: bool,
    /// Domain Lens's state directory, when the environment provides one.
    pub state_dir: Option<&'a Path>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenedReview {
    pub context: ReviewContext,
    /// `HEAD` when the review was opened. It is not part of the context.
    pub head: CommitId,
    pub baseline: BaselineStatus,
    pub selection: SelectionStatus,
}

/// How the context's baseline compares with the merge base today.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BaselineStatus {
    Current,
    /// Another merge base exists now. The context keeps the stored one.
    Changed(CommitId),
    /// The stored target no longer gives a single merge base.
    Unchecked(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectionStatus {
    Saved,
    Reused,
    /// A reset or a different target replaced an earlier selection.
    Replaced {
        target: TargetRef,
        baseline: CommitId,
    },
    /// Detached `HEAD` has no branch to remember a target for.
    NotStored,
}

#[derive(Debug, PartialEq, Eq)]
pub enum StaleBaseline {
    Missing,
    NotAnAncestor,
}

#[derive(Debug)]
pub enum ReviewError {
    Context(ContextError),
    Selection(SelectionError),
    NoSelection {
        branch: String,
    },
    DetachedNeedsTarget,
    NoStateDirectory,
    StaleBaseline {
        baseline: CommitId,
        problem: StaleBaseline,
    },
}

/// Opens a review of the worktree that contains the runner's directory.
pub fn open_review(git: &Git, request: OpenRequest<'_>) -> Result<OpenedReview, ReviewError> {
    let workspace = discover(git)?;
    match &workspace.worktree.branch {
        BranchState::Detached {} => open_detached(git, &workspace, request),
        BranchState::Named { name } => open_branch(git, &workspace, name.as_str(), request),
    }
}

fn open_detached(
    git: &Git,
    workspace: &Workspace,
    request: OpenRequest<'_>,
) -> Result<OpenedReview, ReviewError> {
    let target = request.target.ok_or(ReviewError::DetachedNeedsTarget)?;
    let selection = choose(git, workspace, target)?;
    let status = SelectionStatus::NotStored;
    Ok(opened(
        workspace,
        selection,
        BaselineStatus::Current,
        status,
    ))
}

fn open_branch(
    git: &Git,
    workspace: &Workspace,
    branch: &str,
    request: OpenRequest<'_>,
) -> Result<OpenedReview, ReviewError> {
    let state_dir = request.state_dir.ok_or(ReviewError::NoStateDirectory)?;
    let store = SelectionStore::new(state_dir);
    let stored = store.load(&workspace.repository, &workspace.worktree)?;
    match stored {
        Some(stored) if keeps(&stored, request) => reuse(git, workspace, stored),
        stored => {
            let target = request
                .target
                .or(stored.as_ref().map(|old| old.selected_target.as_str()))
                .ok_or_else(|| ReviewError::NoSelection {
                    branch: branch.to_owned(),
                })?;
            let selection = choose(git, workspace, target)?;
            store.save(&selection)?;
            let status = replaced(stored);
            Ok(opened(
                workspace,
                selection,
                BaselineStatus::Current,
                status,
            ))
        }
    }
}

fn keeps(stored: &Selection, request: OpenRequest<'_>) -> bool {
    let same_target = request
        .target
        .is_none_or(|target| target == stored.selected_target.as_str());
    !request.reset_base && same_target
}

/// Resolves a target and its merge base afresh.
fn choose(git: &Git, workspace: &Workspace, target: &str) -> Result<Selection, ReviewError> {
    let (name, commit) = resolve_target(git, target)?;
    let baseline = merge_base(git, &workspace.head, &name, &commit)?;
    Ok(Selection {
        schema_version: SchemaVersion::current(),
        repository: workspace.repository.clone(),
        worktree: workspace.worktree.clone(),
        selected_target: name,
        resolved_baseline: baseline,
    })
}

fn reuse(git: &Git, workspace: &Workspace, stored: Selection) -> Result<OpenedReview, ReviewError> {
    check_usable(git, workspace, &stored.resolved_baseline)?;
    let baseline = compare(git, workspace, &stored)?;
    Ok(opened(workspace, stored, baseline, SelectionStatus::Reused))
}

fn check_usable(git: &Git, workspace: &Workspace, base: &CommitId) -> Result<(), ReviewError> {
    let problem = if !commit_exists(git, base)? {
        StaleBaseline::Missing
    } else if !is_ancestor(git, base, &workspace.head)? {
        StaleBaseline::NotAnAncestor
    } else {
        return Ok(());
    };
    Err(ReviewError::StaleBaseline {
        baseline: base.clone(),
        problem,
    })
}

/// Looks for a different merge base without adopting it. The stored one has
/// passed [`check_usable`], so a command that fails here does not block it.
fn compare(
    git: &Git,
    workspace: &Workspace,
    stored: &Selection,
) -> Result<BaselineStatus, ReviewError> {
    let found = resolve_target(git, stored.selected_target.as_str())
        .and_then(|(name, commit)| merge_base(git, &workspace.head, &name, &commit));
    match found {
        Ok(base) if base == stored.resolved_baseline => Ok(BaselineStatus::Current),
        Ok(base) => Ok(BaselineStatus::Changed(base)),
        Err(error) if cannot_run(&error) => Err(error.into()),
        Err(error) => Ok(BaselineStatus::Unchecked(error.to_string())),
    }
}

/// Whether Git could not be started at all, as opposed to reporting a failure.
fn cannot_run(error: &ContextError) -> bool {
    matches!(
        error,
        ContextError::Git(
            GitError::NotInstalled { .. } | GitError::Directory { .. } | GitError::Spawn { .. }
        )
    )
}

fn replaced(stored: Option<Selection>) -> SelectionStatus {
    match stored {
        Some(old) => SelectionStatus::Replaced {
            target: old.selected_target,
            baseline: old.resolved_baseline,
        },
        None => SelectionStatus::Saved,
    }
}

fn opened(
    workspace: &Workspace,
    selection: Selection,
    baseline: BaselineStatus,
    status: SelectionStatus,
) -> OpenedReview {
    let context_id = context_id(
        &selection.repository,
        &selection.worktree,
        &selection.selected_target,
        &selection.resolved_baseline,
    );
    OpenedReview {
        context: ReviewContext {
            schema_version: SchemaVersion::current(),
            context_id,
            repository: selection.repository,
            worktree: selection.worktree,
            selected_target: selection.selected_target,
            resolved_baseline: selection.resolved_baseline,
        },
        head: workspace.head.clone(),
        baseline,
        selection: status,
    }
}

impl From<ContextError> for ReviewError {
    fn from(error: ContextError) -> Self {
        Self::Context(error)
    }
}

impl From<SelectionError> for ReviewError {
    fn from(error: SelectionError) -> Self {
        Self::Selection(error)
    }
}

impl Display for StaleBaseline {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => write!(f, "no longer exists in the repository"),
            Self::NotAnAncestor => write!(f, "is no longer an ancestor of HEAD"),
        }
    }
}

impl Display for ReviewError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Context(error) => error.fmt(f),
            Self::Selection(error) => error.fmt(f),
            Self::NoSelection { branch } => write!(
                f,
                "no target is stored for branch {branch} in this worktree; \
                 choose one with --target REF"
            ),
            Self::DetachedNeedsTarget => write!(
                f,
                "HEAD is detached, so no target is remembered; pass --target REF"
            ),
            Self::NoStateDirectory => write!(
                f,
                "cannot locate the state directory; set XDG_STATE_HOME or HOME \
                 to an absolute path"
            ),
            Self::StaleBaseline { baseline, problem } => write!(
                f,
                "the stored baseline {} {problem}; \
                 run with --reset-base to choose a new one",
                baseline.as_str()
            ),
        }
    }
}

impl std::error::Error for ReviewError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Context(error) => error.source(),
            Self::Selection(error) => error.source(),
            _ => None,
        }
    }
}
