//! TextureCraft's own icons, drawn beside the framework's built-in catalog: the rail panels whose glyphs the catalog
//! lacks, and the reset buttons' back arrow (`RESTORE`, `RESTORE_DEFAULTS`). The documents are Phosphor Icons (regular, MIT; ATTRIBUTION.md), filled in `currentColor`, so every part
//! takes the theme's ink. Names carry the app's prefix, because a name the catalog has is refused at registration.

use craft::behavior::IconId;
use craft::ui::primitives::AppIcons;

/// The Export panel's icon: Phosphor `export`.
pub(crate) const EXPORT: &str = "texturecraft_export";

/// The Log panel's icon: Phosphor `file-text`.
pub(crate) const LOG: &str = "texturecraft_log";

/// The History panel's icon: Phosphor `clock-counter-clockwise` (the catalog's `clock` has no back arrow).
pub(crate) const HISTORY: &str = "texturecraft_history";

/// [`HISTORY`]'s drawing with a little more air around it
const RESTORE: &str = "texturecraft_restore";

/// The icon of a button that puts a section or a row back to its defaults
pub(crate) const RESTORE_DEFAULTS: IconId = IconId::new(RESTORE);

/// The app's icon set; registered before the first pass so every `IconSpec` of these names draws.
pub(crate) static ICONS: AppIcons = AppIcons::new(
    "texturecraft",
    None,
    &[
        (EXPORT, include_bytes!("../assets/icons/export.svg")),
        (LOG, include_bytes!("../assets/icons/log.svg")),
        (HISTORY, include_bytes!("../assets/icons/history.svg")),
        (RESTORE, include_bytes!("../assets/icons/restore.svg")),
    ],
);
