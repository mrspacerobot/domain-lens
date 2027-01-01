mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use domain_lens::git::{DiffCommand, GitError};
use support::{TempDir, commit, git, init, runner};

#[test]
fn missing_git_is_named() {
    let temp = TempDir::new();
    let git = runner(temp.path()).program(temp.path().join("no-git-here"));

    let error = git.run(&["version"]).unwrap_err();

    assert!(matches!(error, GitError::NotInstalled { .. }));
    assert!(error.to_string().contains("not installed"));
}

#[test]
fn missing_directory_is_not_reported_as_missing_git() {
    let temp = TempDir::new();
    let file = temp.path().join("file");
    fs::write(&file, "x").unwrap();

    for dir in [temp.path().join("absent"), file] {
        let error = runner(&dir).run(&["version"]).unwrap_err();
        assert!(matches!(error, GitError::Directory { .. }), "{error}");
    }
}

#[test]
fn outside_a_repository_and_failed_commands_keep_stderr() {
    let temp = TempDir::new();
    let output = runner(temp.path()).run(&["rev-parse", "--git-dir"]);
    let error = output.unwrap().into_success().unwrap_err();
    assert!(matches!(error, GitError::NotARepository { .. }), "{error}");

    init(temp.path());
    let output = runner(temp.path()).run(&["cat-file", "-t", "nope"]);
    let error = output.unwrap().into_success().unwrap_err();
    assert!(matches!(error, GitError::Failed { .. }), "{error}");
    assert!(error.to_string().contains("fatal:"), "{error}");
}

#[test]
fn comparison_commands_cannot_skip_the_builder() {
    let temp = TempDir::new();

    for command in ["diff", "diff-tree", "diff-index", "diff-files"] {
        let error = runner(temp.path()).run(&[command]).unwrap_err();
        assert!(matches!(error, GitError::UseRunDiff { .. }), "{command}");
    }
}

#[test]
fn comparisons_run_no_configured_helper() {
    let temp = TempDir::new();
    let repository = temp.path().join("repo");
    let marker = temp.path().join("helper-ran");
    let helper = temp.path().join("helper.sh");
    init(&repository);
    commit(&repository, "a.txt", "one\n");
    fs::write(
        &helper,
        format!("#!/bin/sh\necho x >> {}\n", marker.display()),
    )
    .unwrap();
    fs::set_permissions(&helper, fs::Permissions::from_mode(0o755)).unwrap();
    let helper_path = helper.to_str().unwrap();
    for key in ["diff.external", "diff.probe.textconv", "core.fsmonitor"] {
        git(&repository, &["config", key, helper_path]);
    }
    fs::write(repository.join(".gitattributes"), "*.txt diff=probe\n").unwrap();
    fs::write(repository.join("a.txt"), "two\n").unwrap();
    let git = runner(&repository);

    for (command, arguments) in [
        (DiffCommand::Diff, &["--patch", "HEAD"][..]),
        (DiffCommand::DiffIndex, &["--patch", "HEAD"][..]),
        (DiffCommand::DiffFiles, &["--patch"][..]),
        (
            DiffCommand::DiffTree,
            &["--patch", "-r", "HEAD", "HEAD"][..],
        ),
    ] {
        let output = git.run_diff(command, arguments).unwrap();
        output.into_success().expect("comparison succeeds");
    }
    git.run(&["status"]).unwrap().into_success().unwrap();

    assert!(!marker.exists(), "a configured helper was started");
}
