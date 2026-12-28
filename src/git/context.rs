//! Which repository and worktree a directory belongs to, and the commits that
//! a review compares.

use std::ffi::{OsStr, OsString};
use std::fmt::{Display, Formatter};
use std::io::ErrorKind;
use std::path::PathBuf;

use super::head::settled_head;
use super::{Git, GitError, GitOutput};
use crate::model::review::{
    BranchName, BranchState, CommitId, NativeDir, Repository, TargetRef, Worktree,
};

/// The identity of one worktree, as Git and the filesystem report it now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    pub repository: Repository,
    pub worktree: Worktree,
    pub head: CommitId,
}

#[derive(Debug)]
pub enum ContextError {
    Git(GitError),
    Bare {
        dir: PathBuf,
    },
    /// Inside a repository's Git directory rather than one of its worktrees.
    NotAWorktree {
        dir: PathBuf,
    },
    /// Contracts store text, so these cannot be recorded without loss.
    NotUtf8 {
        what: &'static str,
        lossy: String,
    },
    UnbornHead {
        branch: String,
    },
    /// The branch or `HEAD` changed every time it was read.
    HeadMoving,
    InvalidTarget {
        target: String,
        problem: TargetProblem,
    },
    UnrelatedHistories {
        target: String,
        shallow: bool,
    },
    AmbiguousMergeBase {
        target: String,
        candidates: Vec<CommitId>,
    },
    UnexpectedOutput {
        what: &'static str,
        found: String,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum TargetProblem {
    Blank,
    OptionLike,
    /// `^name` means "without the history of `name`", not a commit.
    Exclusion,
    NotACommit {
        stderr: String,
    },
    Ambiguous {
        stderr: String,
    },
}

/// Resolves the worktree that contains the runner's directory.
pub fn discover(git: &Git) -> Result<Workspace, ContextError> {
    check_is_worktree(git)?;
    let repository = Repository {
        common_dir: directory(git, "Git directory", "--git-common-dir")?,
    };
    let root = directory(git, "worktree path", "--show-toplevel")?;
    let (branch, head) = settled_head(git)?;
    Ok(Workspace {
        repository,
        worktree: Worktree { root, branch },
        head,
    })
}

/// Resolves the developer's ref to a commit without letting it act as an option.
pub fn resolve_target(git: &Git, target: &str) -> Result<(TargetRef, CommitId), ContextError> {
    let invalid = |problem| ContextError::InvalidTarget {
        target: target.to_owned(),
        problem,
    };
    if target.starts_with('-') {
        return Err(invalid(TargetProblem::OptionLike));
    }
    if target.starts_with('^') {
        return Err(invalid(TargetProblem::Exclusion));
    }
    let name = TargetRef::new(target).map_err(|_| invalid(TargetProblem::Blank))?;
    let output = verify_commit(git, target)?;
    let stderr = output.stderr_text();
    if !output.status.success() {
        return Err(invalid(TargetProblem::NotACommit { stderr }));
    }
    // Git would pick one of the refs and only warn.
    if stderr.contains("is ambiguous") {
        return Err(invalid(TargetProblem::Ambiguous { stderr }));
    }
    Ok((name, commit_id(&output.stdout)?))
}

/// The single best common ancestor of `head` and the target's commit.
pub fn merge_base(
    git: &Git,
    head: &CommitId,
    target: &TargetRef,
    target_commit: &CommitId,
) -> Result<CommitId, ContextError> {
    let arguments = ["merge-base", "--all", head.as_str(), target_commit.as_str()];
    let output = git.run(&arguments)?;
    match output.status.code() {
        Some(0) => single_base(&output.stdout, target),
        Some(1) => Err(ContextError::UnrelatedHistories {
            target: target.as_str().to_owned(),
            shallow: is_shallow(git)?,
        }),
        _ => Err(output.into_error().into()),
    }
}

/// Whether the repository still has this commit. An object that is there but
/// cannot be read as a commit is an error.
///
/// Git reports some unreadable storage, such as a pack or an object directory
/// without read permission, in the same silent way as an absent object, so
/// those read as `false`.
pub fn commit_exists(git: &Git, commit: &CommitId) -> Result<bool, ContextError> {
    let output = git.run(&["cat-file", "-e", commit.as_str()])?;
    match output.status.code() {
        Some(0) => {
            verify_commit(git, commit.as_str())?.into_success()?;
            Ok(true)
        }
        Some(1) if output.stderr.is_empty() => Ok(false),
        _ => Err(output.into_error().into()),
    }
}

/// Whether `ancestor` is reachable from `descendant`. Both must exist.
pub fn is_ancestor(
    git: &Git,
    ancestor: &CommitId,
    descendant: &CommitId,
) -> Result<bool, ContextError> {
    let arguments = [
        "merge-base",
        "--is-ancestor",
        ancestor.as_str(),
        descendant.as_str(),
    ];
    let output = git.run(&arguments)?;
    match output.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(output.into_error().into()),
    }
}

fn verify_commit(git: &Git, revision: &str) -> Result<GitOutput, ContextError> {
    let spec = format!("{revision}^{{commit}}");
    let arguments = ["rev-parse", "--verify", "--end-of-options", &spec];
    Ok(git.run(&arguments)?)
}

fn check_is_worktree(git: &Git) -> Result<(), ContextError> {
    let arguments = ["rev-parse", "--is-bare-repository", "--is-inside-work-tree"];
    let output = git.run(&arguments)?.into_success()?;
    let dir = git.dir().to_path_buf();
    match output.stdout.as_slice() {
        b"false\ntrue\n" => Ok(()),
        b"true\nfalse\n" => Err(ContextError::Bare { dir }),
        _ => Err(ContextError::NotAWorktree { dir }),
    }
}

/// Asks Git for one directory and resolves symlinks in it.
fn directory(git: &Git, what: &'static str, option: &str) -> Result<NativeDir, ContextError> {
    let path = directory_path(git, option)?;
    let canonical = path
        .canonicalize()
        .map_err(|source| GitError::Directory { dir: path, source })?;
    let text = utf8(what, canonical.into_os_string())?;
    NativeDir::new(text.clone()).map_err(|_| unexpected(what, text.as_bytes()))
}

/// One of the directories `git rev-parse` names, in the host's own bytes.
pub(super) fn directory_path(git: &Git, option: &str) -> Result<PathBuf, ContextError> {
    let arguments = ["rev-parse", "--path-format=absolute", option];
    let output = git.run(&arguments)?.into_success()?;
    Ok(PathBuf::from(os_string(line(&output.stdout))))
}

/// Reads which branch is checked out and then that branch's commit.
pub(super) fn read_head(git: &Git) -> Result<(BranchState, CommitId), ContextError> {
    let output = git.run(&["symbolic-ref", "--quiet", "HEAD"])?;
    match output.status.code() {
        Some(0) => branch_head(git, line(&output.stdout)),
        Some(1) => Ok((BranchState::Detached {}, detached_head(git)?)),
        _ => Err(output.into_error().into()),
    }
}

/// Resolved through the full ref, so a later switch cannot change the answer.
fn branch_head(git: &Git, reference: &[u8]) -> Result<(BranchState, CommitId), ContextError> {
    let branch = named_branch(reference)?;
    let output = verify_commit(git, &String::from_utf8_lossy(reference))?;
    match &branch {
        BranchState::Named { name } if !output.status.success() && !exists(git, reference)? => {
            Err(ContextError::UnbornHead {
                branch: name.as_str().to_owned(),
            })
        }
        _ => Ok((branch, commit_id(&output.into_success()?.stdout)?)),
    }
}

/// Whether there is a ref, even one that cannot be resolved to a commit.
///
/// Git says nothing about a loose ref file it may not read, so the file itself
/// is looked for as well.
fn exists(git: &Git, reference: &[u8]) -> Result<bool, ContextError> {
    let name = os_string(reference);
    let arguments: [&OsStr; 5] = [
        "rev-parse".as_ref(),
        "--verify".as_ref(),
        "--quiet".as_ref(),
        "--end-of-options".as_ref(),
        &name,
    ];
    let output = git.run(&arguments)?;
    let silent = output.status.code() == Some(1) && output.stderr.is_empty();
    Ok(!silent || has_ref_file(git, &name)?)
}

fn has_ref_file(git: &Git, name: &OsStr) -> Result<bool, ContextError> {
    let arguments: [&OsStr; 4] = [
        "rev-parse".as_ref(),
        "--path-format=absolute".as_ref(),
        "--git-path".as_ref(),
        name,
    ];
    let output = git.run(&arguments)?.into_success()?;
    let path = PathBuf::from(os_string(line(&output.stdout)));
    Ok(match path.symlink_metadata() {
        // A directory there holds other branches, such as `name/more`.
        Ok(metadata) => !metadata.is_dir(),
        Err(error) => error.kind() != ErrorKind::NotFound,
    })
}

fn detached_head(git: &Git) -> Result<CommitId, ContextError> {
    let output = verify_commit(git, "HEAD")?.into_success()?;
    commit_id(&output.stdout)
}

fn named_branch(reference: &[u8]) -> Result<BranchState, ContextError> {
    let short = reference.strip_prefix(b"refs/heads/").unwrap_or(reference);
    let name = utf8("branch name", os_string(short))?;
    let name = BranchName::new(name).map_err(|_| unexpected("branch name", reference))?;
    Ok(BranchState::Named { name })
}

fn single_base(stdout: &[u8], target: &TargetRef) -> Result<CommitId, ContextError> {
    let mut bases = stdout
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(commit_id)
        .collect::<Result<Vec<_>, _>>()?;
    if bases.len() > 1 {
        return Err(ContextError::AmbiguousMergeBase {
            target: target.as_str().to_owned(),
            candidates: bases,
        });
    }
    bases.pop().ok_or_else(|| unexpected("merge base", stdout))
}

fn is_shallow(git: &Git) -> Result<bool, ContextError> {
    let output = git
        .run(&["rev-parse", "--is-shallow-repository"])?
        .into_success()?;
    Ok(line(&output.stdout) == b"true")
}

/// Removes only the newline Git adds, since a path can end in whitespace.
pub(super) fn line(stdout: &[u8]) -> &[u8] {
    stdout.strip_suffix(b"\n").unwrap_or(stdout)
}

fn commit_id(stdout: &[u8]) -> Result<CommitId, ContextError> {
    let text = String::from_utf8_lossy(line(stdout)).into_owned();
    CommitId::new(text).map_err(|_| unexpected("commit ID", stdout))
}

#[cfg(unix)]
pub(super) fn os_string(bytes: &[u8]) -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(bytes.to_vec())
}

#[cfg(not(unix))]
pub(super) fn os_string(bytes: &[u8]) -> OsString {
    OsString::from(String::from_utf8_lossy(bytes).into_owned())
}

fn utf8(what: &'static str, text: OsString) -> Result<String, ContextError> {
    text.into_string().map_err(|text| ContextError::NotUtf8 {
        what,
        lossy: text.to_string_lossy().into_owned(),
    })
}

fn unexpected(what: &'static str, stdout: &[u8]) -> ContextError {
    ContextError::UnexpectedOutput {
        what,
        found: String::from_utf8_lossy(stdout).into_owned(),
    }
}

impl From<GitError> for ContextError {
    fn from(error: GitError) -> Self {
        Self::Git(error)
    }
}

impl Display for TargetProblem {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Blank => write!(f, "it is blank"),
            Self::OptionLike => write!(f, "it starts with `-`, so it looks like an option"),
            Self::Exclusion => write!(
                f,
                "it starts with `^`, which excludes commits instead of naming one"
            ),
            Self::NotACommit { stderr } => write!(f, "it does not name a commit\n{stderr}"),
            Self::Ambiguous { stderr } => write!(
                f,
                "it names more than one ref; use the full name, such as refs/heads/NAME\n{stderr}"
            ),
        }
    }
}

impl Display for ContextError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Git(error) => error.fmt(f),
            Self::Bare { dir } => write!(
                f,
                "{} is a bare repository; open one of its worktrees",
                dir.display()
            ),
            Self::NotAWorktree { dir } => write!(
                f,
                "{} is inside a Git directory, not a worktree",
                dir.display()
            ),
            Self::NotUtf8 { what, lossy } => write!(
                f,
                "the {what} is not UTF-8, so it cannot be recorded: {lossy}"
            ),
            Self::UnbornHead { branch } => write!(
                f,
                "branch {branch} has no commit yet, so there is nothing to compare with"
            ),
            Self::InvalidTarget { target, problem } => {
                write!(f, "invalid target {target:?}: {problem}")
            }
            Self::UnrelatedHistories { target, shallow } => {
                write!(f, "HEAD and {target:?} have no common commit")?;
                match shallow {
                    true => write!(f, " in this shallow clone; its history may be cut off"),
                    false => write!(f, " (unrelated histories)"),
                }
            }
            Self::AmbiguousMergeBase { target, candidates } => {
                write!(f, "HEAD and {target:?} have several merge bases:")?;
                for candidate in candidates {
                    write!(f, "\n  {}", candidate.as_str())?;
                }
                write!(f, "\nchoose one of these commits as the target")
            }
            Self::HeadMoving => write!(
                f,
                "HEAD or its branch kept changing while it was read; try again"
            ),
            Self::UnexpectedOutput { what, found } => {
                write!(f, "unexpected {what} from Git: {found:?}")
            }
        }
    }
}

impl std::error::Error for ContextError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Git(error) => error.source(),
            _ => None,
        }
    }
}
