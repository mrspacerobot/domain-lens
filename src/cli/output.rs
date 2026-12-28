//! Writes to the terminal or a pipe without panicking when that fails.

use std::io::{ErrorKind, Write, stderr, stdout};
use std::process::ExitCode;

/// Writes to standard output. An `Err` holds the status to end with: success
/// when the reader has gone, as with `| head`, and failure otherwise.
pub fn write(text: &str) -> Result<(), ExitCode> {
    let mut out = stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Err(ExitCode::SUCCESS),
        Err(error) => {
            write_error(&format!("cannot write the output: {error}"));
            Err(ExitCode::FAILURE)
        }
    }
}

pub fn write_error(message: &str) {
    // There is nowhere left to report a failure to write this.
    let _ = writeln!(stderr().lock(), "error: {message}");
}
