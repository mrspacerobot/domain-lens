//! `neovim-editor [--vim] [--keep] [--nvim PATH] [--open FILE --baseline FILE]`.
//! Edits a temporary copy; no file named on the command line is ever written.

use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use neovim_editor::Flag;
use neovim_editor::app::{App, Config, Controls};
use neovim_editor::flow::Flow;
use neovim_editor::neovim::Incoming;
use neovim_editor::terminal::Session;
use neovim_editor::{hangup, process, render};
use ratatui::crossterm::{event, terminal};
use ratatui::layout::Rect;
use ratatui::{DefaultTerminal, Terminal, backend::CrosstermBackend};

const BASELINE: &str = include_str!("../../../examples/ski_flow.py");
const CURRENT: &str = include_str!("../fixtures/ski_current.py");
const FLAGGED_LINE: &str = "snowfall = self.gateway.fetch(name)";
const REASON: &str = "!! look first (agent): an unknown resort now reads as 0 cm";
const USAGE: &str =
    "usage: neovim-editor [--vim] [--keep] [--nvim PATH] [--open FILE] [--baseline FILE]";
/// How long the loop waits before checking for signals and a hung Neovim.
const TICK: Duration = Duration::from_millis(100);

struct Options {
    controls: Controls,
    keep: bool,
    program: Option<PathBuf>,
    open: Option<PathBuf>,
    baseline: Option<PathBuf>,
}

fn options() -> Result<Options, String> {
    let mut options = Options {
        controls: Controls::Standard,
        keep: false,
        program: None,
        open: None,
        baseline: None,
    };
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        let mut path = || arguments.next().map(PathBuf::from).ok_or(USAGE);
        match argument.as_str() {
            "--vim" => options.controls = Controls::Vim,
            "--keep" => options.keep = true,
            "--nvim" => options.program = Some(path()?),
            "--open" => options.open = Some(path()?),
            "--baseline" => options.baseline = Some(path()?),
            _ => return Err(USAGE.to_owned()),
        }
    }
    Ok(options)
}

fn read_or(path: Option<&PathBuf>, example: &str) -> Result<Vec<u8>, String> {
    let Some(path) = path else {
        return Ok(example.into());
    };
    std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn config(options: &Options) -> Result<Config, Box<dyn Error>> {
    let current = read_or(options.open.as_ref(), CURRENT)?;
    let baseline = match (&options.baseline, &options.open) {
        (Some(path), _) => read_or(Some(path), BASELINE)?,
        (None, Some(_)) => current.clone(),
        (None, None) => BASELINE.as_bytes().to_vec(),
    };
    let is_demo = options.open.is_none() && options.baseline.is_none();
    let flagged = CURRENT.lines().position(|line| line.contains(FLAGGED_LINE));
    let name = options.open.as_ref().and_then(|path| path.file_name());
    let name = name.map_or("ski_flow.py".into(), |name| name.to_string_lossy());
    let program = options.program.clone().or_else(process::find);
    let missing = "Domain Lens needs Neovim, and found no `nvim` in PATH";
    let (width, height) = terminal::size()?;
    Ok(Config {
        program: program.ok_or(missing)?,
        scratch_parent: std::env::temp_dir(),
        name: name.into_owned(),
        baseline,
        current,
        flag: Flag {
            row: flagged.unwrap_or(0),
            text: if is_demo { REASON } else { "" }.to_owned(),
        },
        controls: options.controls,
        pane: render::editor_area(Rect::new(0, 0, width, height)),
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    if let Err(error) = start() {
        eprintln!("neovim-editor: {error}");
        std::process::exit(1);
    }
    Ok(())
}

fn start() -> Result<(), Box<dyn Error>> {
    let options = options()?;
    let mut app = App::start(config(&options)?)?;
    let flow = Flow::example()?;
    println!(
        "editing disposable copy {}",
        app.source.fixture.path().display()
    );
    if options.keep {
        app.source.fixture.keep();
    }
    let ended = run(&mut app, &flow);
    if let Some(path) = app.recover()? {
        eprintln!("unsaved edits kept in {}", path.display());
    }
    ended
}

fn run(app: &mut App, flow: &Flow) -> Result<(), Box<dyn Error>> {
    let stop = hangup::watch(app.source.fixture.cleanup())?;
    let _session = Session::enter()?;
    let mut terminal: DefaultTerminal = Terminal::new(CrosstermBackend::new(std::io::stdout()))?;
    let events = app.sender();
    thread::spawn(move || {
        while let Ok(event) = event::read() {
            if events.send(Incoming::Terminal(event)).is_err() {
                break;
            }
        }
    });
    let mut redraw = true;
    while !app.quit && !stop.load(Ordering::Relaxed) {
        if redraw {
            terminal.draw(|frame| {
                app.set_pane(render::editor_area(frame.area()));
                render::draw(frame, app, flow);
            })?;
        }
        redraw = app.pump(TICK)?;
    }
    Ok(())
}
