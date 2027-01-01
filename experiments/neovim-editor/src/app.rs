//! The application state and the life of its Neovim: starting, restarting and
//! noticing that it hangs.

mod events;
mod messages;

use std::collections::VecDeque;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use ratatui::layout::Rect;
use rmpv::Value;

use crate::document::{self, Document};
use crate::fixture::Fixture;
use crate::grid::Grid;
use crate::neovim::{Incoming, Neovim};
use crate::rpc::Message;
use crate::session::{self, Channel, Contents, Flag, Launch};
use crate::source::Source;

/// How often Neovim is asked whether it still answers.
const PING_EVERY: Duration = Duration::from_secs(1);
/// After this long without an answer, Neovim counts as hung.
const PING_LIMIT: Duration = Duration::from_secs(3);
/// Neovim cannot be made smaller than this.
const SMALLEST: (u16, u16) = (12, 2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Controls {
    Standard,
    Vim,
}

impl Controls {
    fn name(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Vim => "vim",
        }
    }
}

pub struct Config {
    pub program: PathBuf,
    pub scratch_parent: PathBuf,
    pub name: String,
    pub baseline: Vec<u8>,
    pub current: Vec<u8>,
    pub flag: Flag,
    pub controls: Controls,
    pub pane: Rect,
}

enum Ping {
    Due(Instant),
    Sent { id: u64, at: Instant },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quit {
    Idle,
    Checking(u64),
    Confirm,
}

pub struct App {
    // Stop Neovim before its private directory is removed by Source.
    neovim: Neovim,
    pub source: Source,
    pub grid: Grid,
    pub controls: Controls,
    pub message: String,
    pub quit: bool,
    pub responding: bool,
    pane: Rect,
    config: Config,
    inbox: Receiver<Incoming>,
    sender: Sender<Incoming>,
    backlog: VecDeque<Incoming>,
    ping: Ping,
    quitting: Quit,
    pointer_held: bool,
    /// Columns taken by Neovim's line numbers and change marks.
    gutter: u16,
    /// Set when Neovim has dropped the buffer and must be started again.
    buffer_lost: bool,
}

impl App {
    pub fn start(config: Config) -> io::Result<Self> {
        let text = |bytes| document::text_of(bytes).map_err(io::Error::other);
        text(&config.baseline)?;
        let document = Document::decode(&config.current).map_err(io::Error::other)?;
        let fixture = Fixture::create(&config.scratch_parent, &config.name, &config.current)?;
        let source = Source::new(fixture, &config.current, document);
        let (sender, inbox) = mpsc::channel();
        let mut backlog = VecDeque::new();
        let channel = Channel {
            inbox: &inbox,
            sender: &sender,
            backlog: &mut backlog,
        };
        let neovim = open(&config, &source, (1, config.pane), channel)?;
        let mut app = Self {
            source,
            grid: Grid::default(),
            controls: Controls::Vim,
            message: String::new(),
            quit: false,
            responding: true,
            pane: config.pane,
            neovim,
            inbox,
            sender,
            backlog,
            ping: Ping::Due(Instant::now() + PING_EVERY),
            quitting: Quit::Idle,
            pointer_held: false,
            buffer_lost: false,
            gutter: 0,
            config,
        };
        app.set_controls(app.config.controls);
        Ok(app)
    }

    /// The sender on which terminal events reach the application.
    pub fn sender(&self) -> Sender<Incoming> {
        self.sender.clone()
    }

    pub fn neovim_process_id(&self) -> u32 {
        self.neovim.process_id()
    }

    /// Handles what has arrived, waiting up to `wait` for the first item. True
    /// if the screen should be drawn again.
    pub fn pump(&mut self, wait: Duration) -> io::Result<bool> {
        let mut redraw = false;
        let mut next = self.backlog.pop_front();
        if next.is_none() {
            next = match self.inbox.recv_timeout(wait) {
                Ok(incoming) => Some(incoming),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return Err(io::Error::other("no input")),
            };
        }
        while let Some(incoming) = next {
            redraw |= self.handle(incoming)?;
            next = self
                .backlog
                .pop_front()
                .or_else(|| self.inbox.try_recv().ok());
        }
        Ok(self.check_health() || redraw)
    }

    pub fn handle(&mut self, incoming: Incoming) -> io::Result<bool> {
        match incoming {
            Incoming::Terminal(event) => Ok(self.on_terminal(event)),
            Incoming::Neovim { instance, message } if instance == self.neovim.instance() => {
                match message {
                    Some(message) => Ok(self.on_message(message)),
                    None => self.on_exit().map(|()| true),
                }
            }
            // Left over from a Neovim that was replaced.
            Incoming::Neovim { .. } => Ok(false),
        }
    }

    /// Neovim ended. A clean exit with everything saved quits; anything else
    /// starts it again with the host's copy, so no edit is lost with it.
    fn on_exit(&mut self) -> io::Result<()> {
        let clean = self
            .neovim
            .finished()
            .is_some_and(|status| status.success());
        let lost = std::mem::take(&mut self.buffer_lost);
        if clean && !self.source.dirty() && !lost {
            self.quit = true;
            return Ok(());
        }
        let channel = Channel {
            inbox: &self.inbox,
            sender: &self.sender,
            backlog: &mut self.backlog,
        };
        let next = (self.neovim.instance() + 1, self.pane);
        self.neovim = open(&self.config, &self.source, next, channel)?;
        self.responding = true;
        self.quitting = Quit::Idle;
        self.ping = Ping::Due(Instant::now() + PING_EVERY);
        self.set_controls(self.controls);
        self.message = match self.source.dirty() {
            true => "Neovim ended; unsaved edits restored (Ctrl+Q discards them).",
            false => "Neovim ended and was started again.",
        }
        .to_owned();
        Ok(())
    }

    /// Asks Neovim for a sign of life. True if the answer is overdue.
    fn check_health(&mut self) -> bool {
        match self.ping {
            Ping::Due(at) if Instant::now() >= at => {
                let id = self.neovim.request("nvim_get_mode", Vec::new());
                self.ping = Ping::Sent {
                    id,
                    at: Instant::now(),
                };
                false
            }
            Ping::Sent { at, .. } if self.responding && at.elapsed() > PING_LIMIT => {
                self.responding = false;
                self.message = "Neovim is not responding. Ctrl+Q restarts it.".to_owned();
                true
            }
            _ => false,
        }
    }

    /// Keeps unsaved edits when the program ends without the developer asking.
    pub fn recover(&mut self) -> io::Result<Option<PathBuf>> {
        if !self.source.dirty() || self.quit {
            return Ok(None);
        }
        let bytes = self.source.document().encode();
        self.source.fixture.recover(&bytes).map(Some)
    }

    /// Sends a request whose answer a test can wait for.
    pub fn request(&mut self, method: &str, params: Vec<Value>) -> u64 {
        self.neovim.request(method, params)
    }

    /// Handles everything until the answer to `wanted` arrives, and returns it.
    pub fn wait_for(&mut self, wanted: u64, limit: Duration) -> io::Result<Value> {
        let deadline = Instant::now() + limit;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let incoming = match self.backlog.pop_front() {
                Some(incoming) => incoming,
                None => self.inbox.recv_timeout(left).map_err(io::Error::other)?,
            };
            match incoming {
                Incoming::Neovim {
                    instance,
                    message: Some(Message::Response { id, error, result }),
                } if instance == self.neovim.instance() && id == wanted => {
                    return match error {
                        Value::Nil => Ok(result),
                        error => Err(io::Error::other(error.to_string())),
                    };
                }
                other => {
                    self.handle(other)?;
                }
            }
        }
    }
}

fn open(
    config: &Config,
    source: &Source,
    (instance, pane): (u32, Rect),
    channel: Channel<'_>,
) -> io::Result<Neovim> {
    let home = source.fixture.home();
    let launch = Launch {
        program: &config.program,
        home: &home,
        instance,
        size: grid_size(pane),
    };
    let saved = source
        .dirty()
        .then(|| Document::decode(source.saved_bytes()))
        .transpose()
        .map_err(io::Error::other)?;
    let contents = Contents {
        name: &config.name,
        baseline: document::text_of(&config.baseline).map_err(io::Error::other)?,
        document: source.document(),
        saved: saved.as_ref(),
        flag: &config.flag,
    };
    session::open(launch, contents, channel)
}

fn grid_size(pane: Rect) -> (u16, u16) {
    (pane.width.max(SMALLEST.0), pane.height.max(SMALLEST.1))
}
