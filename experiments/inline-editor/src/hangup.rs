//! Ends the program when a signal arrives or the terminal disappears.
//!
//! crossterm's `event::poll` never returns after the terminal hangs up (it
//! rereads end of input for ever), so this cannot be left to the event loop.

use std::fs::File;
use std::io::{self, IsTerminal};
use std::os::fd::{AsFd, BorrowedFd};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

use crate::fixture::Cleanup;
use crate::terminal as screen;

const INTERVAL: Timespec = Timespec {
    tv_sec: 0,
    tv_nsec: 100_000_000,
};
/// Time for the event loop to end by itself and restore the terminal.
const GRACE: Duration = Duration::from_secs(1);

/// Returns the flag that tells the event loop to stop. If the loop is stuck,
/// the copy is removed and the process ends from here.
pub fn watch(copy: Cleanup) -> io::Result<Arc<AtomicBool>> {
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [SIGTERM, SIGINT, SIGHUP] {
        signal_hook::flag::register(signal, Arc::clone(&stop))?;
    }
    // The same terminal crossterm reads.
    let tty = match io::stdin().is_terminal() {
        true => None,
        false => Some(File::open("/dev/tty")?),
    };
    let flag = Arc::clone(&stop);
    thread::spawn(move || {
        let stdin = io::stdin();
        let terminal = tty.as_ref().map_or(stdin.as_fd(), AsFd::as_fd);
        while !flag.load(Ordering::Relaxed) && !hung_up(terminal) {}
        flag.store(true, Ordering::Relaxed);
        thread::sleep(GRACE);
        copy.remove();
        restore_terminal();
        std::process::exit(1);
    });
    Ok(stop)
}

// The stuck loop may hold stdout, so this does not wait for ever.
fn restore_terminal() {
    let (done, restored) = mpsc::channel();
    thread::spawn(move || {
        screen::restore();
        let _ = done.send(());
    });
    let _ = restored.recv_timeout(GRACE);
}

/// Waits up to `INTERVAL` for the terminal to hang up.
fn hung_up(terminal: BorrowedFd<'_>) -> bool {
    let mut watched = [PollFd::from_borrowed_fd(terminal, PollFlags::empty())];
    match poll(&mut watched, Some(&INTERVAL)) {
        Ok(_) => watched[0]
            .revents()
            .intersects(PollFlags::HUP | PollFlags::ERR),
        Err(_) => {
            thread::sleep(GRACE / 10);
            false
        }
    }
}
