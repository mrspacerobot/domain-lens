//! Fixtures write, so inherited variables must not send them elsewhere, for
//! example to the developer's repository when the tests run from a Git hook.

mod support;

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use support::{TempDir, commit, git, init};

const CHILD_TARGET: &str = "DOMAIN_LENS_FIXTURE_TARGET";

/// Runs only as the child of the test below.
#[test]
#[ignore = "started by fixtures_ignore_inherited_repository_variables"]
fn child_builds_a_fixture() {
    let Some(target) = env::var_os(CHILD_TARGET).map(PathBuf::from) else {
        return;
    };
    init(&target);
    commit(&target, "child.txt", "child");
    git(&target, &["config", "domain-lens.fixture", "true"]);
    git(&target, &["branch", "extra"]);
    git(&target, &["reset", "--quiet", "--hard"]);
    git(&target, &["branch", "--quiet", "-D", "extra"]);
}

#[test]
fn fixtures_ignore_inherited_repository_variables() {
    let temp = TempDir::new();
    let (victim, target) = (temp.path().join("victim"), temp.path().join("target"));
    init(&victim);
    commit(&victim, "v.txt", "v");
    let victim_git = victim.join(".git");
    let before = ["HEAD", "index", "config", "refs/heads/main"]
        .map(|file| fs::read(victim_git.join(file)).unwrap());

    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", "child_builds_a_fixture", "--ignored"])
        .env(CHILD_TARGET, &target)
        .env("GIT_DIR", &victim_git)
        .env("GIT_WORK_TREE", &victim)
        .env("GIT_COMMON_DIR", &victim_git)
        .env("GIT_INDEX_FILE", victim_git.join("index"))
        .env("GIT_OBJECT_DIRECTORY", victim_git.join("objects"))
        .output()
        .expect("the test binary starts");

    let after = ["HEAD", "index", "config", "refs/heads/main"]
        .map(|file| fs::read(victim_git.join(file)).unwrap());
    assert_eq!(after, before, "the other repository was changed");
    let report = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{report}");
    assert!(report.contains("1 passed"), "{report}");
    assert_eq!(git(&target, &["ls-files"]), "child.txt");
}
