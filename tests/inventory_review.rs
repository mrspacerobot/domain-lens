//! Regressions found in the review of the inventory.

mod support;

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use domain_lens::git::{Inventory, Label, NetChange, Undone};
use support::repo::{Repo, only, path};
use support::{git, init, isolate};

fn entry_of<'a>(inventory: &'a Inventory, name: &str) -> &'a domain_lens::git::Entry {
    let found = inventory.entries.iter().find(|entry| path(entry) == name);
    found.unwrap_or_else(|| panic!("{name} is not listed"))
}

fn labels(inventory: &Inventory) -> Vec<(&str, Vec<Label>)> {
    let entries = inventory.entries.iter();
    entries.map(|entry| (path(entry), entry.labels())).collect()
}

/// A nested repository whose configuration runs a program when Git looks at
/// its files. Returns the file that program creates.
fn plant_filter(repo: &Repo, dir: &Path) -> PathBuf {
    let marker = repo.temp.path().join("filter-ran");
    let command = format!("touch '{}'; cat", marker.display());
    git(dir, &["config", "filter.planted.clean", &command]);
    fs::write(dir.join(".git/info/attributes"), "* filter=planted\n").unwrap();
    let file = fs::File::options()
        .append(true)
        .open(dir.join("inner.txt"))
        .unwrap();
    file.set_modified(std::time::SystemTime::UNIX_EPOCH)
        .unwrap();
    marker
}

fn nested(repo: &Repo, name: &str) -> PathBuf {
    let dir = repo.dir.join(name);
    init(&dir);
    support::commit(&dir, "inner.txt", "inner\n");
    dir
}

#[test]
fn an_unregistered_nested_repository_runs_none_of_its_programs() {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    let dir = nested(&repo, "unpacked");
    let marker = plant_filter(&repo, &dir);

    let inventory = repo.list();

    assert!(!marker.exists());
    assert_eq!(path(only(&inventory)), "unpacked");
}

/// Git's test switch makes every repository look like someone else's; only the
/// outer one is declared safe.
#[test]
fn a_submodule_owned_by_someone_else_is_not_entered() {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    let dir = nested(&repo, "module");
    repo.commit(&[]);
    let marker = plant_filter(&repo, &dir);
    let config = repo.temp.path().join("global-config");
    let safe = format!("[safe]\n\tdirectory = {}\n", repo.dir.display());
    fs::write(&config, safe).unwrap();
    let git = support::runner(&repo.dir)
        .env("GIT_CONFIG_GLOBAL", &config)
        .env("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1");

    let inventory = repo.list_with(&git, &repo.head());

    assert!(!marker.exists());
    let reasons = only(&inventory).unreadable_reasons();
    assert!(reasons[0].contains("dubious ownership"), "{reasons:?}");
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

#[test]
fn a_staged_copy_does_not_take_over_an_earlier_rename() {
    let repo = Repo::new(&[("old.txt", "one\ntwo\nthree\n")]);
    let base = repo.head();
    repo.git(&["mv", "old.txt", "new.txt"]);
    repo.commit(&[]);
    fs::copy(repo.dir.join("new.txt"), repo.dir.join("copy.txt")).unwrap();
    repo.git(&["add", "copy.txt"]);

    let inventory = repo.list_with(&support::runner(&repo.dir), &base);

    assert_eq!(
        labels(&inventory),
        [
            ("copy.txt", vec![Label::Added, Label::Staged]),
            ("new.txt", vec![Label::Renamed, Label::Committed]),
        ]
    );
}

#[test]
fn a_second_rename_is_followed() {
    let repo = Repo::new(&[("old.txt", "one\ntwo\nthree\n")]);
    let base = repo.head();
    repo.git(&["mv", "old.txt", "new.txt"]);
    repo.commit(&[]);
    repo.git(&["mv", "new.txt", "newest.txt"]);

    let inventory = repo.list_with(&support::runner(&repo.dir), &base);

    let entry = only(&inventory);
    assert_eq!(path(entry), "newest.txt");
    assert!(entry.labels().contains(&Label::Renamed));
}

fn remove_object(repo: &Repo, id: &str) -> PathBuf {
    let (folder, file) = id.split_at(2);
    let object = repo.dir.join(".git/objects").join(folder).join(file);
    fs::remove_file(&object).unwrap();
    object
}

#[test]
fn an_unreadable_index_entry_says_nothing_about_head() {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    repo.write("a.txt", b"staged\n");
    repo.git(&["add", "a.txt"]);
    repo.write("a.txt", b"a\n");
    remove_object(&repo, &repo.git(&["rev-parse", ":a.txt"]));

    let inventory = repo.list();

    assert_eq!(only(&inventory).net(), NetChange::Unknown);
}

#[test]
fn a_change_only_in_head_is_still_reported_as_such() {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    let base = repo.head();
    repo.commit(&[("a.txt", "b\n")]);
    repo.write("a.txt", b"a\n");
    repo.git(&["add", "a.txt"]);

    let inventory = repo.list_with(&support::runner(&repo.dir), &base);

    assert_eq!(only(&inventory).net(), NetChange::Same(Undone::InCommits));
}

#[test]
fn a_conflicted_submodule_that_was_never_checked_out_is_not_deleted() {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    let ids: Vec<String> = ["one\n", "two\n", "three\n"]
        .iter()
        .map(|content| {
            repo.commit(&[("a.txt", content)]);
            repo.git(&["rev-parse", "HEAD"])
        })
        .collect();
    let gitlink = |id: &str| format!("160000,{id},module");
    repo.git(&["update-index", "--add", "--cacheinfo", &gitlink(&ids[0])]);
    repo.commit_index("module");
    fs::create_dir(repo.dir.join("module")).unwrap();
    let stages: String = ids
        .iter()
        .zip(1..)
        .map(|(id, stage)| format!("160000 {id} {stage}\tmodule\n"))
        .collect();
    let mut command = Command::new("git");
    command.current_dir(&repo.dir).stdin(Stdio::piped());
    let mut child = isolate(command.args(["update-index", "--index-info"]))
        .spawn()
        .unwrap();
    let removal = format!("0 {} 0\tmodule\n{stages}", "0".repeat(40));
    child
        .stdin
        .take()
        .unwrap()
        .write_all(removal.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());

    let inventory = repo.list();

    let labels = only(&inventory).labels();
    assert!(labels.contains(&Label::Conflicted), "{labels:?}");
    assert!(!labels.contains(&Label::Deleted), "{labels:?}");
}

#[test]
fn a_submodule_that_cannot_be_entered_stays_listed() {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    let dir = nested(&repo, "module");
    repo.commit(&[]);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
    assert!(
        fs::read_dir(&dir).is_err(),
        "run the tests as an ordinary user"
    );

    let inventory = repo.list();

    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        entry_of(&inventory, "module")
            .labels()
            .contains(&Label::Unreadable)
    );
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
///
/// Reads single bytes: the `head` of macOS takes more input than it prints, and
/// then Git and the filter wait for each other forever.
const REFUSING_FILTER: &str = r#"#!/bin/sh
packet() {
    length=$(receive 4)
    [ -n "$length" ] || exit 0
    [ "$length" != 0000 ] || return 1
    receive $((0x$length - 4)) >/dev/null
}
section() { while packet; do :; done; }
receive() { dd bs=1 count="$1" 2>/dev/null; }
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

/// Cuts a stored object short, so that its header still reads.
fn truncate_object(repo: &Repo, id: &str) {
    let (folder, file) = id.split_at(2);
    let object = repo.dir.join(".git/objects").join(folder).join(file);
    let bytes = fs::read(&object).unwrap();
    fs::set_permissions(&object, fs::Permissions::from_mode(0o644)).unwrap();
    fs::write(object, &bytes[..bytes.len() / 2]).unwrap();
}

#[test]
fn a_damaged_object_only_makes_its_own_file_unreadable() {
    let long: String = (0..2000).map(|line| format!("{line}\n")).collect();
    let repo = Repo::new(&[("a.txt", &long), ("b.txt", "b\n")]);
    let base = repo.head();
    repo.commit(&[("a.txt", "a2\n"), ("b.txt", "b2\n")]);
    truncate_object(&repo, &repo.git(&["rev-parse", "HEAD~1:a.txt"]));

    let inventory = repo.list_with(&support::runner(&repo.dir), &base);

    let unreadable: Vec<_> = inventory
        .entries
        .iter()
        .map(|entry| (path(entry), entry.labels().contains(&Label::Unreadable)))
        .collect();
    assert_eq!(unreadable, [("a.txt", true), ("b.txt", false)]);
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

#[test]
fn unexamined_content_is_not_claimed_to_be_text_or_binary() {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    nested(&repo, "module");
    repo.write("large.txt", "x".repeat(9 * 1024 * 1024).as_bytes());

    let inventory = repo.list();

    for name in ["large.txt", "module"] {
        let state = entry_of(&inventory, name).state();
        let json = serde_json::to_string(state).unwrap();
        assert!(
            json.contains("\"content\":\"not_examined\""),
            "{name}: {json}"
        );
    }
    assert!(
        entry_of(&inventory, "large.txt")
            .labels()
            .contains(&Label::TooLarge)
    );
    assert!(
        !entry_of(&inventory, "module")
            .labels()
            .contains(&Label::TooLarge)
    );
}

#[test]
fn a_directory_with_a_broken_git_directory_is_not_read_as_the_outer_one() {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    let dir = nested(&repo, "module");
    repo.commit(&[]);
    fs::remove_dir_all(dir.join(".git")).unwrap();
    fs::create_dir(dir.join(".git")).unwrap();

    let inventory = repo.list();

    let reasons = entry_of(&inventory, "module").unreadable_reasons();
    assert!(reasons[0].contains("not valid"), "{reasons:?}");
}

#[test]
fn a_repository_without_a_commit_has_no_made_up_id() {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    let dir = repo.dir.join("empty");
    init(&dir);
    fs::write(dir.join("HEAD"), "not a commit\n").unwrap();

    let inventory = repo.list();

    let reasons = only(&inventory).unreadable_reasons();
    assert!(
        reasons[0].contains("cannot read the repository"),
        "{reasons:?}"
    );
}

/// Removes a submodule from the index and leaves its edited files.
#[test]
fn a_submodule_removed_from_the_index_is_not_claimed_to_match() {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    let dir = nested(&repo, "lib");
    repo.commit(&[]);
    fs::write(dir.join("inner.txt"), "edited\n").unwrap();
    repo.git(&["rm", "--cached", "--quiet", "lib"]);

    let inventory = repo.list();

    let entry = only(&inventory);
    assert_eq!(entry.net(), NetChange::Unknown);
    let reasons = entry.unreadable_reasons();
    assert!(reasons[0].contains("not checked"), "{reasons:?}");
}

/// The base path, listed path and whether it is in `HEAD` and the index.
fn held(inventory: &Inventory) -> Vec<(Option<&str>, &str)> {
    let entries = inventory.entries.iter();
    entries
        .map(|entry| {
            let base = entry.state().base().path();
            let base = base.map(|path| path.portable().unwrap().as_str());
            (base, path(entry))
        })
        .collect()
}

/// `b` is in `HEAD` and in the index, so it stays the same file whatever it
/// holds, as in `git status`: `c` is new and `x` is deleted.
#[test]
fn a_path_that_stays_is_the_same_file_after_another_is_moved_onto_it() {
    let repo = Repo::new(&[("a", "a1\na2\na3\n"), ("x", "x1\nx2\nx3\n")]);
    let base = repo.head();
    repo.git(&["mv", "a", "b"]);
    repo.commit(&[]);
    repo.git(&["mv", "b", "c"]);
    repo.git(&["mv", "x", "b"]);

    let inventory = repo.list_with(&support::runner(&repo.dir), &base);

    assert_eq!(
        held(&inventory),
        [(Some("a"), "b"), (None, "c"), (Some("x"), "x")]
    );
}

#[test]
fn a_new_file_at_a_name_moved_from_is_the_file_that_left_it() {
    let repo = Repo::new(&[("a", "a1\na2\na3\n"), ("x", "x1\nx2\nx3\n")]);
    let base = repo.head();
    repo.git(&["mv", "a", "b"]);
    repo.commit(&[]);
    repo.git(&["mv", "b", "c"]);
    repo.git(&["mv", "x", "b"]);
    repo.write("x", b"new\n");

    let inventory = repo.list_with(&support::runner(&repo.dir), &base);

    assert_eq!(
        held(&inventory),
        [(Some("a"), "b"), (None, "c"), (Some("x"), "x")]
    );
    assert!(
        entry_of(&inventory, "x")
            .labels()
            .contains(&Label::Untracked)
    );
}

/// The edit makes `c` more like `z`, which is gone by then.
#[test]
fn a_moved_file_stays_itself_when_it_comes_to_resemble_another() {
    let lines = |last: &str| format!("one\ntwo\nthree\nfour\nfive\n{last}\n");
    let (b, z) = (lines("b"), lines("z"));
    let repo = Repo::new(&[("b", &b), ("z", &z)]);
    repo.git(&["mv", "b", "c"]);
    fs::remove_file(repo.dir.join("z")).unwrap();
    repo.write("c", z.as_bytes());

    let inventory = repo.list();

    assert_eq!(held(&inventory), [(Some("b"), "c"), (Some("z"), "z")]);
}
