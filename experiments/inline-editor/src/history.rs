//! Undo and redo as a list of exact replacements, so undoing everything gives
//! back the original bytes.

#[derive(Clone, Debug)]
pub(crate) struct Edit {
    pub at: usize,
    pub removed: String,
    pub inserted: String,
}

#[derive(Clone, Debug)]
pub(crate) struct Step {
    pub edits: Vec<Edit>,
    pub cursor_before: usize,
    pub cursor_after: usize,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct History {
    done: Vec<Step>,
    undone: Vec<Step>,
    /// Whether the next edit may join the last step.
    open: bool,
    /// Whether an edit was recorded since the group was last closed. A key
    /// that changed nothing must not reopen an older, unrelated step.
    recorded: bool,
}

impl History {
    /// A new edit always discards redo: replaying it over different text
    /// would corrupt the source.
    pub fn record(&mut self, step: Step) {
        self.undone.clear();
        self.recorded = true;
        match self.done.last_mut() {
            Some(last) if self.open => {
                last.cursor_after = step.cursor_after;
                last.edits.extend(step.edits);
            }
            _ => self.done.push(step),
        }
    }

    /// Ends the current group; the next edit starts a new step.
    pub fn close(&mut self) {
        (self.open, self.recorded) = (false, false);
    }

    /// Lets edits after the next one join it, until [`History::close`].
    pub fn keep_open(&mut self) {
        self.open = self.recorded;
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn undo(&mut self, text: &mut String) -> Option<usize> {
        self.close();
        let step = self.done.pop()?;
        for edit in step.edits.iter().rev() {
            let range = edit.at..edit.at + edit.inserted.len();
            text.replace_range(range, &edit.removed);
        }
        let cursor = step.cursor_before;
        self.undone.push(step);
        Some(cursor)
    }

    pub fn redo(&mut self, text: &mut String) -> Option<usize> {
        self.close();
        let step = self.undone.pop()?;
        for edit in &step.edits {
            let range = edit.at..edit.at + edit.removed.len();
            text.replace_range(range, &edit.inserted);
        }
        let cursor = step.cursor_after;
        self.done.push(step);
        Some(cursor)
    }
}
