//! What the developer does. The surface cannot reach any of this state.

use std::collections::BTreeSet;

use domain_lens::model::flow::FlagId;

use crate::render;
use crate::resolve::{Flags, View};

#[derive(Clone, Copy, Debug)]
pub enum Input {
    Next,
    Previous,
    Mark,
}

/// A local action of `ReviewFlags`, returned for the host to carry out.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    MarkLookedAt(FlagId),
}

#[derive(Debug, Default)]
pub struct ReviewState {
    /// An index into the listed flags; `None` leaves the view at the top.
    pub selected: Option<usize>,
    /// The first body line shown; `None` follows the selected flag.
    pub scroll: Option<usize>,
    looked_at: BTreeSet<FlagId>,
}

impl ReviewState {
    /// Moves the selection, or returns the action the input asks for. `size`
    /// is the screen the developer sees: a flag that is not on it is not marked
    /// but brought back into view.
    pub fn input(&mut self, input: Input, view: &View, size: (u16, u16)) -> Option<Action> {
        let Flags::Listed(rows) = &view.flags else {
            return None;
        };
        let last = rows.len().checked_sub(1)?;
        if matches!(input, Input::Next | Input::Previous) {
            self.scroll = None;
        }
        match input {
            Input::Next => self.selected = Some(self.selected.map_or(0, |at| last.min(at + 1))),
            Input::Previous => {
                self.selected = Some(self.selected.map_or(0, |at| at.saturating_sub(1)))
            }
            Input::Mark => return self.mark(view, size),
        }
        None
    }

    /// Marks the selected flag if it is on screen; otherwise returns to it.
    fn mark(&mut self, view: &View, size: (u16, u16)) -> Option<Action> {
        let Flags::Listed(rows) = &view.flags else {
            return None;
        };
        let row = rows.get(self.selected?)?;
        if !render::selected_in_view(self, view, size) {
            self.scroll = None;
            return None;
        }
        Some(Action::MarkLookedAt(row.id.0.clone()))
    }

    pub fn apply(&mut self, action: Action) {
        let Action::MarkLookedAt(flag) = action;
        self.looked_at.insert(flag);
    }

    pub fn is_looked_at(&self, flag: &FlagId) -> bool {
        self.looked_at.contains(flag)
    }
}
