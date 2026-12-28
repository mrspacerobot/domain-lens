//! `inline-editor [--vim] [--keep]`. Edits a temporary copy of the ski example.

use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use inline_editor::app::App;
use inline_editor::render::{self, Flow};
use inline_editor::terminal::Session;
use ratatui::crossterm::event;
use ratatui::{DefaultTerminal, Terminal, backend::CrosstermBackend};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

const BASELINE: &str = include_str!("../../../examples/ski_flow.py");
const CURRENT: &str = include_str!("../fixtures/ski_current.py");
const USAGE: &str = "usage: inline-editor [--vim] [--keep]";

/// `Fail*` exist so the terminal pass can check restoration.
#[derive(Default)]
struct Options {
    vim: bool,
    keep: bool,
    fail_with_error: bool,
    fail_with_panic: bool,
}

fn options() -> Result<Options, String> {
    let mut options = Options::default();
    for argument in std::env::args().skip(1) {
        match argument.as_str() {
            "--vim" => options.vim = true,
            "--keep" => options.keep = true,
            "--fail-with-error" => options.fail_with_error = true,
            "--fail-with-panic" => options.fail_with_panic = true,
            _ => return Err(USAGE.to_owned()),
        }
    }
    Ok(options)
}

fn main() -> Result<(), Box<dyn Error>> {
    let options = options()?;
    let mut app = App::new(&std::env::temp_dir(), BASELINE, CURRENT)?;
    if options.vim {
        app.editor.toggle_vim();
    }
    let flow = Flow::example()?;
    println!("editing disposable copy {}", app.fixture.path().display());
    if options.keep {
        app.fixture.keep();
    }
    run(&mut app, &flow, &options)
}

fn run(app: &mut App, flow: &Flow, options: &Options) -> Result<(), Box<dyn Error>> {
    let stop = stop_signals()?;
    let _session = Session::enter()?;
    let mut terminal: DefaultTerminal = Terminal::new(CrosstermBackend::new(std::io::stdout()))?;
    while !app.quit && !stop.load(Ordering::Relaxed) {
        terminal.draw(|frame| render::draw(frame, app, flow))?;
        if options.fail_with_error {
            return Err("requested test error".into());
        }
        assert!(!options.fail_with_panic, "requested test panic");
        if event::poll(Duration::from_millis(200))? {
            app.on_event(event::read()?);
        }
    }
    Ok(())
}

/// Ends the loop on a signal, so the terminal and the copy are cleaned up.
fn stop_signals() -> std::io::Result<Arc<AtomicBool>> {
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [SIGTERM, SIGINT, SIGHUP] {
        signal_hook::flag::register(signal, Arc::clone(&stop))?;
    }
    Ok(stop)
}
