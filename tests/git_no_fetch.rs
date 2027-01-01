//! A partial clone must not fetch a missing object, even on a Git too old to
//! know `GIT_NO_LAZY_FETCH`. That variable is switched off here, so only the
//! transport block is at work.

mod support;

use std::path::{Path, PathBuf};

use support::{TempDir, commit, git, init, runner};

/// A clone without blobs of a local repository, and the ID of a missing blob.
fn partial_clone(temp: &TempDir) -> (PathBuf, String) {
    let source = temp.path().join("source");
    init(&source);
    commit(&source, "a.txt", "only in the source\n");
    git(&source, &["config", "uploadpack.allowFilter", "true"]);
    let url = format!("file://{}", source.display());
    let clone = temp.path().join("clone");
    let arguments = ["clone", "--quiet", "--filter=blob:none", "--no-checkout"];
    git(temp.path(), &[&arguments[..], &[&url, "clone"]].concat());
    let blob = git(&source, &["rev-parse", "HEAD:a.txt"]);
    assert!(is_missing(&clone, &blob), "the clone holds no blob yet");
    (clone, blob)
}

fn is_missing(clone: &Path, blob: &str) -> bool {
    let listed = git(
        clone,
        &["rev-list", "--objects", "--all", "--missing=print"],
    );
    listed.lines().any(|line| line == format!("?{blob}"))
}

/// Every file below the object store.
fn objects(clone: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![clone.join(".git/objects")];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
            match entry.path() {
                path if path.is_dir() => pending.push(path),
                path => found.push(path.display().to_string()),
            }
        }
    }
    found.sort();
    found
}

#[test]
fn a_missing_object_is_not_fetched_over_any_transport() {
    let temp = TempDir::new();
    let (clone, blob) = partial_clone(&temp);
    // A repository's own policy must not lift the block.
    for key in ["protocol.allow", "protocol.file.allow"] {
        git(&clone, &["config", key, "always"]);
    }
    let before = objects(&clone);
    let old_git = runner(&clone).env("GIT_NO_LAZY_FETCH", "0");

    let output = old_git.run(&["cat-file", "-p", &blob]).unwrap();

    assert!(!output.status.success());
    let stderr = output.stderr_text();
    assert!(stderr.contains("transport 'file' not allowed"), "{stderr}");
    assert!(is_missing(&clone, &blob));
    assert_eq!(objects(&clone), before);
}

/// Shows that the clone above can fetch, so the block is what stops it.
#[test]
fn the_same_clone_fetches_without_the_runner() {
    let temp = TempDir::new();
    let (clone, blob) = partial_clone(&temp);

    let content = git(&clone, &["cat-file", "-p", &blob]);

    assert_eq!(content, "only in the source");
    assert!(!is_missing(&clone, &blob));
}
