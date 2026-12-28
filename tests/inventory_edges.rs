//! Cases that need their own repository: unreadable and vanishing files,
//! conversions, limits and settings.

mod support;

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;

use domain_lens::git::{CONTENT_LIMIT, Label, NetChange, inventory};
use domain_lens::model::review::{CommitId, ContentKind, InventoryPath, Stage};
use support::repo::{Repo, make_unreadable, only, path};
use support::{TempDir, commit, git, init, runner, wrapper};

#[test]
fn an_unchanged_worktree_has_no_entries() {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    repo.touch("a.txt");

    assert!(repo.list().entries.is_empty());
}

#[test]
fn an_unreadable_file_is_listed_with_the_reason() {
    let repo = Repo::new(&[("a.txt", "a\n"), ("b.txt", "b\n")]);
    make_unreadable(&repo.dir.join("a.txt"));
    repo.write("untracked.txt", b"new\n");
    make_unreadable(&repo.dir.join("untracked.txt"));
    repo.write("b.txt", b"edited\n");

    let inventory = repo.list();

    let found: Vec<_> = inventory
        .entries
        .iter()
        .map(|entry| (path(entry), entry.net(), entry.unreadable_reasons()))
        .collect();
    assert_eq!(found.len(), 3, "{found:?}");
    for (name, net, reasons) in [&found[0], &found[2]] {
        assert_eq!(*net, NetChange::Unknown, "{name}");
        assert!(reasons[0].contains("Permission denied"), "{reasons:?}");
    }
    assert!(inventory.entries[1].labels().contains(&Label::Modified));
}

#[test]
fn a_file_that_vanishes_while_listing_does_not_stop_it() {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    repo.write("short-lived.txt", b"x\n");
    repo.write("kept.txt", b"y\n");
    let after = format!(
        "case \"$*\" in *--others*) rm -f '{}';; esac",
        repo.dir.join("short-lived.txt").display()
    );
    let git = runner(&repo.dir).program(wrapper(repo.temp.path(), &after));

    let inventory = repo.list_with(&git, &repo.head());

    assert_eq!(path(only(&inventory)), "kept.txt");
}

/// Stores files in upper case, as a stand-in for Git LFS and the like.
fn repository_with_filter(required: &str) -> Repo {
    let repo = Repo::new(&[(".gitattributes", "*.up filter=upper\n")]);
    repo.git(&["config", "filter.upper.clean", "tr a-z A-Z"]);
    repo.git(&["config", "filter.upper.required", required]);
    repo.commit(&[("a.up", "shout\n"), ("b.up", "louder\n"), ("c.txt", "c\n")]);
    repo
}

#[test]
fn clean_filters_apply_to_working_files() {
    let repo = repository_with_filter("false");
    repo.touch("a.up");

    assert!(repo.list().entries.is_empty());

    repo.write("b.up", b"something else\n");
    assert_eq!(path(only(&repo.list())), "b.up");
}

#[test]
fn a_failing_filter_makes_only_its_files_unreadable() {
    for required in ["true", "false"] {
        let repo = repository_with_filter(required);
        repo.git(&["config", "filter.upper.clean", "exit 3"]);
        repo.write("a.up", b"other\n");
        repo.write("c.txt", b"edited\n");

        let inventory = repo.list();

        let found: Vec<_> = inventory
            .entries
            .iter()
            .map(|entry| (path(entry), entry.labels().contains(&Label::Unreadable)))
            .collect();
        assert!(found.contains(&("a.up", true)), "{required}: {found:?}");
        assert!(found.contains(&("c.txt", false)), "{required}: {found:?}");
        let failed = inventory
            .entries
            .iter()
            .find(|e| path(e) == "a.up")
            .unwrap();
        assert!(failed.unreadable_reasons()[0].contains("filter"));
    }
}

#[test]
fn converted_line_endings_are_not_changes() {
    let repo = Repo::new(&[("lf.txt", "one\ntwo\n"), ("crlf.txt", "one\r\ntwo\r\n")]);
    repo.git(&["config", "core.autocrlf", "true"]);
    repo.write("lf.txt", b"one\r\ntwo\r\n");
    repo.touch("crlf.txt");

    assert!(repo.list().entries.is_empty());
}

/// Git keeps CRLF only for a path that has it in the index. Once removed from
/// there, adding the file again would convert it.
#[test]
fn a_crlf_file_removed_from_the_index_is_read_as_adding_it_would_store_it() {
    let repo = Repo::new(&[("crlf.txt", "one\r\ntwo\r\n")]);
    repo.git(&["config", "core.autocrlf", "true"]);
    repo.git(&["rm", "--quiet", "--cached", "crlf.txt"]);

    let inventory = repo.list();

    let labels = only(&inventory).labels();
    assert_eq!(labels, [Label::Modified, Label::Untracked, Label::Staged]);
}

#[test]
fn files_behind_a_symlinked_directory_are_deleted() {
    let repo = Repo::new(&[("dir/a.txt", "a\n")]);
    fs::rename(repo.dir.join("dir"), repo.dir.join("moved")).unwrap();
    symlink("moved", repo.dir.join("dir")).unwrap();

    let inventory = repo.list();

    let found: Vec<_> = inventory
        .entries
        .iter()
        .map(|entry| (path(entry), entry.labels()[0]))
        .collect();
    assert_eq!(
        found,
        [
            ("dir", Label::Added),
            ("dir/a.txt", Label::Deleted),
            ("moved/a.txt", Label::Added),
        ]
    );
}

#[test]
fn ignored_executable_bits_are_not_changes() {
    let repo = Repo::new(&[("a.sh", "a\n")]);
    repo.git(&["config", "core.fileMode", "false"]);
    let executable = fs::Permissions::from_mode(0o755);
    fs::set_permissions(repo.dir.join("a.sh"), executable).unwrap();

    assert!(repo.list().entries.is_empty());
}

#[test]
fn content_over_the_limit_is_listed_without_being_examined() {
    let large = "x".repeat(CONTENT_LIMIT + 1);
    let repo = Repo::new(&[("stored.txt", &large)]);
    let base = repo.head();
    repo.write("stored.txt", format!("{large}y").as_bytes());
    repo.write("new.txt", large.as_bytes());

    let inventory = repo.list_with(&runner(&repo.dir), &base);

    assert_eq!(inventory.entries.len(), 2);
    for entry in &inventory.entries {
        assert!(entry.labels().contains(&Label::TooLarge));
        assert!(!entry.labels().contains(&Label::Binary));
        let file = entry.state().worktree().file().unwrap();
        assert_eq!(file.content, ContentKind::NotExamined);
    }
}

#[test]
fn a_blob_that_is_gone_is_unreadable() {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    let base = repo.head();
    repo.commit(&[("a.txt", "b\n")]);
    let blob = repo.git(&["rev-parse", "HEAD~1:a.txt"]);
    let (folder, file) = blob.split_at(2);
    fs::remove_file(repo.dir.join(".git/objects").join(folder).join(file)).unwrap();

    let inventory = repo.list_with(&runner(&repo.dir), &base);

    let entry = only(&inventory);
    assert!(matches!(entry.state().base(), Stage::Unreadable { .. }));
    assert_eq!(entry.net(), NetChange::Unknown);
}

/// An unrelated pair of files must not be needed for a path to be findable.
#[test]
fn both_names_of_a_rename_are_findable() {
    let repo = Repo::new(&[("old.txt", "one\ntwo\nthree\n")]);
    repo.git(&["mv", "old.txt", "new.txt"]);

    let inventory = repo.list();

    let (from, to) = only(&inventory).rename().unwrap();
    let name = |path: &InventoryPath| path.portable().unwrap().as_str().to_owned();
    assert_eq!((name(from), name(to)), ("old.txt".into(), "new.txt".into()));
}

#[test]
fn ignored_replacements_do_not_reappear_at_renamed_or_deleted_paths() {
    let repo = Repo::new(&[("old.txt", "original\n"), ("removed.txt", "removed\n")]);
    let base = repo.head();
    repo.git(&["mv", "old.txt", "new.txt"]);
    repo.commit_index("rename");
    repo.git(&["rm", "--quiet", "removed.txt"]);
    repo.write(".git/info/exclude", b"old.txt\nremoved.txt\n");
    repo.write("old.txt", b"replacement\n");
    repo.write("removed.txt", b"removed\n");

    let inventory = repo.list_with(&runner(&repo.dir), &base);

    let entries: Vec<_> = inventory
        .entries
        .iter()
        .map(|entry| (path(entry), entry.labels()))
        .collect();
    assert_eq!(
        entries,
        [
            ("new.txt", vec![Label::Renamed, Label::Committed]),
            ("removed.txt", vec![Label::Deleted, Label::Staged]),
        ],
    );
}

#[test]
fn a_sha256_repository_is_listed() {
    let temp = TempDir::new();
    let dir = temp.path().join("repo");
    fs::create_dir(&dir).unwrap();
    git(&dir, &["init", "--quiet", "--object-format=sha256"]);
    let base = CommitId::new(commit(&dir, "a.txt", "a\n")).unwrap();
    fs::write(dir.join("a.txt"), "b\n").unwrap();
    symlink("a.txt", dir.join("link")).unwrap();

    let inventory = inventory(&runner(&dir), &dir, &base, &base).unwrap();

    let paths: Vec<_> = inventory.entries.iter().map(path).collect();
    assert_eq!(paths, ["a.txt", "link"]);
}

#[test]
fn listing_writes_nothing_to_the_repository() {
    let repo = Repo::new(&[("a.txt", "a\n"), ("b.txt", "b\n")]);
    repo.touch("a.txt");
    repo.write("b.txt", b"edited\n");
    let index = || fs::read(repo.dir.join(".git/index")).unwrap();
    let before = index();

    repo.list();

    assert_eq!(index(), before);
}

#[test]
fn an_unreadable_directory_is_reported() {
    let repo = Repo::new(&[("tracked/a.txt", "a\n")]);
    repo.write("new/b.txt", b"b\n");
    let folders = ["tracked", "new"].map(|name| repo.dir.join(name));
    for folder in &folders {
        fs::set_permissions(folder, fs::Permissions::from_mode(0o000)).unwrap();
        assert!(
            fs::read_dir(folder).is_err(),
            "run the tests as an ordinary user"
        );
    }

    let inventory = repo.list();

    for folder in &folders {
        fs::set_permissions(folder, fs::Permissions::from_mode(0o755)).unwrap();
    }
    assert!(only(&inventory).labels().contains(&Label::Unreadable));
    assert!(
        inventory.warnings[0].contains("new/"),
        "{:?}",
        inventory.warnings
    );
}

#[test]
fn files_left_out_by_a_sparse_checkout_are_not_deletions() {
    let repo = Repo::new(&[("in/a.txt", "a\n"), ("out/b.txt", "b\n")]);
    repo.git(&["sparse-checkout", "set", "--sparse-index", "in"]);
    assert!(!repo.dir.join("out").exists());

    assert!(repo.list().entries.is_empty());
}

#[test]
fn a_submodule_that_was_never_checked_out_is_unchanged() {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    let commit = repo.git(&["rev-parse", "HEAD"]);
    let entry = format!("160000,{commit},module");
    repo.git(&["update-index", "--add", "--cacheinfo", &entry]);
    repo.git(&["commit", "--quiet", "--message", "add module"]);
    fs::create_dir(repo.dir.join("module")).unwrap();

    assert!(repo.list().entries.is_empty());

    fs::remove_dir(repo.dir.join("module")).unwrap();
    assert!(only(&repo.list()).labels().contains(&Label::Deleted));
}

#[test]
fn a_working_tree_rename_that_cannot_be_checked_is_reported() {
    let repo = repository_with_filter("true");
    fs::rename(repo.dir.join("a.up"), repo.dir.join("moved.up")).unwrap();
    repo.git(&["add", "--intent-to-add", "moved.up"]);
    repo.write("moved.up", b"shout\nand more\n");
    repo.git(&["config", "filter.upper.clean", "exit 3"]);

    let inventory = repo.list();

    assert!(
        inventory.warnings[0].contains("renames in the working tree"),
        "{:?}",
        inventory.warnings
    );
    let paths: Vec<_> = inventory.entries.iter().map(path).collect();
    // Both names, since the pairing is what could not be checked.
    assert!(
        paths.contains(&"a.up") && paths.contains(&"moved.up"),
        "{paths:?}"
    );
}

#[test]
fn a_nested_repository_without_a_commit_is_unreadable() {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    init(&repo.dir.join("empty"));

    let inventory = repo.list();

    let entry = only(&inventory);
    assert_eq!(path(entry), "empty");
    assert!(entry.labels().contains(&Label::Unreadable));
}

#[test]
fn rename_detection_that_fails_does_not_stop_the_listing() {
    let repo = Repo::new(&[("old.txt", "one\ntwo\nthree\n")]);
    let base = repo.head();
    repo.git(&["mv", "old.txt", "new.txt"]);
    repo.commit(&[("new.txt", "one\ntwo\nfour\n")]);
    let blob = repo.git(&["rev-parse", "HEAD~1:old.txt"]);
    let (folder, file) = blob.split_at(2);
    fs::remove_file(repo.dir.join(".git/objects").join(folder).join(file)).unwrap();

    let inventory = repo.list_with(&runner(&repo.dir), &base);

    let paths: Vec<_> = inventory.entries.iter().map(path).collect();
    assert_eq!(paths, ["new.txt", "old.txt"]);
    assert!(
        inventory.warnings[0].contains("renames in HEAD"),
        "{:?}",
        inventory.warnings
    );
}

/// A repository with a submodule-like nested repository committed as such.
fn repository_with_module() -> (Repo, PathBuf) {
    let repo = Repo::new(&[("a.txt", "a\n")]);
    let module = repo.dir.join("module");
    init(&module);
    commit(&module, "inner.txt", "inner\n");
    repo.commit(&[]);
    (repo, module)
}

#[test]
fn an_untracked_file_in_a_submodule_counts_even_when_status_hides_it() {
    let (repo, module) = repository_with_module();
    git(&module, &["config", "status.showUntrackedFiles", "no"]);
    fs::write(module.join("extra.txt"), "extra\n").unwrap();

    let inventory = repo.list();

    assert!(only(&inventory).labels().contains(&Label::Modified));
}

#[test]
fn an_ignored_former_submodule_still_needs_to_be_reported_as_unreadable() {
    let (repo, module) = repository_with_module();
    repo.git(&["rm", "--cached", "--quiet", "module"]);
    repo.write(".git/info/exclude", b"module\n");

    let inventory = repo.list();

    let entry = only(&inventory);
    assert_eq!(entry.net(), NetChange::Unknown);
    assert!(entry.unreadable_reasons()[0].contains("not checked"));

    fs::remove_dir_all(module).unwrap();
    repo.write("module", b"ignored replacement\n");

    let inventory = repo.list();

    assert_eq!(only(&inventory).labels(), [Label::Deleted, Label::Staged]);
}

#[test]
fn a_move_added_with_intent_is_a_rename() {
    let repo = Repo::new(&[("old.txt", "one\ntwo\nthree\n")]);
    fs::rename(repo.dir.join("old.txt"), repo.dir.join("new.txt")).unwrap();
    repo.git(&["add", "--intent-to-add", "new.txt"]);

    let inventory = repo.list();

    let labels = only(&inventory).labels();
    assert_eq!(labels, [Label::Renamed, Label::Unstaged]);
}

#[test]
fn a_renamed_directory_of_thousands_of_files_is_paired_file_by_file() {
    const FILES: usize = 3000;
    let repo = Repo::new(&[]);
    for number in 0..FILES {
        let content = format!("file {number}\n");
        repo.write(&format!("old/{number:05}"), content.as_bytes());
    }
    repo.commit(&[]);
    let base = repo.head();
    repo.git(&["mv", "old", "new"]);
    repo.commit(&[]);

    let inventory = repo.list_with(&runner(&repo.dir), &base);

    let renamed = inventory.entries.iter().filter(|e| e.rename().is_some());
    assert_eq!((renamed.count(), inventory.entries.len()), (FILES, FILES));
}
