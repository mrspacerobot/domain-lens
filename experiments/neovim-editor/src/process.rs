//! Starting Neovim so that neither the developer's configuration nor anything
//! in the reviewed repository is read.

use std::env;
use std::ffi::OsString;
use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// Oldest release that documents every feature used here (`virt_lines_overflow`
/// and `messagesopt`).
pub const OLDEST: (u64, u64) = (0, 11);

const PRIVATE_DIRECTORIES: [(&str, &str); 7] = [
    ("XDG_CONFIG_HOME", "config"),
    ("XDG_CONFIG_DIRS", "config-dirs"),
    ("XDG_DATA_HOME", "data"),
    ("XDG_DATA_DIRS", "data-dirs"),
    ("XDG_STATE_HOME", "state"),
    ("XDG_CACHE_HOME", "cache"),
    ("XDG_RUNTIME_DIR", "run"),
];

/// Looks only at absolute entries of PATH, so a `nvim` planted in the directory
/// Domain Lens was started from is never run.
pub fn find() -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    env::split_paths(&path)
        .filter(|directory| directory.is_absolute())
        .map(|directory| directory.join("nvim"))
        .find(|candidate| candidate.is_file())
}

/// `home` is a private directory that holds everything Neovim might write.
pub fn start(program: &Path, home: &Path) -> io::Result<Child> {
    // A relative socket stays in the private home even when its absolute
    // path is longer than Linux's Unix socket address limit.
    let socket = "./editor.sock";
    match fs::remove_file(home.join(socket)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut command = Command::new(program);
    command
        .args([
            "--embed", "--clean", "-u", "NONE", "-i", "NONE", "-n", "--listen", socket,
        ])
        .env_clear()
        .env("PATH", absolute_path_entries()?)
        .env("HOME", home)
        .env("NVIM_LOG_FILE", home.join("log"))
        .current_dir(home);
    for (variable, name) in PRIVATE_DIRECTORIES {
        let directory = home.join(name);
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&directory)?;
        command.env(variable, directory);
    }
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
}

fn absolute_path_entries() -> io::Result<OsString> {
    let path = env::var_os("PATH").unwrap_or_default();
    let absolute = env::split_paths(&path).filter(|entry| entry.is_absolute());
    env::join_paths(absolute).map_err(io::Error::other)
}
