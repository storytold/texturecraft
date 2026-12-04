//! Hard-surface height alphas: screw heads, vent plates and bevelled solids, built from bevel ramps of signed distances (white is high)

use std::f32::consts::PI;

use super::shapes::{box_distance, convex};
use super::{AlphaControl, AlphaOption, Gen, HARD, LibraryAlphaParams, ShapeDef, THICKNESS, VENT_COUNT, fill, len, ngon, seg, smoothstep};

const DRIVE_SIZE: AlphaOption = AlphaOption::new(AlphaControl::Thickness, "Drive size", 0.5, 1.6, 1.0);
const DOT_RINGS: AlphaOption = AlphaOption::new(AlphaControl::Count, "Rings", 1.0, 6.0, 2.0);
const BEVEL_WIDTH: AlphaOption = AlphaOption::new(AlphaControl::Thickness, "Bevel width", 0.25, 2.0, 1.0);
const HOLE_RINGS: AlphaOption = AlphaOption::new(AlphaControl::Count, "Rings", 1.0, 6.0, 3.0);

pub(super) const SHAPES: &[ShapeDef] = &[
    ("screw_round", "Round head", HARD, &[], |p| screw(p, false, no_drive)),
    ("screw_round_slot", "Round head, slot", HARD, &[DRIVE_SIZE], |p| screw(p, false, slot)),
    ("screw_round_cross", "Round head, cross", HARD, &[DRIVE_SIZE], |p| screw(p, false, cross)),
    ("screw_round_hex", "Round head, hex socket", HARD, &[DRIVE_SIZE], |p| screw(p, false, hex_socket)),
    ("screw_round_star", "Round head, star socket", HARD, &[DRIVE_SIZE], |p| screw(p, false, star_socket)),
    ("screw_round_square", "Round head, square socket", HARD, &[DRIVE_SIZE], |p| screw(p, false, square_socket)),
    ("screw_hex", "Hex head", HARD, &[], |p| screw(p, true, no_drive)),
    ("screw_hex_slot", "Hex head, slot", HARD, &[DRIVE_SIZE], |p| screw(p, true, slot)),
    ("screw_hex_cross", "Hex head, cross", HARD, &[DRIVE_SIZE], |p| screw(p, true, cross)),
    ("screw_hex_hex", "Hex head, hex socket", HARD, &[DRIVE_SIZE], |p| screw(p, true, hex_socket)),
    ("screw_hex_star", "Hex head, star socket", HARD, &[DRIVE_SIZE], |p| screw(p, true, star_socket)),
    ("screw_hex_square", "Hex head, square socket", HARD, &[DRIVE_SIZE], |p| screw(p, true, square_socket)),
    ("vent_dots", "Vent dots", HARD, &[DOT_RINGS, THICKNESS], vent_dots),
    ("vent_holes", "Vent holes", HARD, &[HOLE_RINGS, THICKNESS], vent_holes),
    ("vent_slotted", "Slotted vent plate", HARD, &[VENT_COUNT, THICKNESS], vent_slots),
    ("solid_hexagon", "Bevelled hexagon", HARD, &[BEVEL_WIDTH], |p| solid(p, |x, y| ngon(x, y, 6, 0.8, PI / 2.0))),
    ("solid_square", "Bevelled square", HARD, &[BEVEL_WIDTH], |p| solid(p, |x, y| x.abs().max(y.abs()) - 0.85)),
    ("solid_circle", "Bevelled circle", HARD, &[BEVEL_WIDTH], |p| solid(p, |x, y| len(x, y) - 0.9)),
    ("solid_long_hexagon", "Bevelled long hexagon", HARD, &[BEVEL_WIDTH], |p| solid(p, long_hexagon)),
];

/// Height rising straight from 0 at the edge to 1 at `width` inside (`d` is negative inside)
fn bevel(d: f32, width: f32) -> f32 {
    (-d / width).clamp(0.0, 1.0)
}

/// A rounded shoulder: a quarter circle rising over `width` inside the edge
fn round_bevel(d: f32, width: f32) -> f32 {
    let t = bevel(d, width);
    (1.0 - (1.0 - t) * (1.0 - t)).sqrt()
}

// Signed distances to the recess a driver fits into, `size` scaling it

fn no_drive(_: f32, _: f32, _: f32) -> f32 {
    f32::MAX
}

fn slot(x: f32, y: f32, size: f32) -> f32 {
    box_distance(x, y, 0.56, 0.065 * size)
}

fn cross(x: f32, y: f32, size: f32) -> f32 {
    box_distance(x, y, 0.42, 0.07 * size).min(box_distance(x, y, 0.07 * size, 0.42))
}

fn hex_socket(x: f32, y: f32, size: f32) -> f32 {
    ngon(x, y, 6, 0.2 * size, 0.0)
}

/// Six full lobes with round valleys between them
fn star_socket(x: f32, y: f32, size: f32) -> f32 {
    let lobe = (6.0 * y.atan2(x) + PI / 2.0).cos();
    // Mean radius 0.27, lobes 0.045 out and in, the exponent under 1 fattening them; 0.85 keeps the wavy outline's distance from overshooting
    (len(x, y) - size * (0.27 + 0.045 * lobe.signum() * lobe.abs().powf(0.6))) * 0.85
}

fn square_socket(x: f32, y: f32, size: f32) -> f32 {
    box_distance(x, y, 0.15 * size, 0.15 * size)
}

/// A hex head's outer edge, as the radius of its hexagon's inner circle
const HEX_EDGE_RADIUS: f32 = 0.84;
/// A hex head's face, as the radius of its hexagon's inner circle
const HEX_FACE_RADIUS: f32 = 0.71;
/// A round head's outer edge radius
const ROUND_EDGE_RADIUS: f32 = 0.93;
/// A round head's face radius, where its dome falls to the rim
const ROUND_FACE_RADIUS: f32 = 0.8;
/// The height of a screw head's rim crest
const RIM_HEIGHT: f32 = 0.75;
/// The width of the rounded chamfer up to the rim crest
const RIM_CHAMFER: f32 = 0.09;
/// How far the face sits below the rim crest
const CREST_DROP: f32 = 0.1;
/// How far a round head's face domes up at its middle
const DOME_HEIGHT: f32 = 0.12;
/// How deep the drive recess is cut
const DRIVE_DEPTH: f32 = 0.42;
/// The width of the drive recess's bevelled wall
const DRIVE_WALL: f32 = 0.03;

/// A round or hex screw head: a rounded rim chamfer, a face set a little below the rim crest (domed on round heads) and the drive recess cut in with short bevelled walls
fn screw(params: &LibraryAlphaParams, hex: bool, drive: fn(f32, f32, f32) -> f32) -> Gen {
    let size = DRIVE_SIZE.value(params);
    Box::new(move |x, y| {
        let (edge, face) = if hex {
            (ngon(x, y, 6, HEX_EDGE_RADIUS, PI / 2.0), ngon(x, y, 6, HEX_FACE_RADIUS, PI / 2.0))
        } else {
            (len(x, y) - ROUND_EDGE_RADIUS, len(x, y) - ROUND_FACE_RADIUS)
        };
        if edge >= 0.0 {
            return 0.0;
        }

        // The step down from the crest to the face is 0.02 wide
        let rim = RIM_HEIGHT * round_bevel(edge, RIM_CHAMFER) - CREST_DROP * (1.0 - smoothstep(-0.02, 0.0, face));
        let dome = if !hex && face < 0.0 { DOME_HEIGHT * (1.0 - (len(x, y) / ROUND_FACE_RADIUS).powi(2)).max(0.0) } else { 0.0 };
        (rim.max(0.0) + dome - DRIVE_DEPTH * bevel(drive(x, y, size), DRIVE_WALL)).clamp(0.0, 1.0)
    })
}

/// The nearest point of a hex lattice of spacing `spacing` (rows along x) and how many rings out from the centre it sits
fn hex_nearest(x: f32, y: f32, spacing: f32) -> ([f32; 2], f32) {
    let row = spacing * 3f32.sqrt() / 2.0;
    let a = [(x / spacing).round() * spacing, (y / (2.0 * row)).round() * 2.0 * row];
    let b = [((x - spacing / 2.0) / spacing).round() * spacing + spacing / 2.0, ((y - row) / (2.0 * row)).round() * 2.0 * row + row];
    let [cx, cy] = if len(x - a[0], y - a[1]) < len(x - b[0], y - b[1]) { a } else { b };
    let r = (cy / row).round();
    let q = (cx / spacing - r / 2.0).round();
    ([cx, cy], (q.abs() + r.abs() + (q + r).abs()) / 2.0)
}

/// The width of the vent dots' cluster, 2 x Rings + 1 spacings across
const DOT_SPAN: f32 = 1.75;

/// Raised round buttons in a hex cluster of `Rings` rings
fn vent_dots(params: &LibraryAlphaParams) -> Gen {
    let rings = DOT_RINGS.value(params);
    let spacing = DOT_SPAN / (2.0 * rings + 1.0);
    // A button's radius as a share of the spacing, capped so neighbours never touch
    let radius = (0.42 * THICKNESS.value(params)).min(0.48) * spacing;

    Box::new(move |x, y| {
        let ([cx, cy], ring) = hex_nearest(x, y, spacing);
        if ring > rings {
            return 0.0;
        }

        // Buttons 0.8 high, their round shoulder a little over a third of the radius
        0.8 * round_bevel(len(x - cx, y - cy) - radius, radius * 0.35)
    })
}

/// The height of a vent plate's top
const PLATE_HEIGHT: f32 = 0.7;
/// The vent plate's half size before its corners are rounded
const PLATE_HALF_SIZE: f32 = 0.84;
/// The radius rounding the vent plate's corners
const PLATE_CORNER_RADIUS: f32 = 0.08;
/// The width of the vent plate's rounded chamfer
const PLATE_CHAMFER: f32 = 0.07;
/// How deep a vent hole is cut into the plate
const HOLE_DEPTH: f32 = 0.55;
/// The width of a vent hole's bevelled wall
const HOLE_WALL: f32 = 0.035;

/// A square plate with a rounded chamfer, `hole` (a signed distance) cut into it with bevelled walls
fn vent_plate(x: f32, y: f32, hole: f32) -> f32 {
    let plate = PLATE_HEIGHT * round_bevel(box_distance(x, y, PLATE_HALF_SIZE, PLATE_HALF_SIZE) - PLATE_CORNER_RADIUS, PLATE_CHAMFER);
    (plate - HOLE_DEPTH * bevel(hole, HOLE_WALL)).clamp(0.0, 1.0)
}

/// Round holes in a hex cluster of `Rings` rings
fn vent_holes(params: &LibraryAlphaParams) -> Gen {
    let rings = HOLE_RINGS.value(params);
    // The cluster spreads over 1.4 so it stays on the plate
    let spacing = 1.4 / (2.0 * rings + 1.0);
    // A hole's radius as a share of the spacing, capped so neighbours never meet
    let radius = (0.36 * THICKNESS.value(params)).min(0.46) * spacing;

    Box::new(move |x, y| {
        let ([cx, cy], ring) = hex_nearest(x, y, spacing);
        vent_plate(x, y, if ring > rings { f32::MAX } else { len(x - cx, y - cy) - radius })
    })
}

/// The distance from the first slot to the last
const SLOT_SPAN: f32 = 1.25;
/// Half the distance between a slot's two end-cap centres
const SLOT_HALF_LENGTH: f32 = 0.55;

/// Rounded slots stacked across the plate
fn vent_slots(params: &LibraryAlphaParams) -> Gen {
    let count = VENT_COUNT.value(params);
    let step = SLOT_SPAN / (count - 1.0).max(1.0);
    let half_span = SLOT_SPAN / 2.0;
    // A slot's half width at Thickness 1, capped so slots keep a bar between them
    let half_width = (0.075 * THICKNESS.value(params)).min(step * 0.4);

    Box::new(move |x, y| {
        let row = if count > 1.0 { ((y + half_span) / step).round().clamp(0.0, count - 1.0) * step - half_span } else { 0.0 };
        vent_plate(x, y, seg(x, y - row, [-SLOT_HALF_LENGTH, 0.0], [SLOT_HALF_LENGTH, 0.0]).0 - half_width)
    })
}

/// Wide shoulders near the top, tapering to a narrow foot
fn long_hexagon(x: f32, y: f32) -> f32 {
    convex(x, y, &[[-0.28, -0.92], [0.28, -0.92], [0.5, 0.62], [0.32, 0.92], [-0.32, 0.92], [-0.5, 0.62]])
}

/// A solid of signed distance `shape` with a straight high chamfer onto a flat top
fn solid(params: &LibraryAlphaParams, shape: fn(f32, f32) -> f32) -> Gen {
    // The chamfer's width at Bevel width 1
    let width = 0.22 * BEVEL_WIDTH.value(params);

    Box::new(move |x, y| {
        let d = shape(x, y);
        // The chamfer rises from 0.45 at the edge to the flat top at 1
        (0.45 + 0.55 * bevel(d, width)) * fill(d)
    })
}

#[cfg(test)]
mod tests {
    use super::super::{VENT_COUNT, find, shelf};
    use super::{DOT_RINGS, DOT_SPAN, SLOT_SPAN};

    fn at(id: &str, x: f32, y: f32) -> f32 {
        find(id).unwrap_or_else(|| panic!("{id}")).image().sample(0, x, y)
    }

    #[test]
    fn a_head_is_raised_inside_its_rim_and_its_drive_is_cut_into_the_face() {
        for head in ["round", "hex"] {
            let plain = format!("screw_{head}");
            assert!(at(&plain, 0.0, 0.0) >= at(&plain, 0.45, 0.4) - 0.01 && at(&plain, 0.45, 0.4) > 0.5, "{plain} has a full face");
            assert!(at(&plain, 0.0, 0.97) < 0.05, "{plain} ends at its rim");
            for drive in ["slot", "cross", "hex", "star", "square"] {
                let id = format!("screw_{head}_{drive}");
                assert!(at(&id, 0.0, 0.0) < at(&id, 0.45, 0.4) - 0.3, "{id}: the drive sits below the face");
            }
        }
        let on_shelf = |id: &str| shelf().any(|alpha| alpha.id == id);
        assert!(["rivet", "bolt_head", "screw_slot", "screw_cross"].iter().all(|id| !on_shelf(id) && find(id).is_some()));
    }

    #[test]
    fn a_head_s_rim_crest_stands_above_the_face_beside_it() {
        // Up the y axis a hex head's crest runs from its face radius to the top of its chamfer, and a round head's likewise
        for (id, crest, face) in [("screw_hex", 0.73, 0.6), ("screw_round", 0.82, 0.7)] {
            assert!(at(id, 0.0, crest) > at(id, 0.0, face) + 0.05, "{id}: crest {}, face {}", at(id, 0.0, crest), at(id, 0.0, face));
        }
    }

    #[test]
    fn vent_holes_sit_below_the_plate_and_vent_dots_stand_above_the_gaps() {
        // Between two slots at the default count
        let slot_gap = SLOT_SPAN / (VENT_COUNT.default - 1.0) / 2.0;
        for (id, hole, face) in [("vent_holes", [0.0, 0.0], [0.1, 0.0]), ("vent_slotted", [0.0, 0.0], [0.0, slot_gap])] {
            assert!(at(id, face[0], face[1]) > at(id, hole[0], hole[1]) + 0.3, "{id}");
            assert!(at(id, 0.0, 0.97) < 0.05, "{id} ends at the plate's edge");
        }
        // Between the middle button and the next at the default rings
        let dot_gap = DOT_SPAN / (2.0 * DOT_RINGS.default + 1.0) / 2.0;
        assert!(at("vent_dots", 0.0, 0.0) > at("vent_dots", dot_gap, 0.0) + 0.5);
        assert!(!shelf().any(|alpha| alpha.id == "vent") && find("Vent slots").is_some(), "the old vent slots are retired");
    }

    #[test]
    fn a_bevelled_solid_has_a_flat_top_and_a_chamfer_down_to_its_edge() {
        for (id, edge) in [("solid_hexagon", [0.85, 0.0]), ("solid_square", [0.8, 0.0]), ("solid_circle", [0.85, 0.0]), ("solid_long_hexagon", [0.0, 0.86])] {
            assert!((at(id, 0.0, 0.0) - at(id, 0.1, 0.2)).abs() < 0.01, "{id} is flat on top");
            assert!(at(id, edge[0], edge[1]) < at(id, 0.0, 0.0) - 0.2, "{id} falls towards its edge");
            assert!(at(id, 0.0, 0.99) < 0.05, "{id} ends inside the stamp");
        }
    }
}
