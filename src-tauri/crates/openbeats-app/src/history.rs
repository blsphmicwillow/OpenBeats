//! Undo and redo, ported from `pushHistory` / `undo` / `redo` in `src/store.ts`:
//! up to 60 snapshots each way, and edits sharing a coalesce key within 900 ms
//! (a knob drag, typing) collapse into one step.

use crate::model::Project;
use std::time::{Duration, Instant};

const LIMIT: usize = 60;
const COALESCE: Duration = Duration::from_millis(900);

#[derive(Default)]
pub struct History {
    past: Vec<Project>,
    future: Vec<Project>,
    last_key: Option<String>,
    last_at: Option<Instant>,
}

impl History {
    /// Records `current` before an edit. Returns false when the edit was folded
    /// into the previous step.
    pub fn push(&mut self, current: &Project, coalesce: Option<&str>, now: Instant) -> bool {
        let recent = self
            .last_at
            .is_some_and(|at| now.duration_since(at) < COALESCE);
        if coalesce.is_some() && coalesce == self.last_key.as_deref() && recent {
            self.last_at = Some(now);
            return false;
        }
        self.last_key = coalesce.map(str::to_owned);
        self.last_at = Some(now);
        self.past.push(current.clone());
        if self.past.len() > LIMIT {
            self.past.remove(0);
        }
        self.future.clear();
        true
    }

    pub fn undo(&mut self, current: &Project) -> Option<Project> {
        let prev = self.past.pop()?;
        self.future.insert(0, current.clone());
        self.future.truncate(LIMIT);
        self.last_key = None;
        Some(prev)
    }

    pub fn redo(&mut self, current: &Project) -> Option<Project> {
        if self.future.is_empty() {
            return None;
        }
        let next = self.future.remove(0);
        self.past.push(current.clone());
        if self.past.len() > LIMIT {
            self.past.remove(0);
        }
        self.last_key = None;
        Some(next)
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
