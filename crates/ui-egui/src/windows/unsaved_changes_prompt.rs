use craft::ui::dialog::{DialogId, DialogResult, DialogStack, DialogTitleAlign, HeldOk, HostedUnsavedChangesDialog, StackDialog, UnsavedAnswer};
use craft::ui::runtime::env::{Env, Label, Word, WordRows, WordsOverride, with_env};
use craft::ui::sections::{DialogButtonLook, DialogFooterLook};

/// The shared unsaved-changes dialog with TextureCraft's presentation applied only while drawing it.
pub(super) struct UnsavedChangesPrompt {
    pub(super) dialog: HostedUnsavedChangesDialog,
}

impl StackDialog for UnsavedChangesPrompt {
    type Result = UnsavedAnswer;

    fn id(&self) -> DialogId {
        self.dialog.id()
    }

    fn key(&self) -> Option<&str> {
        self.dialog.key()
    }

    fn show(&mut self, ui: &mut egui::Ui, stack: &DialogStack) -> Option<DialogResult<Self::Result>> {
        let word = Word::keyed("unsaved.dontSave", "Don't Save");
        let use_app_label = Env::of(ui).view().resolve(&Label::Word(word)).as_str() == word.english;
        with_env(
            ui,
            |overrides| {
                overrides.values.set(DialogTitleAlign::Centre);
                overrides.values.set(DialogFooterLook::End);
                overrides.values.set(DialogButtonLook::Filled);
                if use_app_label {
                    overrides.words = Some(WordsOverride::Overlay(WordRows::new().row(word, crate::i18n::tr("Don't save"))));
                }
            },
            |ui| self.dialog.show(ui, stack),
        )
    }

    fn held_state(&self) -> Option<HeldOk> {
        self.dialog.held_state()
    }

    fn confirm(&mut self, ctx: &egui::Context) -> Option<Self::Result> {
        self.dialog.confirm(ctx)
    }

    fn json_fields(&self) -> Option<serde_json::Value> {
        self.dialog.json_fields()
    }

    fn set_json_field(&mut self, ctx: &egui::Context, field: &str, value: serde_json::Value) -> Result<(), String> {
        self.dialog.set_json_field(ctx, field, value)
    }
}
