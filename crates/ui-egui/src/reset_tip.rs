//! Where the tooltip of a panel's reset icon stands: over the panel it belongs to, never on the value field below it

use craft::ui::contract::{TooltipAt, TooltipSpec};

use crate::i18n::tr;

/// The tooltip of a band's or card's reset: above it, flush with its end edge; none while nothing `changed`
pub(crate) fn on_band(changed: bool) -> TooltipSpec {
    tip(changed).at(TooltipAt::AboveEnd)
}

/// The tooltip of a section title's reset: before it, on the title's line; none while nothing `changed`
pub(crate) fn on_title(changed: bool) -> TooltipSpec {
    tip(changed).at(TooltipAt::Before)
}

fn tip(changed: bool) -> TooltipSpec {
    TooltipSpec::new(if changed { tr("Restore defaults") } else { "" })
}
