//! One repository holding every kind of change, with a hand-written list of
//! what a review of it has to show. Nothing here asks Git to compare anything:
//! the expectations follow from what the builder does.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{TempDir, commit, git, init, isolate};

/// One changed path the inventory must list.
///
/// `versions` describes base, `HEAD`, index and working tree, in that order:
/// `-` is absent, `!` a conflict, and a letter names one version of the content,
/// so equal letters mean equal content. A suffix `x`, `l` or `s` marks an
/// executable, a symlink or a submodule, and `<` marks a representation that
/// still has the path in `from`.
pub struct Expected {
    pub path: &'static [u8],
    pub from: Option<&'static [u8]>,
    pub versions: &'static str,
    pub labels: &'static str,
}

const fn file(path: &'static [u8], versions: &'static str, labels: &'static str) -> Expected {
    Expected {
        path,
        from: None,
        versions,
        labels,
    }
}

const fn renamed(
    from: &'static [u8],
    path: &'static [u8],
    versions: &'static str,
    labels: &'static str,
) -> Expected {
    Expected {
        path,
        from: Some(from),
        versions,
        labels,
    }
}

/// Untracked names that macOS cannot hold: its file system refuses names that
/// are not UTF-8, and by default takes `case.txt` for `Case.txt`.
const NOT_ON_MACOS: [&[u8]; 2] = [b"case.txt", b"latin1-\xe9.txt"];

fn can_exist(name: &[u8]) -> bool {
    !cfg!(target_os = "macos") || !NOT_ON_MACOS.contains(&name)
}

/// The rows of [`MANIFEST`] that this system can hold.
pub fn manifest() -> impl Iterator<Item = &'static Expected> {
    MANIFEST.iter().filter(|expected| can_exist(expected.path))
}

/// Every changed path of [`Matrix`], sorted by path bytes. Paths the builder
/// creates that are not listed here must not appear.
pub const MANIFEST: &[Expected] = &[
    file(b"-dash.txt", "- - - a", "added untracked"),
    file(b":colon.txt", "- - - a", "added untracked"),
    file(b"Case.txt", "a b b b", "modified committed"),
    file(
        b"added-then-removed.txt",
        "- a a -",
        "committed unstaged no-net",
    ),
    file(b"assume-changed.txt", "a a a b", "modified unstaged"),
    file(b"back\\slash.txt", "- - - a", "added untracked"),
    file(b"binary-new.bin", "- - - a", "added binary untracked"),
    file(b"binary.bin", "a b b b", "modified binary committed"),
    file(b"both-added.txt", "- a ! b", "added conflicted committed"),
    file(
        b"both-modified.txt",
        "a b ! c",
        "modified conflicted committed",
    ),
    file(
        b"cancel-commit-index.txt",
        "a b a a",
        "committed staged no-net",
    ),
    file(
        b"cancel-commit-worktree.txt",
        "a b b a",
        "committed unstaged no-net",
    ),
    file(b"cancel-staged.txt", "a a b a", "staged unstaged no-net"),
    file(b"case.txt", "- - - a", "added untracked"),
    file(b"committed-added.txt", "- a a a", "added committed"),
    file(b"committed-deleted.txt", "a - - -", "deleted committed"),
    file(b"committed-modified.txt", "a b b b", "modified committed"),
    file(
        b"deleted-by-them.txt",
        "a b ! b",
        "modified conflicted committed",
    ),
    file(
        b"deleted-by-us.txt",
        "a - ! b",
        "modified conflicted committed",
    ),
    file(b"dir-to-file", "- - - a", "added untracked"),
    file(b"dir-to-file/inner.txt", "a a a -", "deleted unstaged"),
    file(b"dirty-module", "as as as bs", "modified unstaged"),
    file(b"empty-committed.txt", "- a a a", "added committed"),
    file(b"empty-untracked.txt", "- - - a", "added untracked"),
    file(b"file-to-dir", "a a a -", "deleted unstaged"),
    file(b"file-to-dir/child.txt", "- - - a", "added untracked"),
    file(b"file-to-link", "a a a bl", "modified type unstaged"),
    file(b"intent.txt", "- - - a", "added untracked"),
    file(b"latin1-\xe9.txt", "- - - a", "added untracked"),
    file(b"latin1.txt", "- - - a", "added encoding untracked"),
    file(b"link-retargeted", "al bl bl bl", "modified committed"),
    file(b"link-to-file", "al al al b", "modified type unstaged"),
    file(b"mode-committed.sh", "a ax ax ax", "mode committed"),
    file(
        b"mode-staged-undone.sh",
        "a a ax a",
        "staged unstaged no-net",
    ),
    file(b"mode-unstaged.sh", "a a a ax", "mode unstaged"),
    file(b"module", "as as as bs", "modified unstaged"),
    file(b"moved-plain-new.txt", "- - - a", "added untracked"),
    file(b"moved-plain.txt", "a a a -", "deleted unstaged"),
    file(b"nested", "- - - as", "added untracked"),
    file(b"new line\nname.txt", "- - - a", "added untracked"),
    file(b"old-reused.txt", "- - - a", "added untracked"),
    file(b"quote\"'.txt", "- - - a", "added untracked"),
    file(b"recreated.txt", "a - - a", "untracked committed no-net"),
    renamed(
        b"rename-committed-old.txt",
        b"rename-committed.txt",
        "a< a a a",
        "renamed committed",
    ),
    renamed(
        b"rename-deleted-old.txt",
        b"rename-deleted.txt",
        "a< a - -",
        "deleted renamed committed staged",
    ),
    renamed(
        b"rename-edited-old.txt",
        b"rename-edited.txt",
        "a< b b c",
        "modified renamed committed unstaged",
    ),
    renamed(
        b"rename-staged-old.txt",
        b"rename-staged.txt",
        "a< a< a a",
        "renamed staged",
    ),
    renamed(
        b"old-reused.txt",
        b"reused-target.txt",
        "a< a a a",
        "renamed committed",
    ),
    file(b"skip-staged.txt", "a a b b", "modified staged"),
    file(b"space name.txt", "- - - a", "added untracked"),
    file(b"staged-added.txt", "- - a a", "added staged"),
    file(b"staged-deleted.txt", "a a - -", "deleted staged"),
    file(b"staged-modified.txt", "a a b b", "modified staged"),
    file(
        b"staged-unstaged.txt",
        "a a b c",
        "modified staged unstaged",
    ),
    file(b"tab\tname.txt", "- - - a", "added untracked"),
    file(
        b"three-steps.txt",
        "a b c d",
        "modified committed staged unstaged",
    ),
    file(b"uncached.txt", "a a - a", "untracked staged no-net"),
    file("unicode-é-雪.txt".as_bytes(), "- - - a", "added untracked"),
    file(b"unstaged-deleted.txt", "a a a -", "deleted unstaged"),
    file(b"unstaged-modified.txt", "a a a b", "modified unstaged"),
];

pub struct Matrix {
    temp: TempDir,
    pub repo: PathBuf,
    /// The commit every change is measured from, on `main`.
    pub base: String,
}

/// Content no other file shares, long enough that an edit keeps it similar.
pub fn body(name: &str, version: u32) -> String {
    let mut text: String = (0..12)
        .map(|line| format!("{name} line {line}\n"))
        .collect();
    text.push_str(&format!("{name} version {version}\n"));
    text
}

impl Matrix {
    pub fn build() -> Self {
        let temp = TempDir::new();
        let repo = temp.path().join("repo");
        init(&repo);
        let mut matrix = Self {
            temp,
            repo,
            base: String::new(),
        };
        matrix.base = matrix.commit_base();
        matrix.commit_other_side();
        matrix.commit_branch();
        matrix.merge_into_conflicts();
        matrix.stage();
        matrix.edit_worktree();
        matrix
    }

    pub fn root(&self) -> &Path {
        self.temp.path()
    }

    fn commit_base(&self) -> String {
        fs::write(self.repo.join(".gitignore"), "*.log\n").expect("gitignore is written");
        for name in BASE_FILES {
            self.write(name, &body(name, 1));
        }
        for name in [
            "mode-committed.sh",
            "mode-staged-undone.sh",
            "mode-unstaged.sh",
        ] {
            self.write(name, &body(name, 1));
        }
        self.write_bytes(b"binary.bin", b"\0base");
        self.link("link-retargeted", "first-target");
        self.link("link-to-file", "linked-target");
        self.nested_repository("module");
        self.nested_repository("dirty-module");
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--message", "base"]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// The branch that is merged in later to produce the conflicts.
    fn commit_other_side(&self) {
        self.git(&["checkout", "--quiet", "-b", "side"]);
        self.write("both-modified.txt", &body("theirs", 1));
        self.write("both-added.txt", &body("added by them", 1));
        self.write("deleted-by-us.txt", &body("deleted-by-us.txt", 2));
        self.git(&["rm", "--quiet", "deleted-by-them.txt"]);
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--message", "side"]);
        self.git(&["checkout", "--quiet", "main"]);
    }

    fn commit_branch(&self) {
        self.git(&["checkout", "--quiet", "-b", "feature"]);
        for name in [
            "Case.txt",
            "both-modified.txt",
            "cancel-commit-index.txt",
            "cancel-commit-worktree.txt",
            "committed-modified.txt",
            "deleted-by-them.txt",
            "three-steps.txt",
        ] {
            self.write(name, &body(name, 2));
        }
        self.write("added-then-removed.txt", &body("added-then-removed.txt", 1));
        self.write("both-added.txt", &body("added by us", 1));
        self.write("committed-added.txt", &body("committed-added.txt", 1));
        self.write("empty-committed.txt", "");
        self.write_bytes(b"binary.bin", b"\0branch");
        self.relink("link-retargeted", "second-target");
        self.make_executable("mode-committed.sh");
        self.git(&[
            "rm",
            "--quiet",
            "committed-deleted.txt",
            "deleted-by-us.txt",
        ]);
        self.git(&["rm", "--quiet", "recreated.txt"]);
        self.git(&["mv", "rename-committed-old.txt", "rename-committed.txt"]);
        self.git(&["mv", "rename-deleted-old.txt", "rename-deleted.txt"]);
        self.git(&["mv", "rename-edited-old.txt", "rename-edited.txt"]);
        self.write("rename-edited.txt", &body("rename-edited-old.txt", 2));
        self.git(&["mv", "old-reused.txt", "reused-target.txt"]);
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--message", "branch"]);
    }

    fn merge_into_conflicts(&self) {
        let mut command = Command::new("git");
        command.current_dir(&self.repo).args(["merge", "side"]);
        let output = isolate(&mut command).output().expect("git starts");
        assert_eq!(output.status.code(), Some(1), "the merge must conflict");
    }

    fn stage(&self) {
        for name in [
            "cancel-staged.txt",
            "skip-staged.txt",
            "staged-modified.txt",
            "staged-unstaged.txt",
        ] {
            self.write(name, &body(name, 2));
            self.git(&["add", "--", name]);
        }
        self.write("three-steps.txt", &body("three-steps.txt", 3));
        self.write(
            "cancel-commit-index.txt",
            &body("cancel-commit-index.txt", 1),
        );
        self.write("staged-added.txt", &body("staged-added.txt", 1));
        self.git(&[
            "add",
            "three-steps.txt",
            "cancel-commit-index.txt",
            "staged-added.txt",
        ]);
        self.make_executable("mode-staged-undone.sh");
        self.git(&["add", "mode-staged-undone.sh"]);
        self.git(&["rm", "--quiet", "staged-deleted.txt", "rename-deleted.txt"]);
        self.git(&["rm", "--quiet", "--cached", "uncached.txt"]);
        self.git(&["mv", "rename-staged-old.txt", "rename-staged.txt"]);
    }

    fn edit_worktree(&self) {
        self.edit_tracked_files();
        self.replace_files_and_directories();
        self.add_untracked_files();
        self.hide_changes_from_git();
    }

    fn edit_tracked_files(&self) {
        for (name, version) in [
            ("staged-unstaged.txt", 3),
            ("three-steps.txt", 4),
            ("unstaged-modified.txt", 2),
            ("cancel-staged.txt", 1),
            ("cancel-commit-worktree.txt", 1),
        ] {
            self.write(name, &body(name, version));
        }
        self.write("rename-edited.txt", &body("rename-edited-old.txt", 3));
        self.write("recreated.txt", &body("recreated.txt", 1));
        self.write("old-reused.txt", &body("something else entirely", 1));
        self.remove("unstaged-deleted.txt");
        self.remove("added-then-removed.txt");
        self.set_mode("mode-staged-undone.sh", 0o644);
        self.make_executable("mode-unstaged.sh");
        fs::rename(
            self.repo.join("moved-plain.txt"),
            self.repo.join("moved-plain-new.txt"),
        )
        .expect("file is moved");
        self.write("intent.txt", &body("intent.txt", 1));
        self.git(&["add", "--intent-to-add", "intent.txt"]);
        commit(&self.repo.join("module"), "second.txt", "second\n");
        self.write("dirty-module/first.txt", "edited inside the submodule\n");
    }

    fn replace_files_and_directories(&self) {
        self.remove("file-to-link");
        self.link("file-to-link", "somewhere");
        self.remove("link-to-file");
        self.write("link-to-file", &body("link-to-file", 2));
        self.remove("file-to-dir");
        self.write("file-to-dir/child.txt", &body("child", 1));
        fs::remove_dir_all(self.repo.join("dir-to-file")).expect("directory is removed");
        self.write("dir-to-file", &body("replaces a directory", 1));
    }

    fn add_untracked_files(&self) {
        for name in UNTRACKED_NAMES.into_iter().filter(|name| can_exist(name)) {
            self.write_bytes(name, body(&String::from_utf8_lossy(name), 1).as_bytes());
        }
        self.write("empty-untracked.txt", "");
        self.write_bytes(b"binary-new.bin", b"\0new");
        self.write_bytes(b"latin1.txt", b"caf\xe9\n");
        self.write("ignored.log", "ignored\n");
        self.nested_repository("nested");
    }

    /// Flags that make Git itself stop looking at a file.
    fn hide_changes_from_git(&self) {
        let assumed = ["assume-changed.txt", "assume-same.txt"];
        let skipped = ["skip-absent.txt", "skip-staged.txt"];
        for name in assumed {
            self.git(&["update-index", "--assume-unchanged", name]);
        }
        for name in skipped {
            self.git(&["update-index", "--skip-worktree", name]);
            self.remove(name);
        }
        self.write("assume-changed.txt", &body("assume-changed.txt", 2));
    }

    fn git(&self, arguments: &[&str]) -> String {
        git(&self.repo, arguments)
    }

    fn path(&self, name: &[u8]) -> PathBuf {
        self.repo.join(OsStr::from_bytes(name))
    }

    fn write(&self, name: &str, content: &str) {
        self.write_bytes(name.as_bytes(), content.as_bytes());
    }

    fn write_bytes(&self, name: &[u8], content: &[u8]) {
        let path = self.path(name);
        fs::create_dir_all(path.parent().expect("inside the repository"))
            .expect("parent directory is created");
        fs::write(path, content).expect("fixture file is written");
    }

    fn remove(&self, name: &str) {
        fs::remove_file(self.repo.join(name)).expect("fixture file is removed");
    }

    fn link(&self, name: &str, target: &str) {
        symlink(target, self.repo.join(name)).expect("symlink is created");
    }

    fn relink(&self, name: &str, target: &str) {
        self.remove(name);
        self.link(name, target);
    }

    fn make_executable(&self, name: &str) {
        self.set_mode(name, 0o755);
    }

    fn set_mode(&self, name: &str, mode: u32) {
        let permissions = fs::Permissions::from_mode(mode);
        fs::set_permissions(self.repo.join(name), permissions).expect("mode is set");
    }

    fn nested_repository(&self, name: &str) {
        let dir = self.repo.join(name);
        init(&dir);
        commit(&dir, "first.txt", &format!("{name}\n"));
    }
}

/// Regular files that exist in the base, apart from those with special setup.
const BASE_FILES: [&str; 33] = [
    "Case.txt",
    "assume-changed.txt",
    "assume-same.txt",
    "both-modified.txt",
    "cancel-commit-index.txt",
    "cancel-commit-worktree.txt",
    "cancel-staged.txt",
    "committed-deleted.txt",
    "committed-modified.txt",
    "deleted-by-them.txt",
    "deleted-by-us.txt",
    "dir-to-file/inner.txt",
    "file-to-dir",
    "file-to-link",
    "moved-plain.txt",
    "old-reused.txt",
    "recreated.txt",
    "rename-committed-old.txt",
    "rename-deleted-old.txt",
    "rename-edited-old.txt",
    "rename-staged-old.txt",
    "skip-absent.txt",
    "skip-staged.txt",
    "staged-deleted.txt",
    "staged-modified.txt",
    "staged-unstaged.txt",
    "three-steps.txt",
    "unchanged.txt",
    "uncached.txt",
    "unstaged-deleted.txt",
    "unstaged-modified.txt",
    "unchanged dir/kept.txt",
    "unchanged-é.txt",
];

const UNTRACKED_NAMES: [&[u8]; 10] = [
    b"-dash.txt",
    b":colon.txt",
    b"back\\slash.txt",
    b"case.txt",
    b"latin1-\xe9.txt",
    b"new line\nname.txt",
    b"quote\"'.txt",
    b"space name.txt",
    b"tab\tname.txt",
    "unicode-é-雪.txt".as_bytes(),
];
