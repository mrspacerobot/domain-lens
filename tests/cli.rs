mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use support::{TempDir, commit, git, init, isolate};

fn run(arguments: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_domain-lens"));
    isolate(command.args(arguments))
        .output()
        .expect("the CLI should start")
}

#[test]
fn help_is_shown_by_default_and_on_request() {
    for arguments in [&[][..], &["--help"][..], &["-h"][..]] {
        let output = run(arguments);
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains("Usage: domain-lens"));
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn version_is_shown_on_request() {
    for argument in ["--version", "-V"] {
        let output = run(&[argument]);
        assert!(output.status.success());
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            concat!("domain-lens ", env!("CARGO_PKG_VERSION"))
        );
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn invalid_arguments_fail_with_a_usage_hint() {
    for arguments in [&["--bananas"][..], &["--help", "extra"][..]] {
        let output = run(arguments);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("--help"));
    }
}

/// Branch `feature/x` of a repository, with a private home and state directory.
struct Fixture {
    temp: TempDir,
    repo: PathBuf,
    base: String,
}

impl Fixture {
    fn new() -> Self {
        let temp = TempDir::new();
        let repo = temp.path().join("my repo");
        init(&repo);
        let base = commit(&repo, "a.txt", "a");
        git(&repo, &["checkout", "--quiet", "-b", "feature/x"]);
        commit(&repo, "f.txt", "f");
        Self { temp, repo, base }
    }

    fn command(&self, dir: &Path, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_domain-lens"));
        isolate(command.current_dir(dir).args(arguments))
            .env("HOME", self.temp.path().join("home"))
            .env("XDG_STATE_HOME", self.temp.path().join("state"));
        command
    }

    fn run(&self, arguments: &[&str]) -> Output {
        self.command(&self.repo, arguments)
            .output()
            .expect("the CLI should start")
    }
}

fn stdout(output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn failure(output: &Output) -> String {
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn an_empty_inventory_warns_when_untracked_paths_could_not_be_inspected() {
    let fixture = Fixture::new();
    let arguments = ["--target", "HEAD"];
    let checked = stdout(&fixture.run(&arguments));
    assert!(checked.contains("the working tree match the base"));

    let untracked = fixture.repo.join("unreadable");
    fs::create_dir(&untracked).unwrap();
    fs::write(untracked.join("untracked.txt"), b"content").unwrap();
    fs::set_permissions(&untracked, fs::Permissions::from_mode(0o000)).unwrap();
    let output = fixture.run(&arguments);
    fs::set_permissions(&untracked, fs::Permissions::from_mode(0o700)).unwrap();

    let text = stdout(&output);
    assert!(
        text.contains("no changes found in inspected paths. The scan was incomplete."),
        "{text}"
    );
    assert!(text.contains("untracked files may be missing"), "{text}");
    assert!(!text.contains("the working tree match the base"), "{text}");
}

#[test]
fn the_review_is_shown_and_reopened_without_a_target() {
    let fixture = Fixture::new();
    let repo = fixture.repo.to_str().unwrap();

    let first = stdout(&fixture.run(&["--target", "main"]));
    let parent = fixture.temp.path();
    let again = stdout(&fixture.command(parent, &[repo]).output().unwrap());

    for line in [
        format!("Repository: {repo}/.git\n"),
        format!("Worktree:   {repo}\n"),
        "Branch:     feature/x\n".to_owned(),
        "Target:     main\n".to_owned(),
        format!("Base:       {}\n", fixture.base),
    ] {
        assert!(first.contains(&line), "{line:?} is missing from {first}");
        assert!(again.contains(&line), "{line:?} is missing from {again}");
    }
    assert!(first.contains("Selection:  saved"));
    assert!(again.contains("Selection:  reused"));
    assert!(
        fixture
            .temp
            .path()
            .join("state/domain-lens/selections")
            .is_dir()
    );
}

#[test]
fn a_changed_merge_base_is_offered_and_reset_adopts_it() {
    let fixture = Fixture::new();
    stdout(&fixture.run(&["--target", "main"]));
    git(&fixture.repo, &["checkout", "--quiet", "main"]);
    let main = commit(&fixture.repo, "m.txt", "m");
    git(&fixture.repo, &["checkout", "--quiet", "feature/x"]);
    git(&fixture.repo, &["merge", "--quiet", "--no-edit", "main"]);

    let kept = stdout(&fixture.run(&["."]));
    let reset = stdout(&fixture.run(&["--reset-base"]));

    assert!(kept.contains(&format!("Base:       {}", fixture.base)));
    assert!(kept.contains(&format!("the merge base is now {main}")));
    assert!(reset.contains(&format!("Base:       {main}")));
    assert!(!reset.contains("Note:"));
}

#[test]
fn a_deleted_target_is_noted_over_readable_lines() {
    let fixture = Fixture::new();
    stdout(&fixture.run(&["--target", "main"]));
    git(&fixture.repo, &["branch", "--quiet", "-D", "main"]);

    let output = stdout(&fixture.run(&["."]));

    assert!(output.contains(&format!("Base:       {}", fixture.base)));
    assert!(output.contains("could not be checked"), "{output}");
    assert!(output.contains("\n  fatal:"), "{output}");
}

#[test]
fn state_goes_below_home_when_xdg_state_home_is_relative() {
    let fixture = Fixture::new();
    let mut command = fixture.command(&fixture.repo, &["--target", "main"]);

    stdout(&command.env("XDG_STATE_HOME", "relative").output().unwrap());

    let home = fixture.temp.path().join("home");
    assert!(home.join(".local/state/domain-lens/selections").is_dir());
    assert!(!fixture.repo.join("relative").exists());
}

#[test]
fn inherited_git_variables_do_not_redirect_the_review() {
    let fixture = Fixture::new();
    let other = fixture.temp.path().join("other");
    init(&other);
    commit(&other, "o.txt", "o");
    let other_git = other.join(".git");
    let mut command = fixture.command(&fixture.repo, &["--target", "main"]);
    command
        .env("GIT_DIR", &other_git)
        .env("GIT_WORK_TREE", &other)
        .env("GIT_COMMON_DIR", &other_git)
        .env("GIT_INDEX_FILE", other_git.join("index"));

    let output = stdout(&command.output().unwrap());

    assert!(output.contains(&format!("Worktree:   {}\n", fixture.repo.display())));
    assert!(output.contains(&format!("Base:       {}", fixture.base)));
}

#[test]
fn expected_failures_explain_themselves() {
    let fixture = Fixture::new();
    let outside = fixture.temp.path().to_str().unwrap();

    for (arguments, message) in [
        (&["."][..], "choose one with --target REF"),
        (&["--target", "--all"], "looks like an option"),
        (&["--target=nope"], "does not name a commit"),
        (&["bananas", "--target", "main"], "cannot use directory"),
        (&[outside, "--target", "main"], "not in a Git repository"),
    ] {
        let error = failure(&fixture.run(arguments));
        assert!(error.contains(message), "{arguments:?}: {error}");
    }
}

#[test]
fn missing_git_is_reported() {
    let fixture = Fixture::new();
    let empty = fixture.temp.path().join("empty");
    fs::create_dir(&empty).unwrap();
    let mut command = fixture.command(&fixture.repo, &["--target", "main"]);

    let error = failure(&command.env("PATH", &empty).output().unwrap());

    assert!(error.contains("Git is not installed"), "{error}");
}

#[test]
fn control_characters_in_a_path_are_escaped() {
    let fixture = Fixture::new();
    let dir = fixture.temp.path().join("tab\there");
    init(&dir);
    commit(&dir, "a.txt", "a");

    let mut command = fixture.command(&dir, &["--target", "main"]);
    let output = stdout(&command.output().unwrap());

    assert!(output.contains("tab\\there"), "{output}");
    assert!(!output.contains('\t'));
}

/// Right-to-left override, zero width space and byte order mark.
const HIDDEN: [char; 3] = ['\u{202e}', '\u{200b}', '\u{feff}'];

fn assert_escaped(text: &str) {
    assert!(!text.contains(HIDDEN), "{text:?}");
    assert!(text.contains(r"\u{202e}"), "{text}");
}

#[test]
fn invisible_and_reordering_characters_are_escaped() {
    let fixture = Fixture::new();
    let dir = fixture.temp.path().join("répo ☃ \u{202e}\u{200b}\u{feff}");
    init(&dir);
    commit(&dir, "a.txt", "a");
    git(&dir, &["checkout", "--quiet", "-b", "tâche/\u{202e}x"]);

    let mut command = fixture.command(&dir, &["--target", "main"]);
    let output = stdout(&command.output().unwrap());

    assert_escaped(&output);
    assert!(output.contains("répo ☃ "), "{output}");
    assert!(output.contains(r"Branch:     tâche/\u{202e}x"), "{output}");
}

#[test]
fn errors_escape_them_too() {
    let fixture = Fixture::new();
    let missing = "gone\u{202e}";

    for arguments in [
        &[missing, "--target", "main"][..],
        &["--target", "no\u{202e}\u{200b}ref"],
    ] {
        assert_escaped(&failure(&fixture.run(arguments)));
    }
}

#[test]
fn a_branch_without_changes_says_so() {
    let fixture = Fixture::new();
    git(&fixture.repo, &["rm", "--quiet", "f.txt"]);
    git(&fixture.repo, &["commit", "--quiet", "--message", "undo"]);

    let output = stdout(&fixture.run(&["--target", "main"]));

    let expected = "Changes:    none; HEAD, the index and the working tree match the base\n";
    assert!(output.ends_with(expected), "{output}");
}

#[test]
fn one_change_is_listed_below_the_review() {
    let fixture = Fixture::new();

    let output = stdout(&fixture.run(&["--target", "main"]));

    let expected = "Changes:    1 file\n  f.txt  [added, committed]\n";
    assert!(output.ends_with(expected), "{output}");
}

#[test]
fn each_change_has_a_line_with_its_labels_and_explanation() {
    let fixture = Fixture::new();
    git(&fixture.repo, &["mv", "f.txt", "g.txt"]);
    fs::write(fixture.repo.join("a.txt"), "edited").unwrap();
    git(&fixture.repo, &["add", "a.txt"]);
    fs::write(fixture.repo.join("a.txt"), "a").unwrap();
    fs::write(fixture.repo.join("new\u{1b}[31m\nfile"), "n").unwrap();

    let output = stdout(&fixture.run(&["--target", "main"]));

    // `f.txt` is new on the branch, so under its new name it is an addition to
    // the base.
    let expected = "Changes:    3 files\n  \
        a.txt  [staged, unstaged]\n      \
        No net change: the working tree matches the base, but the index does not.\n  \
        g.txt  [added, committed, staged]\n  \
        new\\u{1b}[31m\\nfile  [added, untracked]\n";
    assert!(output.ends_with(expected), "{output}");
}

#[test]
fn a_renamed_file_shows_both_names() {
    let fixture = Fixture::new();
    git(&fixture.repo, &["mv", "a.txt", "b.txt"]);

    let output = stdout(&fixture.run(&["--target", "main"]));

    assert!(
        output.contains("  a.txt -> b.txt  [renamed, staged]\n"),
        "{output}"
    );
}

#[test]
fn a_new_file_at_the_old_path_of_a_renamed_one_has_its_own_line() {
    let fixture = Fixture::new();
    git(&fixture.repo, &["mv", "a.txt", "b.txt"]);
    git(&fixture.repo, &["commit", "--quiet", "--message", "rename"]);
    fs::write(fixture.repo.join("a.txt"), "something else").unwrap();

    let output = stdout(&fixture.run(&["--target", "main"]));

    let expected = "  a.txt  [added, untracked]\n  a.txt -> b.txt  [renamed, committed]\n";
    assert!(output.contains(expected), "{output}");
}

#[test]
fn a_comparison_that_cannot_be_made_is_reported_as_unknown() {
    let fixture = Fixture::new();
    fs::write(fixture.repo.join("a.txt"), "staged").unwrap();
    git(&fixture.repo, &["add", "a.txt"]);
    fs::write(fixture.repo.join("a.txt"), "a").unwrap();
    let blob = git(&fixture.repo, &["rev-parse", ":a.txt"]);
    let (folder, file) = blob.split_at(2);
    fs::remove_file(fixture.repo.join(".git/objects").join(folder).join(file)).unwrap();

    let output = stdout(&fixture.run(&["--target", "main"]));

    let expected = "  a.txt  [unreadable]\n      \
        Net change unknown: a version needed to compare could not be read.\n";
    assert!(output.contains(expected), "{output}");
}

/// The write end of a pipe whose reader is gone.
fn closed_pipe() -> Stdio {
    let mut reader = Command::new("true")
        .stdin(Stdio::piped())
        .spawn()
        .expect("true starts");
    let pipe = reader.stdin.take().expect("stdin is piped");
    reader.wait().expect("true finishes");
    Stdio::from(pipe)
}

#[test]
fn a_closed_pipe_ends_the_command_quietly() {
    let fixture = Fixture::new();
    for arguments in [&["--target", "main"][..], &["--help"], &["--version"]] {
        let mut command = fixture.command(&fixture.repo, arguments);
        let output = command.stdout(closed_pipe()).output().unwrap();

        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{arguments:?}: {stderr}");
        assert_eq!(stderr, "", "{arguments:?}");
    }
}

#[test]
#[cfg_attr(target_os = "macos", ignore = "macOS has no /dev/full")]
fn output_that_cannot_be_written_is_reported() {
    let fixture = Fixture::new();
    for arguments in [&["--target", "main"][..], &["--help"]] {
        let full = fs::File::options().write(true).open("/dev/full").unwrap();
        let mut command = fixture.command(&fixture.repo, arguments);
        let output = command.stdout(full).output().unwrap();

        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{stderr}");
        assert!(stderr.starts_with("error: cannot write"), "{stderr}");
    }
}
