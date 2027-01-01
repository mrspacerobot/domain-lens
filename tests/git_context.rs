mod support;

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::path::Path;

use domain_lens::git::{
    ContextError, TargetProblem, Workspace, discover, merge_base, resolve_target,
};
use domain_lens::model::review::{BranchState, CommitId};
use support::{TempDir, commit, git, init, runner};

/// A repository on `main` with one commit, in a directory with a space and
/// non-ASCII letters.
fn repository() -> (TempDir, std::path::PathBuf) {
    let temp = TempDir::new();
    let dir = temp.path().join("my répo ☃");
    init(&dir);
    commit(&dir, "a.txt", "a");
    (temp, dir)
}

fn workspace(dir: &Path) -> Workspace {
    discover(&runner(dir)).expect("worktree is discovered")
}

fn error(dir: &Path) -> ContextError {
    discover(&runner(dir)).expect_err("discovery fails")
}

fn base(dir: &Path, target: &str) -> Result<CommitId, ContextError> {
    let git = runner(dir);
    let head = discover(&git)?.head;
    let (name, commit) = resolve_target(&git, target)?;
    merge_base(&git, &head, &name, &commit)
}

fn problem(dir: &Path, target: &str) -> TargetProblem {
    match resolve_target(&runner(dir), target) {
        Err(ContextError::InvalidTarget { problem, .. }) => problem,
        other => panic!("{target:?} gave {other:?}"),
    }
}

fn branch(workspace: &Workspace) -> &str {
    match &workspace.worktree.branch {
        BranchState::Named { name } => name.as_str(),
        BranchState::Detached {} => "(detached)",
    }
}

#[test]
fn subdirectories_and_symlinks_give_the_canonical_identity() {
    let (temp, dir) = repository();
    fs::create_dir(dir.join("sub dir")).unwrap();
    let link = temp.path().join("link");
    symlink(&dir, &link).unwrap();
    let expected = workspace(&dir);

    assert_eq!(expected.worktree.root.as_str(), dir.to_str().unwrap());
    assert_eq!(
        expected.repository.common_dir.as_str(),
        dir.join(".git").to_str().unwrap()
    );
    assert_eq!(workspace(&dir.join("sub dir")), expected);
    assert_eq!(workspace(&link), expected);
    assert_eq!(workspace(&link.join("sub dir")), expected);
}

#[test]
fn two_worktrees_share_the_repository_but_not_the_worktree() {
    let (temp, dir) = repository();
    let other = temp.path().join("second tree");
    let path = other.to_str().unwrap();
    git(
        &dir,
        &["worktree", "add", "--quiet", "-b", "team/task", path],
    );

    let (first, second) = (workspace(&dir), workspace(&other));

    assert_eq!(first.repository, second.repository);
    assert_ne!(first.worktree.root, second.worktree.root);
    assert_eq!(branch(&first), "main");
    assert_eq!(branch(&second), "team/task");
}

#[test]
fn detached_head_is_an_explicit_state() {
    let (_temp, dir) = repository();
    git(&dir, &["checkout", "--quiet", "--detach"]);

    assert_eq!(workspace(&dir).worktree.branch, BranchState::Detached {});
    assert_eq!(base(&dir, "main").unwrap(), workspace(&dir).head);
}

#[test]
fn places_without_a_worktree_are_told_apart() {
    let (temp, dir) = repository();
    let bare = temp.path().join("bare.git");
    git(temp.path(), &["init", "--quiet", "--bare", "bare.git"]);

    assert!(matches!(error(&bare), ContextError::Bare { .. }));
    assert!(matches!(
        error(&dir.join(".git")),
        ContextError::NotAWorktree { .. }
    ));
    assert!(
        error(temp.path())
            .to_string()
            .contains("not in a Git repository")
    );
}

#[test]
fn unborn_head_is_reported() {
    let temp = TempDir::new();
    init(temp.path());

    let error = error(temp.path());

    assert!(matches!(&error, ContextError::UnbornHead { branch } if branch == "main"));
}

#[test]
fn targets_that_are_not_one_commit_are_rejected() {
    let (_temp, dir) = repository();
    git(&dir, &["branch", "twin"]);
    git(&dir, &["tag", "twin"]);
    git(&dir, &["config", "core.warnAmbiguousRefs", "false"]);

    for target in ["-x", "--all", "--output=owned"] {
        assert_eq!(problem(&dir, target), TargetProblem::OptionLike);
    }
    assert_eq!(problem(&dir, " "), TargetProblem::Blank);
    for target in ["nope", "main..main", "HEAD^{tree}", "HEAD:a.txt"] {
        let found = problem(&dir, target);
        assert!(
            matches!(found, TargetProblem::NotACommit { .. }),
            "{target}"
        );
    }
    let found = problem(&dir, "twin");
    assert!(
        matches!(found, TargetProblem::Ambiguous { .. }),
        "{found:?}"
    );
    assert!(base(&dir, "refs/heads/twin").is_ok());
}

#[test]
fn unrelated_histories_are_reported() {
    let (_temp, dir) = repository();
    git(&dir, &["checkout", "--quiet", "--orphan", "other"]);
    commit(&dir, "b.txt", "b");

    let error = base(&dir, "main").unwrap_err();

    assert!(matches!(
        error,
        ContextError::UnrelatedHistories { shallow: false, .. }
    ));
}

#[test]
fn several_merge_bases_are_not_chosen_between() {
    let (_temp, dir) = repository();
    git(&dir, &["checkout", "--quiet", "-b", "side"]);
    let side = commit(&dir, "s.txt", "s");
    git(&dir, &["checkout", "--quiet", "main"]);
    let main = commit(&dir, "m.txt", "m");
    // Criss-cross: each branch merges the other's earlier commit.
    git(&dir, &["merge", "--quiet", "--no-ff", "--no-edit", &side]);
    git(&dir, &["checkout", "--quiet", "side"]);
    git(&dir, &["merge", "--quiet", "--no-ff", "--no-edit", &main]);

    let error = base(&dir, "main").unwrap_err();

    let ContextError::AmbiguousMergeBase { candidates, .. } = error else {
        panic!("{error}");
    };
    let mut found: Vec<_> = candidates.iter().map(|id| id.as_str()).collect();
    found.sort_unstable();
    let mut expected = [main.as_str(), side.as_str()];
    expected.sort_unstable();
    assert_eq!(found, expected);
    assert_eq!(base(&dir, &main).unwrap().as_str(), main);
}

#[test]
#[cfg_attr(target_os = "macos", ignore = "macOS refuses names that are not UTF-8")]
fn a_worktree_path_that_is_not_utf8_is_reported() {
    let temp = TempDir::new();
    let dir = temp.path().join(OsStr::from_bytes(b"bad\xffname"));
    init(&dir);
    commit(&dir, "a.txt", "a");

    let error = error(&dir);

    assert!(matches!(error, ContextError::NotUtf8 { .. }), "{error}");
}

#[test]
#[cfg_attr(target_os = "macos", ignore = "macOS refuses names that are not UTF-8")]
fn a_branch_name_that_is_not_utf8_is_reported() {
    let (_temp, dir) = repository();
    let name = OsStr::from_bytes(b"bad\xff");
    git(&dir, &[OsStr::new("checkout"), OsStr::new("-qb"), name]);

    let error = error(&dir);

    assert!(
        matches!(
            error,
            ContextError::NotUtf8 {
                what: "branch name",
                ..
            }
        ),
        "{error}"
    );
}

#[test]
fn a_target_that_excludes_commits_is_rejected_as_such() {
    let (_temp, dir) = repository();

    let error = resolve_target(&runner(&dir), "^main").unwrap_err();

    assert!(
        matches!(error, ContextError::InvalidTarget { .. }),
        "{error}"
    );
    assert!(error.to_string().contains("excludes commits"), "{error}");
}
