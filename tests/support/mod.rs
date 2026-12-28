//! Disposable repositories that never read the user's Git configuration.

// Each test binary uses its own part of this module.
#![allow(dead_code)]

use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use domain_lens::git::{Git, REMOVED_VARIABLES};

pub mod matrix;
pub mod repo;

/// Keeps every `git` started by a test away from global and system settings.
pub const ISOLATION: [(&str, &str); 7] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "Fixture"),
    ("GIT_AUTHOR_EMAIL", "fixture@example.invalid"),
    ("GIT_COMMITTER_NAME", "Fixture"),
    ("GIT_COMMITTER_EMAIL", "fixture@example.invalid"),
    ("XDG_CONFIG_HOME", "/nonexistent"),
];

/// Keeps inherited repository variables, as set for a Git hook, and global and
/// system settings away from a command that starts `git`.
pub fn isolate(command: &mut Command) -> &mut Command {
    for name in REMOVED_VARIABLES {
        command.env_remove(name);
    }
    command.envs(ISOLATION)
}

/// A directory under the system temp directory, removed on drop.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "domain-lens-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir(&path).expect("temp directory is created");
        Self(path.canonicalize().expect("temp directory resolves"))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The runner under test, isolated like the fixtures.
pub fn runner(dir: &Path) -> Git {
    ISOLATION
        .iter()
        .fold(Git::new(dir), |git, (name, value)| git.env(name, value))
}

/// Runs a fixture command, which may write, and returns its trimmed output.
pub fn git<S: AsRef<OsStr>>(dir: &Path, arguments: &[S]) -> String {
    let mut command = Command::new("git");
    command.current_dir(dir).args(arguments);
    let output = isolate(&mut command).output().expect("git starts");
    assert!(
        output.status.success(),
        "fixture git failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// Runs Git with `input` on its standard input, in the isolated environment.
pub fn piped(dir: &Path, arguments: &[&str], input: &[u8]) -> Output {
    let mut command = Command::new("git");
    command.current_dir(dir).args(arguments);
    command.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut child = isolate(&mut command).spawn().expect("git starts");
    let mut stdin = child.stdin.take().expect("stdin is piped");
    stdin.write_all(input).expect("input is sent");
    drop(stdin);
    child.wait_with_output().expect("git finishes")
}

/// Initializes a repository on `main` with no commit.
pub fn init(dir: &Path) {
    fs::create_dir_all(dir).expect("repository directory is created");
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
}

/// Writes `file`, commits it and returns the commit ID.
pub fn commit(dir: &Path, file: &str, content: &str) -> String {
    fs::write(dir.join(file), content).expect("fixture file is written");
    git(dir, &["add", "--", file]);
    git(dir, &["commit", "--quiet", "--message", file]);
    git(dir, &["rev-parse", "HEAD"])
}

/// A stand-in for `git` that runs the real one and then `after`, a shell script
/// that sees the arguments and may act on the fixture between two commands.
pub fn wrapper(dir: &Path, after: &str) -> PathBuf {
    let path = dir.join("git-wrapper");
    let script = format!("#!/bin/sh\ngit \"$@\"\nstatus=$?\n{after}\nexit $status\n");
    // Written by a child: a file this process still holds open for writing,
    // possibly in another test's fork, cannot be executed.
    let mut writer = Command::new("sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(&path)
        .stdin(Stdio::piped())
        .spawn()
        .expect("sh starts");
    let mut input = writer.stdin.take().expect("stdin is piped");
    input.write_all(script.as_bytes()).expect("script is sent");
    drop(input);
    assert!(writer.wait().expect("sh finishes").success());
    path
}
