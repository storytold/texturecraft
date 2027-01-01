//! TextureCraft's icons use the theme's ink. The half-filled mask is our own drawing.
//! The other icons come from Phosphor Icons (regular, MIT, see ATTRIBUTION.md).
//! The app prefix keeps the names distinct from the framework's catalog.

use craft::behavior::IconId;
use craft::ui::primitives::AppIcons;

/// The Export panel's icon: Phosphor `export`.
pub(crate) const EXPORT: &str = "texturecraft_export";

/// The Log panel's icon: Phosphor `file-text`.
pub(crate) const LOG: &str = "texturecraft_log";

/// The History panel's icon: Phosphor `clock-counter-clockwise` (the catalog's `clock` has no back arrow).
pub(crate) const HISTORY: &str = "texturecraft_history";

/// Add effect's icon: Phosphor `magic-wand`, with the sparks the catalog's `wand` lacks
pub(crate) const ADD_EFFECT: &str = "texturecraft_add_effect";

/// Add mask's icon: a square half filled corner to corner, drawn for TextureCraft
pub(crate) const ADD_MASK: &str = "texturecraft_add_mask";

/// The icon of a list's own settings: Phosphor `list`, three plain lines
pub(crate) const LIST_SETTINGS: &str = "texturecraft_list_settings";

/// Show only one texture set: Phosphor `number-circle-one`
pub(crate) const SOLO: &str = "texturecraft_solo";

/// Turn every choice of a list round: Phosphor `swap`
pub(crate) const INVERT: &str = "texturecraft_invert";

/// A generator: Phosphor `sparkle`
pub(crate) const GENERATOR: &str = "texturecraft_generator";

/// Paint: Phosphor `paint-brush`
pub(crate) const PAINT: &str = "texturecraft_paint";

/// A fill: Phosphor `paint-bucket`
pub(crate) const FILL: &str = "texturecraft_fill";

/// Levels: Phosphor `chart-bar`
pub(crate) const LEVELS: &str = "texturecraft_levels";

/// A comparison of two masks: Phosphor `scales`
pub(crate) const COMPARE: &str = "texturecraft_compare";

/// A filter: Phosphor `funnel`
pub(crate) const FILTER: &str = "texturecraft_filter";

/// A selection by colour: Phosphor `selection`
pub(crate) const COLOR_SELECTION: &str = "texturecraft_color_selection";

/// An anchor point: Phosphor `anchor`
pub(crate) const ANCHOR: &str = "texturecraft_anchor";

/// A picture as a mask: Phosphor `image`
pub(crate) const BITMAP: &str = "texturecraft_bitmap";

/// Shown: Phosphor `eye`
pub(crate) const SHOW: &str = "texturecraft_show";

/// Hidden: Phosphor `eye-slash`
pub(crate) const HIDE: &str = "texturecraft_hide";

/// [`HISTORY`]'s drawing with a little more air around it
const RESTORE: &str = "texturecraft_restore";

/// The icon of a button that puts a section or a row back to its defaults
pub(crate) const RESTORE_DEFAULTS: IconId = IconId::new(RESTORE);

/// A map row's Bake button in Baking mode: Phosphor `lightning` (the catalog has no lightning bolt).
pub(crate) const BAKE: &str = "texturecraft_bake";

/// The app's icon set; registered before the first pass so every `IconSpec` of these names draws.
pub(crate) static ICONS: AppIcons = AppIcons::new(
    "texturecraft",
    None,
    &[
        (EXPORT, include_bytes!("../assets/icons/export.svg")),
        (LOG, include_bytes!("../assets/icons/log.svg")),
        (ADD_EFFECT, include_bytes!("../assets/icons/magic-wand.svg")),
        (ADD_MASK, include_bytes!("../assets/icons/mask-half.svg")),
        (LIST_SETTINGS, include_bytes!("../assets/icons/list.svg")),
        (SOLO, include_bytes!("../assets/icons/number-circle-one.svg")),
        (INVERT, include_bytes!("../assets/icons/swap.svg")),
        (GENERATOR, include_bytes!("../assets/icons/sparkle.svg")),
        (PAINT, include_bytes!("../assets/icons/paint-brush.svg")),
        (FILL, include_bytes!("../assets/icons/paint-bucket.svg")),
        (LEVELS, include_bytes!("../assets/icons/chart-bar.svg")),
        (COMPARE, include_bytes!("../assets/icons/scales.svg")),
        (FILTER, include_bytes!("../assets/icons/funnel.svg")),
        (COLOR_SELECTION, include_bytes!("../assets/icons/selection.svg")),
        (ANCHOR, include_bytes!("../assets/icons/anchor.svg")),
        (BITMAP, include_bytes!("../assets/icons/image.svg")),
        (SHOW, include_bytes!("../assets/icons/eye.svg")),
        (HIDE, include_bytes!("../assets/icons/eye-slash.svg")),
        (HISTORY, include_bytes!("../assets/icons/history.svg")),
        (RESTORE, include_bytes!("../assets/icons/restore.svg")),
        (BAKE, include_bytes!("../assets/icons/bake.svg")),
    ],
);
