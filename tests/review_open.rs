mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use domain_lens::git::ContextError;
use domain_lens::review::{
    BaselineStatus, OpenRequest, OpenedReview, ReviewError, SelectionError, SelectionStatus,
    StaleBaseline, open_review,
};
use sha2::{Digest, Sha256};
use support::{TempDir, commit, git, init, runner, wrapper};

/// Branch `feature/x`, one commit ahead of `main`, and an empty state directory.
struct Fixture {
    temp: TempDir,
    repo: PathBuf,
    base: String,
}

impl Fixture {
    fn new() -> Self {
        let temp = TempDir::new();
        let repo = temp.path().join("repo");
        init(&repo);
        let base = commit(&repo, "a.txt", "a");
        git(&repo, &["checkout", "--quiet", "-b", "feature/x"]);
        commit(&repo, "f.txt", "f");
        Self { temp, repo, base }
    }

    fn state(&self) -> PathBuf {
        self.temp.path().join("state")
    }

    fn open_in(&self, dir: &Path, target: Option<&str>) -> Result<OpenedReview, ReviewError> {
        self.request(dir, target, false)
    }

    fn open(&self, target: Option<&str>) -> Result<OpenedReview, ReviewError> {
        self.request(&self.repo, target, false)
    }

    fn reset(&self) -> Result<OpenedReview, ReviewError> {
        self.request(&self.repo, None, true)
    }

    fn request(
        &self,
        dir: &Path,
        target: Option<&str>,
        reset_base: bool,
    ) -> Result<OpenedReview, ReviewError> {
        let state = self.state();
        let request = OpenRequest {
            target,
            reset_base,
            state_dir: Some(&state),
        };
        open_review(&runner(dir), request)
    }

    /// Adds a commit to `main` and returns to the branch.
    fn advance_main(&self) -> String {
        git(&self.repo, &["checkout", "--quiet", "main"]);
        let head = commit(&self.repo, "m.txt", "m");
        git(&self.repo, &["checkout", "--quiet", "feature/x"]);
        head
    }

    /// Opens the stored selection with a `git` stand-in running `after`.
    fn reopen_after(&self, after: &str) -> Result<OpenedReview, ReviewError> {
        let state = self.state();
        let program = wrapper(self.temp.path(), after);
        let request = OpenRequest {
            state_dir: Some(&state),
            ..OpenRequest::default()
        };
        open_review(&runner(&self.repo).program(program), request)
    }

    fn selection_files(&self) -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(self.state().join("selections")) else {
            return Vec::new();
        };
        let mut files: Vec<_> = entries.map(|entry| entry.unwrap().path()).collect();
        files.sort();
        files
    }
}

fn base_of(review: &OpenedReview) -> &str {
    review.context.resolved_baseline.as_str()
}

#[test]
fn a_chosen_target_is_reused_with_the_same_context() {
    let fixture = Fixture::new();

    let first = fixture.open(Some("main")).unwrap();
    let again = fixture.open(None).unwrap();

    assert_eq!(base_of(&first), fixture.base);
    assert_eq!(first.selection, SelectionStatus::Saved);
    assert_eq!(again.selection, SelectionStatus::Reused);
    assert_eq!(again.baseline, BaselineStatus::Current);
    assert_eq!(again.context, first.context);
}

#[test]
fn nothing_is_guessed_without_a_selection() {
    let fixture = Fixture::new();

    let error = fixture.open(None).unwrap_err();

    assert!(matches!(&error, ReviewError::NoSelection { branch } if branch == "feature/x"));
    assert!(error.to_string().contains("--target"));
    assert!(fixture.selection_files().is_empty());
}

#[test]
fn an_invalid_target_leaves_the_selection_alone() {
    let fixture = Fixture::new();
    fixture.open(Some("main")).unwrap();
    let file = &fixture.selection_files()[0];
    let before = fs::read(file).unwrap();

    for target in ["nope", "--all"] {
        let error = fixture.open(Some(target)).unwrap_err();
        assert!(matches!(
            error,
            ReviewError::Context(ContextError::InvalidTarget { .. })
        ));
    }

    assert_eq!(fs::read(file).unwrap(), before);
}

#[test]
fn advancing_head_or_the_target_keeps_the_base() {
    let fixture = Fixture::new();
    let first = fixture.open(Some("main")).unwrap();

    let head = commit(&fixture.repo, "g.txt", "g");
    fixture.advance_main();
    let later = fixture.open(None).unwrap();

    assert_eq!(later.head.as_str(), head);
    assert_eq!(later.baseline, BaselineStatus::Current);
    assert_eq!(later.context, first.context);
}

#[test]
fn a_merged_target_offers_a_new_base_that_only_a_reset_adopts() {
    let fixture = Fixture::new();
    let first = fixture.open(Some("main")).unwrap();
    let main = fixture.advance_main();
    git(&fixture.repo, &["merge", "--quiet", "--no-edit", "main"]);

    let kept = fixture.open(Some("main")).unwrap();
    assert_eq!(base_of(&kept), fixture.base);
    assert_eq!(kept.baseline.clone(), {
        let id = domain_lens::model::review::CommitId::new(main.clone()).unwrap();
        BaselineStatus::Changed(id)
    });

    let reset = fixture.reset().unwrap();
    assert_eq!(base_of(&reset), main);
    assert_ne!(reset.context.context_id, first.context.context_id);
    assert!(matches!(reset.selection, SelectionStatus::Replaced { .. }));
    assert_eq!(base_of(&fixture.open(None).unwrap()), main);
}

#[test]
fn a_different_target_replaces_the_selection() {
    let fixture = Fixture::new();
    fixture.open(Some("main")).unwrap();
    let head = git(&fixture.repo, &["rev-parse", "HEAD"]);
    git(&fixture.repo, &["branch", "release"]);

    let review = fixture.open(Some("release")).unwrap();

    assert_eq!(base_of(&review), head);
    let SelectionStatus::Replaced { target, baseline } = review.selection else {
        panic!("{:?}", review.selection);
    };
    assert_eq!(target.as_str(), "main");
    assert_eq!(baseline.as_str(), fixture.base);
}

#[test]
fn a_deleted_target_keeps_the_stored_base_unchecked() {
    let fixture = Fixture::new();
    fixture.open(Some("main")).unwrap();
    git(&fixture.repo, &["branch", "--quiet", "-D", "main"]);

    let review = fixture.open(None).unwrap();

    assert_eq!(base_of(&review), fixture.base);
    assert!(matches!(review.baseline, BaselineStatus::Unchecked(_)));
}

#[test]
fn a_base_outside_head_requires_a_reset() {
    let fixture = Fixture::new();
    let main = fixture.advance_main();
    git(&fixture.repo, &["merge", "--quiet", "--no-edit", "main"]);
    assert_eq!(base_of(&fixture.open(Some("main")).unwrap()), main);
    // Drop the merge, so the stored base is no longer part of the branch.
    git(&fixture.repo, &["reset", "--quiet", "--hard", "HEAD^"]);

    let error = fixture.open(None).unwrap_err();

    assert!(matches!(
        error,
        ReviewError::StaleBaseline {
            problem: StaleBaseline::NotAnAncestor,
            ..
        }
    ));
    assert!(error.to_string().contains("--reset-base"));
    assert_eq!(base_of(&fixture.reset().unwrap()), fixture.base);
}

#[test]
fn a_missing_base_requires_a_reset() {
    let fixture = Fixture::new();
    fixture.open(Some("main")).unwrap();
    let file = fixture.selection_files().remove(0);
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace(&fixture.base, &"1".repeat(40))).unwrap();

    let error = fixture.open(None).unwrap_err();

    assert!(matches!(
        error,
        ReviewError::StaleBaseline {
            problem: StaleBaseline::Missing,
            ..
        }
    ));
}

#[test]
fn worktrees_and_branches_keep_separate_selections() {
    let fixture = Fixture::new();
    let other = fixture.temp.path().join("other tree");
    let path = other.to_str().unwrap();
    git(
        &fixture.repo,
        &["worktree", "add", "--quiet", "-b", "task", path, "main"],
    );
    let first = fixture.open(Some("main")).unwrap();

    let error = fixture.open_in(&other, None).unwrap_err();
    assert!(matches!(error, ReviewError::NoSelection { .. }));
    let second = fixture.open_in(&other, Some("feature/x")).unwrap();

    assert_eq!(first.context.repository, second.context.repository);
    assert_ne!(first.context.context_id, second.context.context_id);
    assert_eq!(fixture.selection_files().len(), 2);
    assert_eq!(fixture.open(None).unwrap().context, first.context);
    git(&fixture.repo, &["checkout", "--quiet", "-b", "feature/y"]);
    let error = fixture.open(None).unwrap_err();
    assert!(matches!(error, ReviewError::NoSelection { .. }));
}

#[test]
fn detached_head_needs_a_target_every_time_and_stores_nothing() {
    let fixture = Fixture::new();
    git(&fixture.repo, &["checkout", "--quiet", "--detach"]);

    let review = fixture.open(Some("main")).unwrap();
    let error = fixture.open(None).unwrap_err();

    assert_eq!(base_of(&review), fixture.base);
    assert_eq!(review.selection, SelectionStatus::NotStored);
    assert!(matches!(error, ReviewError::DetachedNeedsTarget));
    assert!(!fixture.state().exists());
}

#[test]
fn the_selection_file_is_private_and_opening_leaves_the_repository_alone() {
    let fixture = Fixture::new();
    fs::write(fixture.repo.join("new.txt"), "untracked").unwrap();
    let index = fs::read(fixture.repo.join(".git/index")).unwrap();
    let head = git(&fixture.repo, &["rev-parse", "HEAD"]);

    fixture.open(Some("main")).unwrap();
    fixture.open(None).unwrap();

    assert_eq!(fs::read(fixture.repo.join(".git/index")).unwrap(), index);
    assert_eq!(git(&fixture.repo, &["rev-parse", "HEAD"]), head);
    assert_eq!(git(&fixture.repo, &["status", "--porcelain"]), "?? new.txt");
    let files = fixture.selection_files();
    assert_eq!(files.len(), 1, "no temporary file is left");
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&files[0]), 0o600);
    assert_eq!(mode(&fixture.state().join("selections")), 0o700);
    let name = files[0].file_stem().unwrap().to_str().unwrap();
    assert!(name.len() == 64 && name.bytes().all(|byte| byte.is_ascii_hexdigit()));
}

#[test]
fn an_unreadable_selection_is_reported_and_kept() {
    let fixture = Fixture::new();
    fixture.open(Some("main")).unwrap();
    let file = fixture.selection_files().remove(0);
    let valid = fs::read_to_string(&file).unwrap();
    let unsupported = valid.replace("\"schema_version\": 1", "\"schema_version\": 2");

    for content in ["not json", "", unsupported.as_str()] {
        fs::write(&file, content).unwrap();
        for attempt in [
            fixture.open(None),
            fixture.open(Some("main")),
            fixture.reset(),
        ] {
            let error = attempt.unwrap_err();
            assert!(matches!(
                error,
                ReviewError::Selection(SelectionError::Corrupt { .. })
            ));
        }
        assert_eq!(fs::read_to_string(&file).unwrap(), content);
    }
}

#[test]
fn a_selection_for_another_identity_is_reported_and_kept() {
    let fixture = Fixture::new();
    fixture.open(Some("main")).unwrap();
    let file = fixture.selection_files().remove(0);
    let text = fs::read_to_string(&file).unwrap();
    let moved = text.replace("\"feature/x\"", "\"feature/other\"");
    fs::write(&file, &moved).unwrap();

    let error = fixture.open(Some("main")).unwrap_err();

    assert!(matches!(
        error,
        ReviewError::Selection(SelectionError::Mismatch { .. })
    ));
    assert_eq!(fs::read_to_string(&file).unwrap(), moved);
}

#[test]
fn the_context_id_follows_the_documented_encoding() {
    let fixture = Fixture::new();
    let context = fixture.open(Some("main")).unwrap().context;
    let fields = [
        "domain-lens context v1",
        context.repository.common_dir.as_str(),
        context.worktree.root.as_str(),
        "named",
        "feature/x",
        "main",
        &fixture.base,
    ];
    let mut bytes = Vec::new();
    for field in fields {
        bytes.extend((field.len() as u64).to_be_bytes());
        bytes.extend(field.as_bytes());
    }
    let expected: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();

    assert_eq!(context.context_id.as_str(), expected);
}

#[test]
fn a_failing_merge_base_check_keeps_the_stored_base_unchecked() {
    let fixture = Fixture::new();
    fixture.open(Some("main")).unwrap();

    let after = "case \"$*\" in *'merge-base --all'*) echo boom >&2; status=128;; esac";
    let review = fixture
        .reopen_after(after)
        .expect("the stored base is usable");

    assert_eq!(base_of(&review), fixture.base);
    let BaselineStatus::Unchecked(reason) = review.baseline else {
        panic!("{:?}", review.baseline);
    };
    assert!(reason.contains("boom"), "{reason}");
}

#[test]
fn git_that_cannot_be_started_is_still_fatal() {
    let fixture = Fixture::new();
    fixture.open(Some("main")).unwrap();

    // The stand-in removes itself just before the optional check.
    let error = fixture
        .reopen_after("case \"$*\" in *--is-ancestor*) rm \"$0\";; esac")
        .unwrap_err();

    assert!(error.to_string().contains("not installed"), "{error}");
}

/// The new file is in place once renamed, so a later sync cannot undo the save.
#[test]
fn a_directory_that_cannot_be_synced_does_not_fail_the_save() {
    let fixture = Fixture::new();
    let selections = fixture.state().join("selections");
    fs::create_dir_all(&selections).unwrap();
    let permissions = |mode| fs::set_permissions(&selections, fs::Permissions::from_mode(mode));
    // Files can be created and renamed, but the directory cannot be opened.
    permissions(0o300).unwrap();

    let saved = fixture.open(Some("main"));
    permissions(0o700).unwrap();

    assert_eq!(saved.unwrap().selection, SelectionStatus::Saved);
    assert_eq!(
        fixture.open(None).unwrap().selection,
        SelectionStatus::Reused
    );
}
