//! The one place that starts `git`.
//!
//! Arguments are passed as an array, never through a shell. Callers must only
//! pass read-only subcommands. Options were checked against the manual pages
//! of Git 2.98; `rev-parse --path-format` needs Git 2.31 or newer.

use std::ffi::{OsStr, OsString};
use std::fmt::{Display, Formatter};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};

/// Options every command starts with.
///
/// `core.fsmonitor` can name a program in a repository's configuration, and Git
/// would run it while reading the worktree. The ambiguous-ref warning is how an
/// ambiguous target is detected, so a repository may not turn it off.
const GLOBAL_OPTIONS: [&str; 8] = [
    "--no-pager",
    "--no-optional-locks",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "color.ui=false",
    "-c",
    "core.warnAmbiguousRefs=true",
];

/// Inherited variables that would redirect Git away from the given directory,
/// change what a comparison reports, or add trace output. Test fixtures remove
/// the same ones.
pub const REMOVED_VARIABLES: [&str; 29] = [
    // `git rev-parse --local-env-vars`
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_OBJECT_DIRECTORY",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_GRAFT_FILE",
    "GIT_INDEX_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_REPLACE_REF_BASE",
    "GIT_PREFIX",
    "GIT_SHALLOW_FILE",
    "GIT_COMMON_DIR",
    // Comparison, path matching and output
    "GIT_NAMESPACE",
    "GIT_ATTR_SOURCE",
    "GIT_EXTERNAL_DIFF",
    "GIT_DIFF_OPTS",
    "GIT_GLOB_PATHSPECS",
    "GIT_NOGLOB_PATHSPECS",
    "GIT_ICASE_PATHSPECS",
    "GIT_TRACE",
    "GIT_TRACE_SETUP",
    "GIT_TRACE_PERFORMANCE",
    "GIT_TRACE_REFS",
    "GIT_TRACE2",
    "GIT_TRACE2_EVENT",
    "GIT_TRACE2_PERF",
];

/// Fixed values: untranslated messages, no prompts, no index refresh, no fetch
/// from a partial clone's remote, and paths taken literally.
///
/// `GIT_NO_LAZY_FETCH` is newer than the oldest supported Git, so every
/// transport is blocked as well: a `GIT_ALLOW_PROTOCOL` that is set but empty
/// allows no protocol, and it overrides all `protocol.*` configuration.
const FIXED_VARIABLES: [(&str, &str); 7] = [
    ("LC_ALL", "C"),
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_OPTIONAL_LOCKS", "0"),
    ("GIT_NO_LAZY_FETCH", "1"),
    ("GIT_ALLOW_PROTOCOL", ""),
    ("GIT_LITERAL_PATHSPECS", "1"),
    ("GIT_ADVICE", "0"),
];

/// Keeps configured helpers and settings from altering or hiding differences.
const DIFF_OPTIONS: [&str; 5] = [
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "--no-relative",
    "--ignore-submodules=none",
];

/// The comparison commands. They are only reachable through [`Git::run_diff`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffCommand {
    Diff,
    DiffTree,
    DiffIndex,
    DiffFiles,
}

impl DiffCommand {
    const ALL: [Self; 4] = [Self::Diff, Self::DiffTree, Self::DiffIndex, Self::DiffFiles];

    fn name(self) -> &'static str {
        match self {
            Self::Diff => "diff",
            Self::DiffTree => "diff-tree",
            Self::DiffIndex => "diff-index",
            Self::DiffFiles => "diff-files",
        }
    }
}

/// Runs `git` in one directory.
#[derive(Clone, Debug)]
pub struct Git {
    program: OsString,
    dir: PathBuf,
    variables: Vec<(OsString, OsString)>,
}

/// What one command produced. A non-zero status is not yet an error.
#[derive(Debug)]
pub struct GitOutput {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    command: String,
    dir: PathBuf,
}

#[derive(Debug)]
pub enum GitError {
    NotInstalled {
        program: OsString,
    },
    /// The working directory is missing, is not a directory or cannot be read.
    Directory {
        dir: PathBuf,
        source: std::io::Error,
    },
    Spawn {
        source: std::io::Error,
    },
    NotARepository {
        dir: PathBuf,
        stderr: String,
    },
    Failed {
        command: String,
        status: ExitStatus,
        stderr: String,
    },
    /// A comparison command was passed to [`Git::run`].
    UseRunDiff {
        command: &'static str,
    },
}

impl Git {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            program: OsString::from("git"),
            dir: dir.into(),
            variables: Vec::new(),
        }
    }

    /// Uses another executable than the `git` found on `PATH`.
    pub fn program(mut self, program: impl Into<OsString>) -> Self {
        self.program = program.into();
        self
    }

    /// Sets a variable for every command, after the inherited ones are cleaned.
    pub fn env(mut self, name: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.variables.push((name.into(), value.into()));
        self
    }

    /// The same runner in another directory.
    pub fn at(&self, dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            ..self.clone()
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Runs a subcommand that does not compare content.
    pub fn run<S: AsRef<OsStr>>(&self, arguments: &[S]) -> Result<GitOutput, GitError> {
        let arguments = not_a_comparison(arguments)?;
        self.spawn(&arguments)
    }

    /// Like [`Git::run`], with `input` as the command's standard input.
    pub fn run_with_input<S: AsRef<OsStr>>(
        &self,
        arguments: &[S],
        input: &[u8],
    ) -> Result<GitOutput, GitError> {
        let arguments = not_a_comparison(arguments)?;
        self.check_dir()?;
        let output = feed(self.command(&arguments), input).map_err(|e| self.spawn_error(e))?;
        Ok(self.wrap(&arguments, output))
    }

    /// Runs a comparison with external diff and textconv helpers disabled.
    /// `arguments` follow the fixed options, so they can hold revisions and `--`.
    pub fn run_diff<S: AsRef<OsStr>>(
        &self,
        command: DiffCommand,
        arguments: &[S],
    ) -> Result<GitOutput, GitError> {
        let mut all = vec![OsStr::new(command.name())];
        all.extend(DIFF_OPTIONS.map(OsStr::new));
        all.extend(arguments.iter().map(AsRef::as_ref));
        self.spawn(&all)
    }

    fn spawn(&self, arguments: &[&OsStr]) -> Result<GitOutput, GitError> {
        // Checked first: a missing directory and a missing program both
        // surface as "not found" when the process is started.
        self.check_dir()?;
        let output = self
            .command(arguments)
            .output()
            .map_err(|error| self.spawn_error(error))?;
        Ok(self.wrap(arguments, output))
    }

    fn command(&self, arguments: &[&OsStr]) -> Command {
        let mut command = Command::new(&self.program);
        command.current_dir(&self.dir);
        command.args(GLOBAL_OPTIONS).args(arguments);
        for name in REMOVED_VARIABLES {
            command.env_remove(name);
        }
        command.envs(FIXED_VARIABLES);
        command.envs(self.variables.iter().map(|(name, value)| (name, value)));
        command
    }

    fn check_dir(&self) -> Result<(), GitError> {
        let error = match std::fs::metadata(&self.dir) {
            Ok(metadata) if metadata.is_dir() => return Ok(()),
            Ok(_) => std::io::Error::from(ErrorKind::NotADirectory),
            Err(error) => error,
        };
        Err(GitError::Directory {
            dir: self.dir.clone(),
            source: error,
        })
    }

    fn spawn_error(&self, error: std::io::Error) -> GitError {
        if error.kind() == ErrorKind::NotFound {
            return GitError::NotInstalled {
                program: self.program.clone(),
            };
        }
        GitError::Spawn { source: error }
    }

    fn wrap(&self, arguments: &[&OsStr], output: Output) -> GitOutput {
        let words: Vec<_> = arguments
            .iter()
            .map(|word| word.to_string_lossy())
            .collect();
        GitOutput {
            status: output.status,
            stdout: output.stdout,
            stderr: output.stderr,
            command: format!("git {}", words.join(" ")),
            dir: self.dir.clone(),
        }
    }
}

fn not_a_comparison<S: AsRef<OsStr>>(arguments: &[S]) -> Result<Vec<&OsStr>, GitError> {
    let first = arguments.first().map(AsRef::as_ref);
    let diff = DiffCommand::ALL
        .into_iter()
        .find(|diff| first == Some(OsStr::new(diff.name())));
    match diff {
        Some(diff) => Err(GitError::UseRunDiff {
            command: diff.name(),
        }),
        None => Ok(arguments.iter().map(AsRef::as_ref).collect()),
    }
}

/// Writes on a second thread while the output is read, so that neither side
/// waits for the other with a full pipe.
fn feed(mut command: Command, input: &[u8]) -> std::io::Result<Output> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().expect("stdin was requested");
    let (written, output) = std::thread::scope(|scope| {
        let writer = scope.spawn(move || stdin.write_all(input));
        let output = child.wait_with_output();
        (writer.join().expect("writing does not panic"), output)
    });
    let output = output?;
    // A command that fails early closes its input; its status says why.
    if output.status.success() {
        written?;
    }
    Ok(output)
}

impl GitOutput {
    /// Turns a non-zero status into an error that keeps Git's message.
    pub fn into_success(self) -> Result<Self, GitError> {
        if self.status.success() {
            return Ok(self);
        }
        Err(self.into_error())
    }

    /// The error for a status that the caller did not expect.
    pub fn into_error(self) -> GitError {
        let stderr = self.stderr_text();
        // Stable because the locale is fixed.
        if stderr.contains("not a git repository") {
            return GitError::NotARepository {
                dir: self.dir,
                stderr,
            };
        }
        GitError::Failed {
            command: self.command,
            status: self.status,
            stderr,
        }
    }

    pub fn stderr_text(&self) -> String {
        String::from_utf8_lossy(&self.stderr).trim_end().to_owned()
    }
}

impl Display for GitError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInstalled { program } => write!(
                f,
                "Git is not installed or not on PATH (could not start {})",
                program.to_string_lossy()
            ),
            Self::Directory { dir, source } => {
                write!(f, "cannot use directory {}: {source}", dir.display())
            }
            Self::Spawn { source } => write!(f, "could not start Git: {source}"),
            Self::NotARepository { dir, stderr } => {
                write!(f, "{} is not in a Git repository\n{stderr}", dir.display())
            }
            Self::Failed {
                command,
                status,
                stderr,
            } => write!(f, "`{command}` failed ({status})\n{stderr}"),
            Self::UseRunDiff { command } => {
                write!(f, "`git {command}` must be run through the diff builder")
            }
        }
    }
}

impl std::error::Error for GitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Directory { source, .. } | Self::Spawn { source } => Some(source),
            _ => None,
        }
    }
}
