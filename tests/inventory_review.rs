//! Regressions found in the review of the inventory.

mod support;

use std::fs;
use std::path::{Path, PathBuf};

use domain_lens::git::{Inventory, Label, NetChange};
use support::repo::{Repo, only, path};

fn entry_of<'a>(inventory: &'a Inventory, name: &str) -> &'a domain_lens::git::Entry {
    let found = inventory.entries.iter().find(|entry| path(entry) == name);
    found.unwrap_or_else(|| panic!("{name} is not listed"))
}

#[test]
fn an_untouched_crlf_file_is_not_reported_as_unstaged() {
    let repo = Repo::new(&[("f.txt", "one\ntwo\n")]);
    let base = repo.head();
    repo.commit(&[("f.txt", "one\r\ntwo\r\n")]);
    repo.git(&["config", "core.autocrlf", "true"]);
    repo.touch("f.txt");

    let inventory = repo.list_with(&support::runner(&repo.dir), &base);

    let entry = only(&inventory);
    assert_eq!(entry.labels(), [Label::Modified, Label::Committed]);
    assert_eq!(entry.net(), NetChange::Differs);
}

/// A repository where `*.f` files go through a filter named `probe`.
fn with_attributes(attributes: &str) -> Repo {
    let repo = Repo::new(&[(".gitattributes", attributes)]);
    repo.commit(&[("a.f", "quiet\n")]);
    repo
}

fn assert_unreadable(repo: &Repo, needle: &str) {
    repo.write("a.f", b"edited\n");

    let inventory = repo.list();

    let reasons = entry_of(&inventory, "a.f").unreadable_reasons();
    assert!(reasons.iter().any(|r| r.contains(needle)), "{reasons:?}");
}

#[test]
fn a_process_filter_that_cannot_start_makes_the_file_unreadable() {
    let repo = with_attributes("*.f filter=probe\n");
    repo.git(&["config", "filter.probe.process", "/nonexistent/filter"]);

    assert_unreadable(&repo, "/nonexistent/filter");
}

/// The long-running filter protocol, answering every file with an error. Git
/// prints nothing for that unless the filter is required.
const REFUSING_FILTER: &str = r#"#!/bin/sh
packet() {
    length=$(head -c 4)
    [ -n "$length" ] || exit 0
    [ "$length" != 0000 ] || return 1
    head -c $((0x$length - 4)) >/dev/null
}
section() { while packet; do :; done; }
send() { printf '%04x%s\n' $((${#1} + 5)) "$1"; }
section
send git-filter-server
send version=2
printf 0000
section
send capability=clean
printf 0000
while :; do
    section
    section
    send status=error
    printf 0000
done
"#;

#[test]
fn a_process_filter_that_refuses_a_file_makes_it_unreadable() {
    let repo = with_attributes("*.f filter=probe\n");
    let script = repo.temp.path().join("refuse.sh");
    fs::write(&script, REFUSING_FILTER).unwrap();
    let command = format!("sh '{}'", script.display());
    repo.git(&["config", "filter.probe.process", &command]);

    assert_unreadable(&repo, "probe");
}

#[test]
fn a_failing_encoding_makes_the_file_unreadable() {
    let repo = Repo::new(&[("a.f", "quiet\n")]);
    let attributes = repo.dir.join(".git/info/attributes");
    fs::write(attributes, "*.f working-tree-encoding=UTF-32\n").unwrap();

    assert_unreadable(&repo, "UTF-32");
}

#[test]
fn attributes_missing_on_disk_are_read_from_the_index() {
    for staged_only in [false, true] {
        let repo = Repo::new(&[("a.f", "QUIET\n")]);
        repo.git(&["config", "filter.probe.clean", "tr a-z A-Z"]);
        repo.write(".gitattributes", b"*.f filter=probe\n");
        repo.git(&["add", ".gitattributes"]);
        if !staged_only {
            repo.commit_index("attributes");
        }
        fs::remove_file(repo.dir.join(".gitattributes")).unwrap();
        repo.write("a.f", b"quiet\n");
        // Otherwise Git may compare the content itself and report no change.
        repo.touch("a.f");

        let inventory = repo.list();

        let names: Vec<_> = inventory.entries.iter().map(path).collect();
        assert_eq!(names, [".gitattributes"], "staged only: {staged_only}");
    }
}

#[test]
fn listing_leaves_the_index_and_objects_alone() {
    let repo = Repo::new(&[("a.txt", "a\n"), ("b.txt", "b\n")]);
    repo.git(&["update-index", "--split-index"]);
    repo.git(&["config", "core.splitIndex", "true"]);
    repo.git(&["update-index", "--assume-unchanged", "a.txt"]);
    repo.write("a.txt", b"edited\n");
    repo.write("b.txt", b"edited\n");
    repo.write("new\nline.txt", b"new\n");
    let before = snapshot(&repo.dir.join(".git"));

    let inventory = repo.list();

    assert_eq!(snapshot(&repo.dir.join(".git")), before);
    assert_eq!(inventory.entries.len(), 3);
}

/// Every file below `dir` with its content.
fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(snapshot(&path));
        } else {
            files.push((path.clone(), fs::read(&path).unwrap()));
        }
    }
    files.sort();
    files
}
