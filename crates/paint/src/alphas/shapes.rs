//! Basic shape alphas from straight-edged signed distances: stars, outlines, arrows and soft height profiles; the parent's helpers are only read here

use std::f32::consts::PI;

use super::{AlphaControl, AlphaOption, BASIC, Gen, LibraryAlphaParams, SOFTNESS, ShapeDef, THICKNESS, fill, len, ngon, seg, smoothstep};

const POINTS: AlphaOption = AlphaOption::new(AlphaControl::Count, "Points", 3.0, 12.0, 5.0);

pub(super) const SHAPES: &[ShapeDef] = &[
    ("star_pointed", "Pointed star", BASIC, &[POINTS, THICKNESS], |p| star(p, false)),
    ("star_faceted", "Faceted star", BASIC, &[POINTS, THICKNESS], |p| star(p, true)),
    ("outline_circle", "Circle outline", BASIC, &[THICKNESS], |p| outline(p, 0.25, |x, y| len(x, y) - 0.92)),
    ("outline_square", "Square outline", BASIC, &[THICKNESS], |p| outline(p, 0.24, |x, y| x.abs().max(y.abs()) - 0.92)),
    ("outline_triangle", "Triangle outline", BASIC, &[THICKNESS], |p| outline(p, 0.11, |x, y| ngon(x, y + 0.2, 3, 0.47, -PI / 2.0))),
    ("outline_cross", "Cross outline", BASIC, &[THICKNESS], |p| {
        outline(p, 0.06, |x, y| (x.abs() - 0.3).max(y.abs() - 0.92).min((x.abs() - 0.92).max(y.abs() - 0.3)))
    }),
    ("arrow_flat", "Flat arrow", BASIC, &[THICKNESS], |p| arrow(p, [0.0, 0.0], flat_arrow)),
    ("arrow_rounded", "Rounded arrow", BASIC, &[THICKNESS], |p| arrow(p, [0.0, 0.0], rounded_arrow)),
    ("arrow_double", "Double arrow", BASIC, &[THICKNESS], |p| arrow(p, [0.0, 0.0], double_arrow)),
    ("arrow_bent", "Bent arrow", BASIC, &[THICKNESS], |p| arrow(p, [0.02, 0.1], bent_arrow)),
    ("arrow_chevron", "Chevron arrow", BASIC, &[THICKNESS], |p| arrow(p, [-0.1, 0.0], chevron_arrow)),
    ("profile_bell", "Bell", BASIC, &[SOFTNESS], |p| profile(p, bell)),
    ("profile_cone", "Cone", BASIC, &[SOFTNESS], |p| profile(p, cone)),
    ("profile_pyramid", "Pyramid", BASIC, &[SOFTNESS], |p| profile(p, |x, y, softness| foot(1.0 - x.abs().max(y.abs()), softness))),
    ("profile_dome", "Dome", BASIC, &[SOFTNESS], |p| profile(p, |x, y, softness| foot(1.0 - x * x - y * y, softness))),
];

/// The plane folded into half a ray of a star with `points` rays (one up): the ray runs along +y, the valley beside it at angle pi / points
fn star_fold(x: f32, y: f32, points: f32) -> [f32; 2] {
    let half = PI / points;
    let angle = half - (x.atan2(y).rem_euclid(2.0 * half) - half).abs();
    let r = len(x, y);
    [r * angle.sin(), r * angle.cos()]
}

/// Signed distance to a straight-edged star, measured in the folded half ray to the edge from the tip to the `valley`
fn star_distance(q: [f32; 2], valley: [f32; 2], outer: f32) -> f32 {
    let d = seg(q[0], q[1], [0.0, outer], valley).0;
    let outside = (q[0] - valley[0]) * (outer - valley[1]) + q[1] * valley[0] - valley[1] * valley[0] > 0.0;
    if outside { d } else { -d }
}

/// The radius of a star's tips
const STAR_TIP_RADIUS: f32 = 0.96;
/// A five-pointed star's valley radius at Thickness 1
const FIVE_POINT_VALLEY: f32 = 0.42;
/// How far an odd star is lifted so it sits centred on its bounding box
const ODD_STAR_LIFT: f32 = 0.06;
/// The largest radius a valley may sit at below the star's centre, so the valley an odd star points down stays inside the stamp
const STAR_VALLEY_LIMIT: f32 = 0.95;

/// A star with `Points` rays; a faceted star is two flat faces per ray, each a triangle from the tip and the inner corner up to one sharp point at the centre
fn star(params: &LibraryAlphaParams, faceted: bool) -> Gen {
    let points = POINTS.value(params);
    // The valleys' radius at Thickness 1: higher is a fatter star with shorter rays
    let depth = match points as u32 {
        5 => FIVE_POINT_VALLEY,
        6 => 0.55,
        _ => 0.5,
    };
    let outer = STAR_TIP_RADIUS;
    let lift = if points as u32 % 2 == 1 { ODD_STAR_LIFT } else { 0.0 };
    // The valleys stay just inside the tips however thick the star; an odd star's are moved by its lift, so they stop that much sooner
    let inner = (depth * THICKNESS.value(params)).min(STAR_VALLEY_LIMIT - lift);
    let half = PI / points;
    let valley = [inner * half.sin(), inner * half.cos()];
    // The face's plane is 1 at the centre and 0 along the edge from the tip to the valley; a height from the distance to the edge would round into a cone at each inner corner
    let slope = [(1.0 - valley[1] / outer) / valley[0].max(1e-6), 1.0 / outer];

    Box::new(move |x, y| {
        let q = star_fold(x, y + lift, points);
        let shape = fill(star_distance(q, valley, outer));
        if faceted { shape * (1.0 - slope[0] * q[0] - slope[1] * q[1]).clamp(0.0, 1.0) } else { shape }
    })
}

/// The rim of a filled shape of signed distance `shape`: the outer edge stays put while `Thickness` grows the band of width `band` inwards, so inner corners stay sharp
fn outline(params: &LibraryAlphaParams, band: f32, shape: fn(f32, f32) -> f32) -> Gen {
    let band = band * THICKNESS.value(params);
    Box::new(move |x, y| {
        let d = shape(x, y);
        fill(d.max(-(d + band)))
    })
}

/// Signed distance from (x, y) to the line a→b, positive on its right
fn side(x: f32, y: f32, a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    ((x - a[0]) * dy - (y - a[1]) * dx) / len(dx, dy).max(1e-12)
}

/// Signed distance to a convex polygon given counter-clockwise
pub(super) fn convex(x: f32, y: f32, corners: &[[f32; 2]]) -> f32 {
    corners.iter().zip(corners.iter().cycle().skip(1)).map(|(a, b)| side(x, y, *a, *b)).fold(f32::MIN, f32::max)
}

/// Signed distance to an axis-aligned box of half sizes `hx`, `hy`
pub(super) fn box_distance(x: f32, y: f32, hx: f32, hy: f32) -> f32 {
    let (qx, qy) = (x.abs() - hx, y.abs() - hy);
    len(qx.max(0.0), qy.max(0.0)) + qx.max(qy).min(0.0)
}

/// Signed distance to a square-ended bar from `a` to `b` of half width `w`, reaching `extend` back past `a`
fn bar(x: f32, y: f32, a: [f32; 2], b: [f32; 2], w: f32, extend: f32) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = len(dx, dy).max(1e-12);
    let (ux, uy) = (dx / length, dy / length);
    let (along, across) = ((x - a[0]) * ux + (y - a[1]) * uy, (y - a[1]) * ux - (x - a[0]) * uy);
    box_distance(along - (length - extend) / 2.0, across, (length + extend) / 2.0, w)
}

/// A triangular head pointing to -x with its tip at `tip` and its flat back at `back`
fn head(x: f32, y: f32, tip: [f32; 2], back: f32, half_height: f32) -> f32 {
    convex(x, y, &[tip, [back, tip[1] - half_height], [back, tip[1] + half_height]])
}

fn flat_arrow(x: f32, y: f32, thickness: f32) -> f32 {
    head(x, y, [-0.95, 0.0], -0.35, 0.42).min(box_distance(x - 0.3, y, 0.66, 0.09 * thickness))
}

/// How far a rounded arrow's lines reach from the middle to its tip and to its shaft's end
const ROUNDED_ARROW_REACH: f32 = 0.8;
/// The round pen's radius at Thickness 1
const ROUNDED_ARROW_PEN: f32 = 0.12;
/// The room a rounded arrow keeps to the stamp's edge
const ROUNDED_ARROW_MARGIN: f32 = 0.03;

/// Drawn with a round pen; a pen too wide for the stamp draws shorter lines, so the round ends stay inside it
fn rounded_arrow(x: f32, y: f32, thickness: f32) -> f32 {
    let pen = ROUNDED_ARROW_PEN * thickness;
    let scale = ((1.0 - ROUNDED_ARROW_MARGIN - pen) / ROUNDED_ARROW_REACH).min(1.0);
    let tip = [-ROUNDED_ARROW_REACH * scale, 0.0];
    [[ROUNDED_ARROW_REACH, 0.0], [-0.32, 0.48], [-0.32, -0.48]].iter().map(|&end| seg(x, y, tip, [end[0] * scale, end[1] * scale]).0).fold(f32::MAX, f32::min)
        - pen
}

fn double_arrow(x: f32, y: f32, thickness: f32) -> f32 {
    head(x, y, [-0.97, 0.0], -0.55, 0.36).min(head(-x, y, [-0.97, 0.0], -0.55, 0.36)).min(box_distance(x, y, 0.6, 0.081 * thickness))
}

/// How far past its quarter turn a bent arrow's shaft runs on: its square end stops just inside the stamp, where the arrow is placed
const BENT_ARROW_SHAFT_RUN: f32 = 0.09;

/// A quarter-circle shaft bending into the head
fn bent_arrow(x: f32, y: f32, thickness: f32) -> f32 {
    let (cx, cy, radius) = (-0.12, -0.78, 0.82);
    let shaft = ((len(x - cx, y - cy) - radius).abs() - 0.1125 * thickness).max(cx - x).max(-(y - cy + BENT_ARROW_SHAFT_RUN));
    shaft.min(head(x, y, [-0.9, cy + radius], cx + 0.02, 0.42))
}

/// An open head: two square-ended arms meeting at a right angle
fn chevron_arrow(x: f32, y: f32, thickness: f32) -> f32 {
    let (apex, w) = ([-0.5, 0.0], 0.15 * thickness);
    bar(x, y, apex, [0.12, 0.62], w, w).min(bar(x, y, apex, [0.12, -0.62], w, w))
}

/// Arrows pointing up like the basic Arrow: each `shape` is drawn pointing to -x, then turned and moved by `offset` to sit centred
fn arrow(params: &LibraryAlphaParams, offset: [f32; 2], shape: fn(f32, f32, f32) -> f32) -> Gen {
    let thickness = THICKNESS.value(params);
    Box::new(move |x, y| fill(shape(offset[0] - y, x + offset[1], thickness)))
}

/// Rounds the foot of a height `h` that falls to 0 at the rim
fn foot(h: f32, softness: f32) -> f32 {
    // The rounding spans the lowest 0.12 of the height at Softness 1
    h * smoothstep(0.0, 0.12 * softness, h)
}

/// A gaussian brought down to 0 at the rim; softness widens it
fn bell(x: f32, y: f32, softness: f32) -> f32 {
    let falloff = 4.5 / softness;
    ((-falloff * (x * x + y * y)).exp() - (-falloff).exp()) / (1.0 - (-falloff).exp())
}

/// Straight sides with the tip rounded by softness
fn cone(x: f32, y: f32, softness: f32) -> f32 {
    let tip_rounding = 0.06 * softness;
    1.0 - ((x * x + y * y + tip_rounding * tip_rounding).sqrt() - tip_rounding) / ((1.0 + tip_rounding * tip_rounding).sqrt() - tip_rounding)
}

/// Height stamps that reach 0 at the rim; the pyramid's four flat faces meet in a sharp tip, since rounding it would bend the faces and shade them unevenly
fn profile(params: &LibraryAlphaParams, shape: fn(f32, f32, f32) -> f32) -> Gen {
    let softness = SOFTNESS.value(params);
    Box::new(move |x, y| shape(x, y, softness).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::super::{AlphaControl, find, shelf};
    use super::{FIVE_POINT_VALLEY, ODD_STAR_LIFT, STAR_TIP_RADIUS};

    fn at(id: &str, x: f32, y: f32) -> f32 {
        find(id).unwrap_or_else(|| panic!("{id}")).image().sample(0, x, y)
    }

    #[test]
    fn stars_have_pointed_rays_and_replace_the_old_stars() {
        // A ray tip is covered, the gap beside it is not
        assert!(at("star_pointed", 0.0, 0.8) > 0.9 && at("star_pointed", 0.3, 0.75) < 0.1);
        assert!(at("star_pointed", 0.0, 0.0) > 0.99 && at("star_pointed", 0.0, 0.6) > 0.99, "a flat star is solid inside");
        assert!(at("star_faceted", 0.0, -ODD_STAR_LIFT) > at("star_faceted", 0.0, 0.7) + 0.3, "a faceted star rises towards its centre");
        // The facets meet in a point: no flat top around the centre
        let (top, step) = (at("star_faceted", 0.0, -ODD_STAR_LIFT), 0.04);
        assert!(
            (0..8).map(|i| i as f32 * std::f32::consts::TAU / 8.0).all(|a| at("star_faceted", a.sin() * step, a.cos() * step - ODD_STAR_LIFT) < top - 0.02)
        );

        let on_shelf = |id: &str| shelf().any(|alpha| alpha.id == id);
        assert!(on_shelf("star_pointed") && !on_shelf("star_5") && !on_shelf("star_6"));
    }

    #[test]
    fn a_faceted_star_face_is_flat_right_up_to_its_inner_corner() {
        // One face of the upward ray: centre, tip and the valley on its right
        let half = std::f32::consts::PI / 5.0;
        let (centre, tip) = ([0.0, -ODD_STAR_LIFT], [0.0, STAR_TIP_RADIUS - ODD_STAR_LIFT]);
        let valley = [FIVE_POINT_VALLEY * half.sin(), FIVE_POINT_VALLEY * half.cos() - ODD_STAR_LIFT];
        let point = |w: [f32; 3]| {
            let mix = |i: usize| w[0] * centre[i] + w[1] * tip[i] + w[2] * valley[i];
            [mix(0), mix(1)]
        };
        let slope_angle = |p: [f32; 2]| {
            let e = 0.03;
            let dx = at("star_faceted", p[0] + e, p[1]) - at("star_faceted", p[0] - e, p[1]);
            let dy = at("star_faceted", p[0], p[1] + e) - at("star_faceted", p[0], p[1] - e);
            dy.atan2(dx).to_degrees()
        };
        // A flat face lights evenly: its slope points the same way beside the crease to the inner corner as in its middle
        let middle = slope_angle(point([0.6, 0.2, 0.2]));
        for w in [[0.2, 0.6, 0.2], [0.2, 0.2, 0.6], [0.35, 0.1, 0.55], [0.5, 0.1, 0.4]] {
            assert!((slope_angle(point(w)) - middle).abs() < 3.0, "the face turns at {w:?}");
        }
    }

    #[test]
    fn the_points_control_sets_the_number_of_rays() {
        let alpha = find("star_pointed").unwrap_or_else(|| panic!("star"));
        for points in [4.0f32, 7.0] {
            let image = alpha.configured_image(&[(AlphaControl::Count, points)].into_iter().collect());
            let lift = if points as u32 % 2 == 1 { ODD_STAR_LIFT } else { 0.0 };
            // Walk a circle through the rays and count the entries into them
            let in_ray = |i: usize| {
                let a = i as f32 / 720.0 * std::f32::consts::TAU;
                image.sample(0, a.sin() * 0.75, a.cos() * 0.75 - lift) > 0.5
            };
            let entries = (0..720).filter(|&i| in_ray(i) && !in_ray((i + 719) % 720)).count();
            assert_eq!(entries, points as usize);
        }
    }

    #[test]
    fn outlines_are_empty_inside_and_keep_their_outer_edge_as_they_thicken() {
        for (id, rim) in [("outline_circle", [0.0, 0.85]), ("outline_square", [0.85, 0.85]), ("outline_triangle", [0.0, -0.6]), ("outline_cross", [0.0, 0.88])]
        {
            assert!(at(id, 0.0, 0.0) < 0.05, "{id} is open in the middle");
            assert!(at(id, rim[0], rim[1]) > 0.9, "{id} draws its rim");
            let alpha = find(id).unwrap_or_else(|| panic!("{id}"));
            let thick = alpha.configured_image(&[(AlphaControl::Thickness, 2.0)].into_iter().collect());
            let covered = |image: &super::super::AlphaImage| {
                (0..64 * 64).map(|i| image.sample(0, (i % 64) as f32 / 32.0 - 1.0, (i / 64) as f32 / 32.0 - 1.0)).sum::<f32>()
            };
            assert!(covered(&thick) > covered(alpha.image()) * 1.3, "{id} thickens");
            assert!(thick.sample(0, 0.0, 0.0) < 0.05, "{id} thickens inwards, not over its middle");
        }
    }

    #[test]
    fn the_arrows_point_up() {
        for (id, tip) in [("arrow_flat", 0.85), ("arrow_rounded", 0.85), ("arrow_double", 0.85), ("arrow_bent", 0.82), ("arrow_chevron", 0.45)] {
            let x = if id == "arrow_bent" { -0.06 } else { 0.0 };
            assert!(at(id, x, tip) > 0.5, "{id} has its tip at the top");
            if matches!(id, "arrow_flat" | "arrow_rounded" | "arrow_bent") {
                assert!(at(id, -tip, x) < 0.5, "{id} does not point left");
            }
        }
        assert!(at("arrow_double", 0.0, -0.85) > 0.5, "a double arrow points both ways");
        assert!(at("arrow_chevron", 0.0, -0.3) < 0.5, "a chevron is open below its point");
    }

    const SIDE: usize = 128;

    /// How many pixels of the stamp's outermost ring `id` covers with these controls: a shape that reaches them is cut off there
    fn cut_at_the_edge(id: &str, controls: &[(AlphaControl, f32)]) -> usize {
        let image = find(id).unwrap_or_else(|| panic!("{id}")).render_configured(SIDE, 1, &controls.iter().copied().collect());
        let on_edge = |i: usize| [i % SIDE, i / SIDE].iter().any(|&along| along == 0 || along == SIDE - 1);
        assert!(image.iter().any(|&coverage| coverage > 0.5), "{id} {controls:?}: the shape is drawn");
        (0..image.len()).filter(|&i| on_edge(i) && image[i] > 0.0).count()
    }

    #[test]
    fn rounded_and_bent_arrows_stay_inside_the_stamp_at_every_thickness() {
        for id in ["arrow_rounded", "arrow_bent"] {
            for thickness in [0.25, 1.0, 2.0] {
                let cut = cut_at_the_edge(id, &[(AlphaControl::Thickness, thickness)]);
                assert!(cut == 0, "{id} at Thickness {thickness}: {cut} edge pixels are covered");
            }
        }
    }

    #[test]
    fn the_thickest_star_stays_inside_the_stamp_for_every_number_of_rays() {
        for points in 3..=12 {
            let cut = cut_at_the_edge("star_pointed", &[(AlphaControl::Count, points as f32), (AlphaControl::Thickness, 2.0)]);
            assert!(cut == 0, "{points} rays: {cut} edge pixels are covered");
        }
    }

    #[test]
    fn profiles_fall_from_the_middle_to_nothing_at_the_rim() {
        for id in ["profile_bell", "profile_cone", "profile_pyramid", "profile_dome"] {
            let heights: Vec<f32> = (0..10).map(|i| at(id, i as f32 * 0.1, 0.0)).collect();
            assert!(heights.windows(2).all(|pair| pair[1] < pair[0]), "{id} falls outwards: {heights:?}");
            assert!(heights[0] > 0.9 && at(id, 0.995, 0.0) < 0.05, "{id}: {heights:?}");
        }
        assert!(at("profile_pyramid", 0.5, 0.5) > at("profile_cone", 0.5, 0.5) + 0.1, "a pyramid keeps its height along its ridges");
        // The pyramid's faces stay flat up to the tip: equal steps fall by equal heights
        let face = [0.0, 0.05, 0.1].map(|x| at("profile_pyramid", x, 0.0));
        assert!(((face[0] - face[1]) - (face[1] - face[2])).abs() < 0.01, "{face:?}");
    }
}
