//! The command line: the only place that reads the environment.

mod args;
mod report;
mod state_dir;

use std::env;
use std::ffi::OsString;
use std::process::ExitCode;

use args::{Command, OpenArgs};
use domain_lens::git::Git;
use domain_lens::review::{OpenRequest, open_review};

const HELP: &str = "Domain Lens - review a branch against a fixed baseline

Usage: domain-lens [PATH] [--target REF] [--reset-base]
       domain-lens --help | --version

Shows the repository, worktree, branch, target and baseline for the worktree
that contains PATH (default: the current directory). Without arguments it
prints this help.

Options:
  --target REF   Compare with REF, and remember it for this branch and worktree
  --reset-base   Replace the remembered baseline with today's merge base
  -h, --help     Print help
  -V, --version  Print version

The target and baseline are kept in $XDG_STATE_HOME/domain-lens, or
~/.local/state/domain-lens. A detached HEAD needs --target every time.

The terminal viewer, editor, change inventory, and analyzer are not implemented yet.";

pub fn run(arguments: impl Iterator<Item = OsString>) -> ExitCode {
    match args::parse(arguments) {
        Ok(Command::Help) => println!("{HELP}"),
        Ok(Command::Version) => println!("domain-lens {}", env!("CARGO_PKG_VERSION")),
        Ok(Command::Open(arguments)) => return open(&arguments),
        Err(problem) => {
            let problem = report::printable_lines(&problem);
            eprintln!("error: {problem}; use --help for usage");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}

fn open(arguments: &OpenArgs) -> ExitCode {
    let state_dir = state_dir::locate(env::var_os("XDG_STATE_HOME"), env::var_os("HOME"));
    let request = OpenRequest {
        target: arguments.target.as_deref(),
        reset_base: arguments.reset_base,
        state_dir: state_dir.as_deref(),
    };
    match open_review(&Git::new(&arguments.path), request) {
        Ok(review) => {
            print!("{}", report::render(&review));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {}", report::printable_lines(&error.to_string()));
            ExitCode::FAILURE
        }
    }
}
