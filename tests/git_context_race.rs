//! A branch switch between two of discovery's commands, made to happen by a
//! `git` stand-in that switches right after a chosen command.

mod support;

use std::path::PathBuf;

use domain_lens::git::{ContextError, Workspace, discover};
use domain_lens::model::review::BranchState;
use support::{TempDir, commit, git, init, runner, wrapper};

/// `main` and `other`, one commit apart.
struct Fixture {
    temp: TempDir,
    repo: PathBuf,
    main: String,
    other: String,
}

impl Fixture {
    fn new(init_arguments: &[&str]) -> Self {
        let temp = TempDir::new();
        let repo = temp.path().join("repo");
        init(&repo);
        if !init_arguments.is_empty() {
            std::fs::remove_dir_all(repo.join(".git")).unwrap();
            git(&repo, init_arguments);
        }
        let main = commit(&repo, "a.txt", "a");
        git(&repo, &["checkout", "--quiet", "-b", "other"]);
        let other = commit(&repo, "b.txt", "b");
        git(&repo, &["checkout", "--quiet", "main"]);
        Self {
            temp,
            repo,
            main,
            other,
        }
    }

    fn discover(&self, after: &str) -> Result<Workspace, ContextError> {
        let program = wrapper(self.temp.path(), after);
        discover(&runner(&self.repo).program(program))
    }

    /// Runs `switch` once, after the first command whose arguments hold `word`.
    fn once(&self, word: &str, switch: &str) -> String {
        let marker = self.temp.path().join(format!("done-{word}"));
        format!(
            "case \"$*\" in *{word}*) if [ ! -e '{marker}' ]; then : > '{marker}'; \
             git {switch}; fi;; esac",
            marker = marker.display()
        )
    }

    /// The branch and `HEAD` must have been true at the same moment.
    fn assert_consistent(&self, workspace: &Workspace) {
        let head = workspace.head.as_str();
        match &workspace.worktree.branch {
            BranchState::Named { name } if name.as_str() == "main" => assert_eq!(head, self.main),
            BranchState::Named { .. } => assert_eq!(head, self.other),
            // Only `main`'s commit is ever checked out detached.
            BranchState::Detached {} => assert_eq!(head, self.main),
        }
    }
}

#[test]
fn a_switch_after_reading_the_branch_does_not_mix_branches() {
    let fixture = Fixture::new(&[]);

    let after = fixture.once("symbolic-ref", "checkout --quiet other");
    let workspace = fixture.discover(&after).unwrap();

    fixture.assert_consistent(&workspace);
}

#[test]
fn a_switch_while_detached_does_not_mix_states() {
    let formats: [&[&str]; 2] = [
        &[],
        &[
            "init",
            "--quiet",
            "--initial-branch=main",
            "--ref-format=reftable",
        ],
    ];
    for format in formats {
        let fixture = Fixture::new(format);
        git(&fixture.repo, &["checkout", "--quiet", "--detach"]);

        let after = fixture.once("symbolic-ref", "checkout --quiet other");
        let workspace = fixture.discover(&after).unwrap();

        fixture.assert_consistent(&workspace);
    }
}

/// `HEAD` reads as detached both before and after, but not while it is resolved.
#[test]
fn switching_away_and_back_while_detached_is_noticed() {
    let fixture = Fixture::new(&[]);
    git(&fixture.repo, &["checkout", "--quiet", "--detach"]);
    let back = format!("checkout --quiet --detach {}", fixture.main);

    let after = format!(
        "{}\n{}",
        fixture.once("symbolic-ref", "checkout --quiet other"),
        fixture.once("verify", &back)
    );
    let workspace = fixture.discover(&after).unwrap();

    fixture.assert_consistent(&workspace);
}

#[test]
fn a_head_that_keeps_moving_is_reported() {
    let fixture = Fixture::new(&[]);
    let after = "case \"$*\" in *symbolic-ref*) \
                 git checkout --quiet other && git checkout --quiet main;; esac";

    let error = fixture.discover(after).unwrap_err();

    assert!(error.to_string().contains("kept changing"), "{error}");
}
