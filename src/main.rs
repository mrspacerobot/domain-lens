mod cli;

use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    cli::run(env::args_os().skip(1))
}
