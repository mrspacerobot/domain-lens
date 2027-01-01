//! One running Neovim: requests to it, and its messages on the shared inbox.

use std::collections::VecDeque;
use std::io;
use std::path::Path;
use std::process::{Child, ExitStatus};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::Event;
use rmpv::Value;

use crate::process;
use crate::rpc::{self, Message};

/// Everything the application waits for.
pub enum Incoming {
    Terminal(Event),
    /// `None` when that Neovim has closed its output.
    Neovim {
        instance: u32,
        message: Option<Message>,
    },
}

const STARTUP_LIMIT: Duration = Duration::from_secs(5);

pub struct Neovim {
    child: Child,
    input: Sender<Value>,
    instance: u32,
    next_id: u64,
}

impl Neovim {
    pub fn start(
        program: &Path,
        home: &Path,
        (instance, inbox): (u32, Sender<Incoming>),
    ) -> io::Result<Self> {
        let mut child = process::start(program, home)?;
        let mut stdin = child.stdin.take().ok_or_else(closed)?;
        let output = child.stdout.take().ok_or_else(closed)?;
        let (input, outgoing) = mpsc::channel();
        // A stopped child can fill its pipe during a paste. Keep writes in
        // order but off the event loop so its hang detector can still run.
        thread::spawn(move || {
            for message in outgoing {
                if rpc::write(&mut stdin, &message).is_err() {
                    break;
                }
            }
        });
        thread::spawn(move || {
            let send = |message| inbox.send(Incoming::Neovim { instance, message });
            rpc::read_all(output, |message| send(Some(message)).is_ok());
            let _ = send(None);
        });
        Ok(Self {
            child,
            input,
            instance,
            next_id: 0,
        })
    }

    pub fn instance(&self) -> u32 {
        self.instance
    }

    pub fn process_id(&self) -> u32 {
        self.child.id()
    }

    /// Sends without waiting; the response arrives on the inbox with this id.
    pub fn request(&mut self, method: &str, params: Vec<Value>) -> u64 {
        self.next_id += 1;
        let message = rpc::request(self.next_id, method, params);
        // A Neovim that is gone is reported by its closed output.
        let _ = self.input.send(message);
        self.next_id
    }

    pub fn respond(&mut self, id: u64, result: Value) {
        let _ = self.input.send(rpc::response(id, Value::Nil, result));
    }

    /// Waits for the answer, for use during startup only. Anything else that
    /// arrives meanwhile is kept for the event loop.
    pub fn call(
        &mut self,
        (inbox, backlog): (&Receiver<Incoming>, &mut VecDeque<Incoming>),
        method: &str,
        params: Vec<Value>,
    ) -> io::Result<Value> {
        let wanted = self.request(method, params);
        let deadline = Instant::now() + STARTUP_LIMIT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let incoming = inbox.recv_timeout(left).map_err(|_| silent(method))?;
            match incoming {
                Incoming::Neovim {
                    instance,
                    message: None,
                } if instance == self.instance => return Err(closed()),
                Incoming::Neovim {
                    instance,
                    message: Some(Message::Response { id, error, result }),
                } if instance == self.instance && id == wanted => {
                    return match error {
                        Value::Nil => Ok(result),
                        error => Err(io::Error::other(format!("{method}: {error}"))),
                    };
                }
                other => backlog.push_back(other),
            }
        }
    }

    /// Ends the process if it is still running and waits for it.
    pub fn stop(&mut self) -> Option<ExitStatus> {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
        }
        self.child.wait().ok()
    }

    /// Waits for a process that has closed its output, without forcing it.
    pub fn finished(&mut self) -> Option<ExitStatus> {
        let deadline = Instant::now() + STARTUP_LIMIT;
        while Instant::now() < deadline {
            if let Ok(Some(status)) = self.child.try_wait() {
                return Some(status);
            }
            thread::sleep(Duration::from_millis(5));
        }
        self.stop()
    }
}

impl Drop for Neovim {
    fn drop(&mut self) {
        self.stop();
    }
}

fn closed() -> io::Error {
    io::Error::new(io::ErrorKind::BrokenPipe, "Neovim ended")
}

fn silent(method: &str) -> io::Error {
    let message = format!("Neovim did not answer {method}");
    io::Error::new(io::ErrorKind::TimedOut, message)
}
