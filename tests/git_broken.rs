//! Damage must not read as "no commit yet" or "no longer exists".

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use domain_lens::git::{ContextError, commit_exists, discover};
use domain_lens::model::review::CommitId;
use support::{TempDir, commit, init, runner};

fn repository() -> (TempDir, CommitId) {
    let temp = TempDir::new();
    init(temp.path());
    let head = commit(temp.path(), "a.txt", "a");
    (temp, CommitId::new(head).unwrap())
}

fn object(dir: &Path, id: &CommitId) -> PathBuf {
    let (fan, rest) = id.as_str().split_at(2);
    dir.join(".git/objects").join(fan).join(rest)
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Objects are read-only, so they are replaced rather than rewritten.
fn overwrite(path: &Path, content: &str) {
    fs::remove_file(path).unwrap();
    fs::write(path, content).unwrap();
}

fn assert_git_failure(dir: &Path, case: &str) {
    let error = discover(&runner(dir)).expect_err(case);
    assert!(matches!(error, ContextError::Git(_)), "{case}: {error}");
}

#[test]
fn a_branch_ref_that_cannot_be_resolved_is_not_unborn() {
    let (temp, _) = repository();
    let reference = temp.path().join(".git/refs/heads/main");

    fs::write(&reference, format!("{}\n", "1".repeat(40))).unwrap();
    assert_git_failure(temp.path(), "missing object");
    fs::write(&reference, "junk\n").unwrap();
    assert_git_failure(temp.path(), "garbage");
    set_mode(&reference, 0o000);
    assert_git_failure(temp.path(), "unreadable");
    set_mode(&reference, 0o644);
}

#[test]
fn a_damaged_commit_is_not_reported_as_gone() {
    let (temp, head) = repository();
    let path = object(temp.path(), &head);
    let git = runner(temp.path());

    set_mode(&path, 0o000);
    let unreadable = commit_exists(&git, &head);
    overwrite(&path, "junk");
    let corrupt = commit_exists(&git, &head);
    fs::remove_file(&path).unwrap();
    let absent = commit_exists(&git, &head);

    for (case, result) in [("unreadable", unreadable), ("corrupt", corrupt)] {
        assert!(
            matches!(result, Err(ContextError::Git(_))),
            "{case}: {result:?}"
        );
    }
    assert!(!absent.unwrap());
}
