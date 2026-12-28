//! The demo at both sizes matches the captures in docs/validation. Set
//! WRITE_CAPTURES to write them again.

mod common;

use common::Setup;
use ratatui::crossterm::event::KeyCode::PageDown;

const BASELINE: &str = include_str!("../../../examples/ski_flow.py");
const CURRENT: &str = include_str!("../fixtures/ski_current.py");

fn check(name: &str, screen: Vec<String>) {
    let path = format!(
        "{}/../../docs/validation/dl-03-captures/{name}.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    let trimmed: String = screen
        .iter()
        .map(|row| format!("{}\n", row.trim_end()))
        .collect();
    if std::env::var_os("WRITE_CAPTURES").is_some() {
        std::fs::write(&path, &trimmed).expect("capture written");
    }
    let capture = std::fs::read_to_string(&path).expect("capture");
    assert_eq!(trimmed, capture, "{name}");
}

#[test]
fn the_demo_matches_its_captures() {
    for (size, pages) in [((80, 24), 1), ((140, 40), 0)] {
        let flagged = CURRENT
            .lines()
            .position(|line| line.contains("fetch(name)"));
        let setup = Setup::standard(CURRENT).against(BASELINE).sized(size);
        let mut h = setup.flagged(flagged.expect("the flagged line")).start();
        // At 80x24 the deletions start below the first screen.
        (0..pages).for_each(|_| h.press(PageDown));
        check(&format!("neovim-{}x{}", size.0, size.1), h.screen());
    }
}
