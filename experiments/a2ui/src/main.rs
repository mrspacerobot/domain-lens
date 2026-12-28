//! Prints what the test backend shows for a surface file:
//! `cargo run --locked -- surfaces/review.json 80 24 [next|previous|mark|up|down]...`

use std::process::ExitCode;

use a2ui_prototype::host::{Input, ReviewState};
use a2ui_prototype::resolve::View;
use a2ui_prototype::{decode, render, resolve};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<String, String> {
    let [path, width, height, inputs @ ..] = args else {
        return Err(
            "usage: <surface.json> <width> <height> [next|previous|mark|up|down]...".to_owned(),
        );
    };
    let size = |text: &str| text.parse::<u16>().map_err(|error| error.to_string());
    let (width, height) = (size(width)?, size(height)?);
    let json = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let view = match decode::decode(&json) {
        Ok(surface) => resolve::resolve(&surface),
        Err(problem) => resolve::rejected(problem),
    };
    let mut state = ReviewState::default();
    for input in inputs {
        apply(&mut state, &view, (width, height), input)?;
    }
    Ok(render::to_text(&view, &state, width, height))
}

/// One input, on a screen of `size`.
fn apply(
    state: &mut ReviewState,
    view: &View,
    size: (u16, u16),
    input: &str,
) -> Result<(), String> {
    let half = isize::try_from(size.1 / 2).map_err(|error| error.to_string())?;
    match input {
        "up" => render::scroll_by(state, view, size, -half),
        "down" => render::scroll_by(state, view, size, half),
        _ => {
            if let Some(action) = state.input(parse(input)?, view, size) {
                state.apply(action);
            }
        }
    }
    Ok(())
}

fn parse(input: &str) -> Result<Input, String> {
    match input {
        "next" => Ok(Input::Next),
        "previous" => Ok(Input::Previous),
        "mark" => Ok(Input::Mark),
        other => Err(format!("unknown input {other}")),
    }
}
