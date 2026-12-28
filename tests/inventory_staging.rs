//! What the inventory records for working files, compared with what a real
//! `git add` records on a copy of the repository.

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::{Command, Output};

use domain_lens::git::{Inventory, Label};
use domain_lens::model::review::{FileMode, Stage};
use support::repo::{Repo, only, path};
use support::{TempDir, isolate, piped};

/// Mode and object ID by path, or `None` where Git could not add the file.
type Versions = BTreeMap<String, Option<(String, String)>>;

fn plain(repo: &Repo, name: &str) {
    set_mode(repo, name, 0o644);
}

fn executable(repo: &Repo, name: &str) {
    set_mode(repo, name, 0o755);
}

fn set_mode(repo: &Repo, name: &str, mode: u32) {
    let path = repo.dir.join(name);
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn link(repo: &Repo, name: &str, target: &str) {
    let path = repo.dir.join(name);
    let _ = fs::remove_file(&path);
    symlink(target, path).unwrap();
}

/// Replaces a path's index entry with the stages of a conflict: ancestor, ours
/// and theirs, each a mode and the content.
fn conflict(repo: &Repo, name: &str, sides: [Option<(&str, &str)>; 3]) {
    let mut input = format!("0 {} 0\t{name}\n", "0".repeat(40));
    for (side, stage) in sides.iter().zip(1..) {
        let Some((mode, content)) = side else {
            continue;
        };
        let arguments = ["hash-object", "-w", "--stdin", "--no-filters"];
        let output = piped(&repo.dir, &arguments, content.as_bytes());
        let oid = String::from_utf8(output.stdout).unwrap();
        input.push_str(&format!("{mode} {} {stage}\t{name}\n", oid.trim()));
    }
    let arguments = ["update-index", "--index-info"];
    assert!(
        piped(&repo.dir, &arguments, input.as_bytes())
            .status
            .success()
    );
}

/// Every path in `HEAD` or in the working tree.
fn every_path(repo: &Repo) -> BTreeSet<String> {
    let tracked = repo.git(&["ls-tree", "-r", "--name-only", "HEAD"]);
    let mut paths: BTreeSet<String> = tracked.lines().map(str::to_owned).collect();
    walk(&repo.dir, "", &mut paths);
    paths
}

fn walk(dir: &Path, prefix: &str, found: &mut BTreeSet<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = format!("{prefix}{}", entry.file_name().to_str().unwrap());
        if name == ".git" {
            continue;
        }
        if entry.file_type().unwrap().is_dir() {
            walk(&entry.path(), &format!("{name}/"), found);
        } else {
            found.insert(name);
        }
    }
}

fn in_head(repo: &Repo, name: &str) -> Option<(String, String)> {
    let line = repo.git(&["ls-tree", "HEAD", "--", name]);
    let mut fields = line.split_whitespace();
    let mode = fields.next()?.to_owned();
    let oid = fields.nth(1)?.to_owned();
    Some((mode, oid))
}

/// What `git add` records for each path on a copy, with the flags that would
/// make it skip a file cleared first.
fn git_add(repo: &Repo, paths: &BTreeSet<String>) -> Versions {
    let temp = TempDir::new();
    let copy = temp.path().join("copy");
    let status = Command::new("cp")
        .arg("-a")
        .arg(&repo.dir)
        .arg(&copy)
        .status()
        .unwrap();
    assert!(status.success());
    for line in support::git(&copy, &["ls-files", "-v"]).lines() {
        let (tag, name) = line.split_once(' ').unwrap();
        if tag == "S" || tag.chars().all(|c| c.is_ascii_lowercase()) {
            let flags = ["--no-assume-unchanged", "--no-skip-worktree"];
            for flag in flags {
                support::git(&copy, &["update-index", flag, "--", name]);
            }
        }
    }
    let on_disk = paths
        .iter()
        .filter(|name| copy.join(name).symlink_metadata().is_ok());
    on_disk
        .map(|name| (name.clone(), added(&copy, name)))
        .collect()
}

fn added(copy: &Path, name: &str) -> Option<(String, String)> {
    // A racily clean entry would not be read again.
    let arguments = ["-c", "core.ignoreStat=false", "add", "--sparse", "--", name];
    let mut command = Command::new("git");
    command.current_dir(copy).args(arguments);
    let output = isolate(&mut command).output().unwrap();
    if !output.status.success() {
        return None;
    }
    let line = support::git(copy, &["ls-files", "--stage", "--", name]);
    let mut fields = line.split_whitespace();
    Some((fields.next()?.to_owned(), fields.next()?.to_owned()))
}

fn mode_text(mode: FileMode) -> &'static str {
    match mode {
        FileMode::Regular => "100644",
        FileMode::Executable => "100755",
        FileMode::Symlink => "120000",
        FileMode::Submodule => "160000",
    }
}

/// The inventory's working tree versions. A path that is not listed is as
/// `HEAD`, which is also the base here, has it.
fn recorded(repo: &Repo, inventory: &Inventory, expected: &Versions) -> Versions {
    let listed: Versions = inventory
        .entries
        .iter()
        .filter_map(|entry| match entry.state().worktree() {
            Stage::Present { file } => {
                let version = (
                    mode_text(file.mode).to_owned(),
                    file.content_id.as_str().to_owned(),
                );
                Some((path(entry).to_owned(), Some(version)))
            }
            Stage::Unreadable { .. } => Some((path(entry).to_owned(), None)),
            Stage::Absent {} => None,
        })
        .collect();
    expected
        .keys()
        .map(|name| {
            let version = listed.get(name).cloned();
            (name.clone(), version.unwrap_or_else(|| in_head(repo, name)))
        })
        .collect()
}

struct Case {
    name: &'static str,
    files: &'static [(&'static str, &'static str)],
    prepare: fn(&Repo),
}

const CASES: &[Case] = &[
    Case {
        name: "plain edits, modes and symlinks",
        files: &[("a", "a\n"), ("x", "x\n"), ("e", "e\n")],
        prepare: |repo| {
            repo.write("a", b"changed\n");
            executable(repo, "x");
            repo.write("e", b"");
            repo.write("new", b"new\n");
            link(repo, "l", "a");
        },
    },
    Case {
        name: "autocrlf",
        files: &[("lf", "one\ntwo\n"), ("crlf", "one\r\ntwo\r\n")],
        prepare: |repo| {
            repo.git(&["config", "core.autocrlf", "true"]);
            repo.write("lf", b"one\r\nthree\r\n");
            repo.write("crlf", b"one\r\nthree\r\n");
            repo.write("new", b"new\r\n");
        },
    },
    Case {
        name: "eol and ident attributes",
        files: &[("a.txt", "one\n"), ("i", "$Id$\n")],
        prepare: |repo| {
            repo.write(".gitattributes", b"*.txt text eol=crlf\ni ident\n");
            repo.write("a.txt", b"two\r\n");
            repo.write("i", b"$Id: expanded $\nmore\n");
        },
    },
    Case {
        name: "working tree encoding",
        files: &[("a", "a\n")],
        prepare: |repo| {
            repo.write(".gitattributes", b"u working-tree-encoding=UTF-16\n");
            repo.write("u", &[0xff, 0xfe, b'h', 0, b'\n', 0]);
        },
    },
    Case {
        name: "an encoding that does not survive the round trip",
        files: &[("a", "a\n")],
        prepare: |repo| {
            repo.git(&["config", "core.checkRoundtripEncoding", "SHIFT-JIS"]);
            repo.write(".gitattributes", b"u working-tree-encoding=SHIFT-JIS\n");
            repo.write("u", &[0x87, 0x90, b'\n']);
        },
    },
    Case {
        name: "a clean filter",
        files: &[("a.up", "a\n")],
        prepare: |repo| {
            repo.git(&["config", "filter.up.clean", "tr a-z A-Z"]);
            repo.write(".gitattributes", b"*.up filter=up\n");
            repo.write("a.up", b"changed\n");
        },
    },
    Case {
        name: "a filter turned off with empty commands",
        files: &[("a.bin", "a\n")],
        prepare: |repo| {
            repo.git(&["config", "filter.off.clean", ""]);
            repo.git(&["config", "filter.off.process", ""]);
            repo.git(&["config", "filter.off.required", "false"]);
            repo.write(".gitattributes", b"*.bin filter=off\n");
            repo.write("a.bin", b"changed\n");
        },
    },
    Case {
        name: "an empty process command hides the clean command",
        files: &[("a.bin", "a\n")],
        prepare: |repo| {
            repo.git(&["config", "filter.half.clean", "tr a-z A-Z"]);
            repo.git(&["config", "filter.half.process", ""]);
            repo.write(".gitattributes", b"*.bin filter=half\n");
            repo.write("a.bin", b"changed\n");
        },
    },
    Case {
        name: "the last value of a filter command wins",
        files: &[("a.bin", "a\n")],
        prepare: |repo| {
            repo.git(&["config", "filter.again.clean", "false"]);
            repo.git(&["config", "--add", "filter.again.clean", ""]);
            repo.write(".gitattributes", b"*.bin filter=again\n");
            repo.write("a.bin", b"changed\n");
        },
    },
    Case {
        name: "an empty clean command that is required",
        files: &[("a.bin", "a\n")],
        prepare: |repo| {
            repo.git(&["config", "filter.broken.clean", ""]);
            repo.git(&["config", "filter.broken.required", "true"]);
            repo.write(".gitattributes", b"*.bin filter=broken\n");
            repo.write("a.bin", b"changed\n");
        },
    },
    Case {
        name: "fileMode and symlinks off",
        files: &[("x", "x\n"), ("plain", "p\n")],
        prepare: |repo| {
            link(repo, "l", "x");
            executable(repo, "x");
            repo.commit(&[]);
            repo.git(&["config", "core.fileMode", "false"]);
            repo.git(&["config", "core.symlinks", "false"]);
            plain(repo, "x");
            repo.write("x", b"changed\n");
            executable(repo, "plain");
            repo.write("plain", b"changed\n");
            fs::remove_file(repo.dir.join("l")).unwrap();
            repo.write("l", b"plain");
        },
    },
    Case {
        name: "conflicts with fileMode off",
        files: &[
            ("same", "s\n"),
            ("ours", "o\n"),
            ("theirs", "t\n"),
            ("gone", "g\n"),
            ("kept", "k\n"),
        ],
        prepare: |repo| {
            repo.git(&["config", "core.fileMode", "false"]);
            let regular = |content| Some(("100644", content));
            let script = |content| Some(("100755", content));
            conflict(repo, "same", [script("a\n"), script("b\n"), script("c\n")]);
            conflict(
                repo,
                "ours",
                [regular("a\n"), script("b\n"), regular("c\n")],
            );
            conflict(
                repo,
                "theirs",
                [regular("a\n"), regular("b\n"), script("c\n")],
            );
            // Deleted by us, with each side disagreeing about the mode.
            conflict(repo, "gone", [regular("a\n"), None, script("c\n")]);
            conflict(repo, "kept", [script("a\n"), script("b\n"), None]);
            for name in ["same", "ours", "theirs", "gone", "kept"] {
                repo.write(name, b"resolved\n");
            }
        },
    },
    Case {
        name: "a conflict with no ancestor and no side of ours",
        files: &[("a", "a\n")],
        prepare: |repo| {
            repo.git(&["config", "core.fileMode", "false"]);
            conflict(repo, "a", [None, None, Some(("100755", "c\n"))]);
            repo.write("a", b"resolved\n");
        },
    },
    Case {
        name: "a symlink conflict with symlinks off",
        files: &[("l", "l\n")],
        prepare: |repo| {
            repo.git(&["config", "core.symlinks", "false"]);
            let target = |content| Some(("120000", content));
            conflict(repo, "l", [target("a"), target("b"), target("c")]);
            repo.write("l", b"d");
        },
    },
    Case {
        name: "line endings of conflicted files",
        files: &[("ours", "o\n"), ("theirs", "t\n"), ("gone", "g\n")],
        prepare: |repo| {
            repo.git(&["config", "core.autocrlf", "true"]);
            let lf = Some(("100644", "a\nb\n"));
            let crlf = Some(("100644", "a\r\nb\r\n"));
            conflict(repo, "ours", [lf, crlf, lf]);
            conflict(repo, "theirs", [lf, lf, crlf]);
            conflict(repo, "gone", [crlf, None, crlf]);
            for name in ["ours", "theirs", "gone"] {
                repo.write(name, b"resolved\r\n");
            }
        },
    },
    Case {
        name: "intent to add, assume unchanged and skip worktree",
        files: &[("a", "a\n"), ("s", "s\n")],
        prepare: |repo| {
            repo.git(&["update-index", "--assume-unchanged", "a"]);
            repo.git(&["update-index", "--skip-worktree", "s"]);
            repo.write("a", b"changed\n");
            repo.write("s", b"changed\n");
            repo.write("new", b"new\n");
            repo.git(&["add", "--intent-to-add", "new"]);
        },
    },
    Case {
        name: "ignoreStat",
        files: &[("a", "a\n")],
        prepare: |repo| {
            repo.git(&["config", "core.ignoreStat", "true"]);
            repo.write("a", b"changed\n");
        },
    },
    Case {
        name: "other settings that concern the index",
        files: &[("a", "one\n"), ("big", "big\n")],
        prepare: |repo| {
            let settings = [
                ("core.trustctime", "false"),
                ("core.checkStat", "minimal"),
                ("core.untrackedCache", "true"),
                ("core.preloadIndex", "false"),
                ("core.safecrlf", "warn"),
                ("core.bigFileThreshold", "1"),
                ("core.autocrlf", "true"),
                ("core.sparseCheckout", "true"),
                ("core.splitIndex", "true"),
                ("index.sparse", "true"),
                ("index.version", "4"),
                ("index.threads", "2"),
                ("feature.experimental", "true"),
                ("core.sharedRepository", "all"),
            ];
            for (key, value) in settings {
                repo.git(&["config", key, value]);
            }
            repo.write("a", b"two\r\n");
            repo.write("big", b"bigger\r\n");
        },
    },
    // Apart from the split index above, which Git cannot read back when the
    // checksum that names the shared index is skipped.
    Case {
        name: "settings for a large repository",
        files: &[("a", "a\n")],
        prepare: |repo| {
            repo.git(&["config", "feature.manyFiles", "true"]);
            repo.git(&["config", "index.skipHash", "true"]);
            repo.write("a", b"changed\n");
        },
    },
];

#[test]
fn working_files_are_recorded_as_git_add_would() {
    let mut differences = Vec::new();
    for case in CASES {
        let repo = Repo::new(case.files);
        (case.prepare)(&repo);
        let paths = every_path(&repo);

        let inventory = repo.list();

        let expected = git_add(&repo, &paths);
        let actual = recorded(&repo, &inventory, &expected);
        if actual != expected {
            differences.push(format!(
                "{}:\n  git add {expected:?}\n  listed  {actual:?}",
                case.name
            ));
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn an_edit_is_listed_with_ignore_stat() {
    let repo = Repo::new(&[("a", "a\n")]);
    repo.git(&["config", "core.ignoreStat", "true"]);
    repo.write("a", b"changed\n");

    let inventory = repo.list();

    assert_eq!(
        only(&inventory).labels(),
        [Label::Modified, Label::Unstaged]
    );
}

#[test]
fn a_filter_turned_off_makes_nothing_unreadable() {
    let repo = Repo::new(&[("a.bin", "a\n")]);
    repo.git(&["config", "filter.off.clean", ""]);
    repo.git(&["config", "filter.off.process", ""]);
    repo.git(&["config", "filter.off.required", "false"]);
    repo.write(".git/info/attributes", b"*.bin filter=off\n");
    repo.write("a.bin", b"changed\n");

    let inventory = repo.list();

    assert_eq!(only(&inventory).unreadable_reasons(), Vec::<String>::new());
}

#[test]
fn a_conflicted_executable_keeps_its_mode() {
    let repo = Repo::new(&[("x", "x\n")]);
    executable(&repo, "x");
    repo.commit(&[]);
    repo.git(&["config", "core.fileMode", "false"]);
    let side = |content| Some(("100755", content));
    conflict(&repo, "x", [side("a\n"), side("b\n"), side("c\n")]);
    repo.write("x", b"resolved\n");

    let inventory = repo.list();

    let labels = only(&inventory).labels();
    assert!(!labels.contains(&Label::ModeChanged), "{labels:?}");
}

/// Runs the CLI from a subdirectory of a repository with one edited file.
fn review_with_temp_dir(repo: &Repo, temp_dir: &str) -> Output {
    repo.git(&["checkout", "--quiet", "-b", "topic"]);
    repo.write("sub/a", b"changed\n");
    let mut command = Command::new(env!("CARGO_BIN_EXE_domain-lens"));
    command
        .current_dir(repo.dir.join("sub"))
        .args(["--target", "main"]);
    isolate(&mut command)
        .env("HOME", repo.temp.path().join("home"))
        .env("XDG_STATE_HOME", repo.temp.path().join("state"))
        .env("TMPDIR", temp_dir)
        .output()
        .unwrap()
}

#[test]
fn a_relative_temp_dir_works_from_a_subdirectory() {
    let repo = Repo::new(&[("sub/a", "a\n")]);
    let scratch = repo.temp.path().join("scratch");
    fs::create_dir(&scratch).unwrap();

    let output = review_with_temp_dir(&repo, "../../scratch");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("sub/a"));
    assert_eq!(fs::read_dir(scratch).unwrap().count(), 0);
}

#[test]
fn a_temp_dir_inside_the_worktree_is_refused() {
    let repo = Repo::new(&[("sub/a", "a\n")]);
    fs::create_dir(repo.dir.join("tmp")).unwrap();

    let output = review_with_temp_dir(&repo, "../tmp");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("set TMPDIR"), "{stderr}");
    assert_eq!(fs::read_dir(repo.dir.join("tmp")).unwrap().count(), 0);
}

#[test]
fn an_empty_temp_dir_setting_counts_as_unset() {
    let repo = Repo::new(&[("sub/a", "a\n")]);

    let output = review_with_temp_dir(&repo, "");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("sub/a"));
}

#[test]
fn an_optional_clean_filter_error_prevents_a_worktree_rename_pairing() {
    let repo = Repo::new(&[
        (".gitattributes", "new.txt filter=failed\n"),
        ("old.txt", "unchanged raw text\n"),
    ]);
    fs::rename(repo.dir.join("old.txt"), repo.dir.join("new.txt")).unwrap();
    repo.git(&["add", "--intent-to-add", "new.txt"]);
    repo.git(&["config", "filter.failed.clean", "false"]);

    let inventory = repo.list();

    assert!(
        inventory
            .warnings
            .iter()
            .any(|warning| warning.contains("renames in the working tree could not be detected"))
    );
    let [new, old] = &inventory.entries[..] else {
        panic!("expected an unreadable new path and an old path: {inventory:?}");
    };
    assert_eq!(path(new), "new.txt");
    assert!(new.labels().contains(&Label::Unreadable));
    assert_eq!(path(old), "old.txt");
    assert!(old.labels().contains(&Label::Deleted));
}
