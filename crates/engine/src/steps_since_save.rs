//! The undo steps between the last save and the current document, for the unsaved-changes question

use crate::Session;

/// The steps that changed the document since its last save, oldest first
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StepsSinceSave {
    /// Steps made after the save
    pub done: Vec<String>,
    /// Steps of the saved document that were undone
    pub undone: Vec<String>,
    /// Some steps since the save left the history (its step limit), so the lists miss them
    pub older_left_out: bool,
}

impl StepsSinceSave {
    /// How many steps are listed
    pub fn len(&self) -> usize {
        self.done.len() + self.undone.len()
    }

    /// Whether no step is listed
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Session {
    /// The history's position: every step before the current document, also those the step limit dropped
    fn history_position(&self) -> u64 {
        self.history_base + self.undo.len() as u64
    }

    /// Record the current document as the saved one
    pub fn mark_saved(&mut self) {
        self.saved_at = self.history_position();
        self.saved_lost.clear();
        self.modified = false;
    }

    /// Whether the current document is where the last save left the history
    pub(crate) fn at_saved_point(&self) -> bool {
        self.history_position() == self.saved_at && self.saved_lost.is_empty()
    }

    /// Before the redo steps go: the saved document's undone steps among them stay listed
    pub(crate) fn leave_saved_branch(&mut self) {
        let position = self.history_position();
        if position >= self.saved_at {
            return;
        }

        self.saved_lost = self.undone_past_save();
        self.saved_at = position;
    }

    /// The saved document's undone steps, oldest first: those still in the redo history, then those a new step replaced
    fn undone_past_save(&self) -> Vec<String> {
        let past = self.saved_at.saturating_sub(self.history_position());
        let past = usize::try_from(past).unwrap_or(usize::MAX);
        let redone = self.redo.iter().rev().take(past).map(|(label, _)| label.clone());
        redone.chain(self.saved_lost.iter().cloned()).collect()
    }

    /// The steps between the last save (or the project's opening) and the current document
    pub fn steps_since_save(&self) -> StepsSinceSave {
        let position = self.history_position();
        let mut steps = StepsSinceSave { undone: self.undone_past_save(), ..Default::default() };
        if position >= self.saved_at {
            let first = self.saved_at.saturating_sub(self.history_base);
            let first = usize::try_from(first).unwrap_or(usize::MAX);
            steps.done = self.undo.iter().skip(first).map(|(label, _)| label.clone()).collect();
            steps.older_left_out = self.saved_at < self.history_base;
        }

        steps
    }
}

#[cfg(test)]
mod tests {
    use crate::Session;

    fn session() -> Session {
        Session::new_project("Since", texturecraft_geom::primitives::cube(1.0), "builtin:cube", None, 128).unwrap()
    }

    fn rename(session: &mut Session, label: &str, name: &str, merge: bool) {
        session
            .edit_merging(label, merge, |s| {
                s.doc.project.name = name.into();
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn steps_since_save_lists_new_steps() {
        let mut s = session();
        rename(&mut s, "Before", "a", false);
        s.mark_saved();
        assert!(s.steps_since_save().is_empty());

        rename(&mut s, "First", "b", false);
        rename(&mut s, "Second", "c", false);
        let steps = s.steps_since_save();
        assert_eq!(steps.done, ["First", "Second"]);
        assert!(steps.undone.is_empty() && !steps.older_left_out);

        s.undo().unwrap();
        s.undo().unwrap();
        assert!(s.steps_since_save().is_empty(), "back at the saved document");
    }

    #[test]
    fn undo_past_save_lists_undone_steps() {
        let mut s = session();
        rename(&mut s, "One", "a", false);
        rename(&mut s, "Two", "b", false);
        s.mark_saved();
        s.undo().unwrap();
        assert_eq!(s.steps_since_save().undone, ["Two"]);

        // A new step drops the redo history; the undone step still differs from the save
        rename(&mut s, "Three", "c", false);
        let steps = s.steps_since_save();
        assert_eq!(steps.undone, ["Two"]);
        assert_eq!(steps.done, ["Three"]);

        s.undo().unwrap();
        s.undo().unwrap();
        assert_eq!(s.steps_since_save().undone, ["One", "Two"]);
    }

    #[test]
    fn a_merged_edit_after_undoing_past_the_save_keeps_the_undone_steps() {
        let mut s = session();
        rename(&mut s, "Drag", "a", true);
        rename(&mut s, "Next", "b", false);
        s.mark_saved();
        s.undo().unwrap();

        // The drag continues its step, and the redo history goes
        rename(&mut s, "Drag", "c", true);

        assert_eq!(s.steps_since_save().undone, ["Next"]);
    }

    #[test]
    fn merge_after_save_starts_a_step() {
        let mut s = session();
        rename(&mut s, "Drag", "a", true);
        s.mark_saved();

        rename(&mut s, "Drag", "b", true);
        rename(&mut s, "Drag", "c", true);
        assert_eq!(s.steps_since_save().done, ["Drag"], "the drag after the save is its own step");

        s.undo().unwrap();
        assert_eq!(s.doc.project.name, "a", "undo returns to the saved document");
    }

    #[test]
    fn trimmed_history_says_older_steps() {
        let mut s = session();
        s.mark_saved();

        let limit = crate::history_limit::history_steps() as usize;
        for i in 0..=limit {
            rename(&mut s, &format!("Step {i}"), &i.to_string(), false);
        }

        let steps = s.steps_since_save();
        assert!(steps.older_left_out && steps.done.len() < limit + 1);
    }
}
