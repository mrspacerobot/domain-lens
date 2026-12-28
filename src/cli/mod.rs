//! The command line: the only place that reads the environment.

mod args;
mod changes;
mod output;
mod report;
mod state_dir;

use std::env;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;

use args::{Command, OpenArgs};
use domain_lens::git::{Git, inventory};
use domain_lens::review::{OpenRequest, OpenedReview, open_review};

const HELP: &str = "Domain Lens - review a branch against a fixed baseline

Usage: domain-lens [PATH] [--target REF] [--reset-base]
       domain-lens --help | --version

Shows the repository, worktree, branch, target and baseline for the worktree
that contains PATH (default: the current directory), then every file that
differs from the baseline in HEAD, the index or the working tree, including
untracked files that are not ignored. Without arguments it prints this help.

Options:
  --target REF   Compare with REF, and remember it for this branch and worktree
  --reset-base   Replace the remembered baseline with today's merge base
  -h, --help     Print help
  -V, --version  Print version

The target and baseline are kept in $XDG_STATE_HOME/domain-lens, or
~/.local/state/domain-lens. A detached HEAD needs --target every time.

The terminal viewer, editor and analyzer are not implemented yet.";

pub fn run(arguments: impl Iterator<Item = OsString>) -> ExitCode {
    match args::parse(arguments) {
        Ok(Command::Help) => finish(output::write(&format!("{HELP}\n"))),
        Ok(Command::Version) => finish(output::write(&format!(
            "domain-lens {}\n",
            env!("CARGO_PKG_VERSION")
        ))),
        Ok(Command::Open(arguments)) => finish(open(&arguments)),
        Err(problem) => {
            let problem = report::printable_lines(&problem);
            output::write_error(&format!("{problem}; use --help for usage"));
            ExitCode::from(2)
        }
    }
}

/// An `Err` already says how to end.
fn finish(result: Result<(), ExitCode>) -> ExitCode {
    result.map_or_else(|status| status, |()| ExitCode::SUCCESS)
}

fn open(arguments: &OpenArgs) -> Result<(), ExitCode> {
    let state_dir = state_dir::locate(env::var_os("XDG_STATE_HOME"), env::var_os("HOME"));
    let request = OpenRequest {
        target: arguments.target.as_deref(),
        reset_base: arguments.reset_base,
        state_dir: state_dir.as_deref(),
    };
    let git = Git::new(&arguments.path);
    let review = open_review(&git, request).map_err(|error| fail(&error.to_string()))?;
    output::write(&report::render(&review))?;
    list_changes(&git, &review)
}

fn list_changes(git: &Git, review: &OpenedReview) -> Result<(), ExitCode> {
    let root = Path::new(review.context.worktree.root.as_str());
    let changes = inventory(git, root, &review.context.resolved_baseline, &review.head)
        .map_err(|error| fail(&error.to_string()))?;
    output::write(&changes::render(&changes))
}

fn fail(message: &str) -> ExitCode {
    output::write_error(&report::printable_lines(message));
    ExitCode::FAILURE
}
