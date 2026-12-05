//! From pointer samples to stamps: picking, lazy mouse, spacing along the surface, stamp
//! frames, jitter and symmetry.

use serde::{Deserialize, Serialize};
use texturecraft_geom::glam::{Mat3, Quat, Vec2, Vec3};
use texturecraft_geom::{Bvh, Mesh, OrbitCamera, surface_at};
use texturecraft_texel::noise::pcg3d;

use crate::brush::{Alignment, BrushSettings, JitterAxis, SizeSpace};
use crate::stamp_source::StampSource;

/// Scene access for picking.
pub struct PickCtx<'a> {
    pub mesh: &'a Mesh,
    pub bvh: &'a Bvh,
    pub camera: &'a OrbitCamera,
    /// Viewport size in pixels.
    pub viewport: Vec2,
}

/// A point on the mesh under the cursor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceHit {
    pub pos: Vec3,
    pub nrm: Vec3,
    pub tri: u32,
    pub uv: Vec2,
    pub material: usize,
    pub screen: Vec2,
}

/// Pick the mesh at a viewport pixel (origin top-left).
pub fn pick(ctx: &PickCtx, screen: Vec2) -> Option<SurfaceHit> {
    pick_filtered(ctx, screen, &|_| true)
}

/// Pick the nearest triangle accepted by `filter` at a viewport pixel.
pub fn pick_filtered(ctx: &PickCtx, screen: Vec2, filter: &dyn Fn(u32) -> bool) -> Option<SurfaceHit> {
    let vp = ctx.viewport.max(Vec2::ONE);
    let ndc = Vec2::new(screen.x / vp.x * 2.0 - 1.0, 1.0 - screen.y / vp.y * 2.0);
    let ray = ctx.camera.ray(ndc, vp.x / vp.y);
    let hit = ctx.bvh.closest_filtered(ray.origin, ray.dir, f32::MAX, filter)?;
    let s = surface_at(ctx.mesh, hit.tri, hit.u, hit.v)?;
    Some(SurfaceHit { pos: s.pos, nrm: s.nrm, tri: hit.tri, uv: s.uv, material: ctx.mesh.material_of(hit.tri as usize).unwrap_or(0), screen })
}

/// World radius of a stamp at `hit` under pen `pressure` 0..1: `object_radius` scaled by the view (Viewport) or the hit's UV density (Texture).
/// Texture takes the material's density where the hit triangle has no UV area, and the object radius only without any.
pub fn stamp_radius(settings: &BrushSettings, object_radius: f32, mesh: &Mesh, camera: &OrbitCamera, hit: &SurfaceHit, pressure: f32) -> f32 {
    // Keeps the viewport scale finite with the camera on its target
    const MIN_CAMERA_DISTANCE: f32 = 1e-4;

    let radius = object_radius * settings.pressure_size(pressure);
    match settings.size_space {
        SizeSpace::Object => radius,
        SizeSpace::Viewport => radius * (hit.pos.distance(camera.eye()) / camera.distance.max(MIN_CAMERA_DISTANCE)),
        SizeSpace::Texture => mesh
            .triangle_uv_density(hit.tri as usize)
            .or_else(|| mesh.uv_density(hit.material))
            .map_or(radius, |density| settings.uv_stamp_radius(pressure) * density),
    }
}

/// Viewport pixel of world point `p`, or None behind the camera
fn to_screen(ctx: &PickCtx, p: Vec3) -> Option<Vec2> {
    let aspect = ctx.viewport.x.max(1.0) / ctx.viewport.y.max(1.0);
    ctx.camera.project(p, aspect).map(|ndc| Vec2::new((ndc.x * 0.5 + 0.5) * ctx.viewport.x, (0.5 - ndc.y * 0.5) * ctx.viewport.y))
}

/// The surface point nearest to `p` within `max_dist`, independent of any view (`screen` is zero)
pub fn nearest_surface_filtered(mesh: &Mesh, bvh: &Bvh, point: Vec3, max_dist: f32, filter: &dyn Fn(u32) -> bool) -> Option<SurfaceHit> {
    let hit = bvh.nearest(point, max_dist, filter)?;
    let surface = surface_at(mesh, hit.tri, hit.u, hit.v)?;

    Some(SurfaceHit {
        pos: surface.pos,
        nrm: surface.nrm,
        tri: hit.tri,
        uv: surface.uv,
        material: mesh.material_of(hit.tri as usize).unwrap_or(0),
        screen: Vec2::ZERO,
    })
}

/// Random channels of a stamp's jitters (each draws its own number from the stamp's seed)
const JITTER_ANGLE: u32 = 1;
const JITTER_SIZE: u32 = 2;
const JITTER_ACROSS: u32 = 3;
const JITTER_ALONG: u32 = 4;
const JITTER_FLOW: u32 = 5;

/// Added to a jitter's channel for the second random number a Gaussian value needs
const SECOND_NUMBER_CHANNEL_OFFSET: u32 = 16;

/// Full angle jitter turns a stamp this far either way (degrees)
const HALF_TURN_DEGREES: f32 = 180.0;

/// Smallest size jitter leaves a stamp, as a fraction of its radius
const MIN_JITTERED_SIZE: f32 = 0.05;

/// One brush dab in world space
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stamp {
    pub center: Vec3,
    pub normal: Vec3,
    pub tangent: Vec3,
    pub bitangent: Vec3,
    pub radius: f32,
    pub flow: f32,
    pub hardness: f32,
    /// Half-depth of the stamp volume relative to the radius
    pub depth: f32,
    /// Varies procedural alphas per stamp
    pub seed: u32,
    /// A symmetry copy's way back to its source: it paints where the source would, mirrored
    pub source: Option<StampSource>,
}

impl Stamp {
    /// Conservative radius multiplier covering the corners of a rotated square dab.
    pub const PLANAR_RADIUS_SCALE: f32 = 1.42;

    /// World-space half-extents of the volume tested by the stamp rasterizers.
    pub fn world_extent(&self) -> Vec3 {
        // Project the tangent-plane disk of radius sqrt(2) and the normal slab onto each world axis
        let squared = self.tangent * self.tangent + self.bitangent * self.bitangent;
        let planar = Vec3::new(squared.x.sqrt(), squared.y.sqrt(), squared.z.sqrt());
        (planar * Self::PLANAR_RADIUS_SCALE + self.normal.abs() * self.depth) * self.radius
    }
}

/// An in-progress stroke.
#[derive(Clone, Debug)]
pub struct Stroke {
    pub settings: BrushSettings,
    /// Brush radius in world units at full pressure.
    pub radius: f32,
    center: Vec3,
    last: Option<SurfaceHit>,
    /// The last Texture dab's unjittered hit, sized again at the current pen pressure.
    last_texture_stamp: Option<SurfaceHit>,
    distance_since_stamp: f32,
    lazy: Option<Vec2>,
    count: u32,
    last_direction: Option<Vec3>,
    /// The surface normal where the stroke started, which a Planar stroke keeps
    plane_normal: Option<Vec3>,
    /// Every stamp emitted so far (for replay, inspect and tests).
    pub stamps: Vec<Stamp>,
}

const MIN_STEP_WORLD: f32 = 1e-6;
const SNAP_RADIUS_MULTIPLIER: f32 = 2.0;

/// Distances along a segment of length `len` at which stamps sit: `first`, then every `step`, up to
/// the end. Every stamp of a long segment is yielded; the walk only ends early where a step no
/// longer moves the distance (far beyond any mesh) and could never reach the end.
fn stamp_distances(first: f32, len: f32, step: f32) -> impl Iterator<Item = f32> {
    std::iter::successors(Some(first), move |distance| Some(distance + step).filter(|next| next > distance)).take_while(move |distance| *distance <= len)
}

fn rand01(n: u32, k: u32) -> f32 {
    pcg3d(n, k, 0x5EED)[0] as f32 / u32::MAX as f32
}

/// The texture's axes on triangle `triangle` seen from the side `normal` points to
struct UvFrame {
    /// The texture's up direction (towards smaller v, as the 2D view shows it), in world space
    up: Vec3,
    /// Whether the triangle's UVs are a mirror image of the surface, as on a mirrored UV island
    mirrored: bool,
}

/// The texture's axes on triangle `triangle`, None without UV area
fn uv_frame(mesh: &Mesh, triangle: u32, normal: Vec3) -> Option<UvFrame> {
    let [a, b, c] = mesh.tri(triangle as usize)?;
    let (position_a, position_b, position_c) = (*mesh.positions.get(a)?, *mesh.positions.get(b)?, *mesh.positions.get(c)?);
    let (uv_a, uv_b, uv_c) = (*mesh.uvs.get(a)?, *mesh.uvs.get(b)?, *mesh.uvs.get(c)?);
    let (edge_b, edge_c) = (position_b - position_a, position_c - position_a);
    let (uv_edge_b, uv_edge_c) = (uv_b - uv_a, uv_c - uv_a);

    // Solve the edges for the direction of growing v; only the determinant's sign matters for tiny UV triangles
    let determinant = uv_edge_b.x * uv_edge_c.y - uv_edge_c.x * uv_edge_b.y;
    if determinant == 0.0 {
        return None;
    }

    let along_v = (edge_c * uv_edge_b.x - edge_b * uv_edge_c.x) * determinant.signum();
    let up = (-along_v).try_normalize()?;

    // With u to the right and v down, as the 2D view shows them, growing u and v turn against the normal unless the island is mirrored
    let mirrored = edge_b.cross(edge_c).dot(normal) * determinant > 0.0;
    Some(UvFrame { up, mirrored })
}

fn camera_up(forward: Vec3) -> Vec3 {
    forward.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X).cross(forward)
}

fn surface_tangent(normal: Vec3, up_source: Vec3) -> Vec3 {
    let up = (up_source - normal * normal.dot(up_source)).try_normalize().unwrap_or_else(|| normal.any_orthonormal_vector());
    up.cross(normal).try_normalize().unwrap_or_else(|| normal.any_orthonormal_vector())
}

fn tilted_frame(normal: Vec3, unturned_tangent: Vec3, angle_radians: f32, mirrored: bool) -> Mat3 {
    // The flip and reverse turn keep the stamp pointing the same way in texture space
    let turn = Quat::from_axis_angle(normal, if mirrored { -angle_radians } else { angle_radians });
    let turned_tangent = turn * unturned_tangent;
    let bitangent = normal.cross(turned_tangent);
    let tangent = if mirrored { -turned_tangent } else { turned_tangent };
    Mat3::from_cols(tangent, bitangent, normal)
}

/// Tangent, bitangent and normal of a stationary UV-aligned stamp, before jitter and path following
pub fn uv_stamp_frame(mesh: &Mesh, camera: &OrbitCamera, hit: &SurfaceHit, angle_degrees: f32) -> Mat3 {
    let uv = uv_frame(mesh, hit.tri, hit.nrm);
    let up = uv.as_ref().map_or_else(|| camera_up(camera.forward()), |frame| frame.up);
    tilted_frame(hit.nrm, surface_tangent(hit.nrm, up), angle_degrees.to_radians(), uv.is_some_and(|frame| frame.mirrored))
}

/// Move a stamp frame through a symmetry transform, keeping the source frame's handedness
pub fn symmetry_stamp_frame(frame: Mat3, transform: Mat3) -> Mat3 {
    let tangent = transform * frame.x_axis;
    let normal = transform * frame.z_axis;
    let bitangent = normal.cross(tangent);
    let bitangent = if frame.determinant() < 0.0 { -bitangent } else { bitangent };
    Mat3::from_cols(tangent, bitangent, normal)
}

impl Stroke {
    pub fn new(settings: &BrushSettings, mesh: &Mesh) -> Stroke {
        let s = settings.sanitized();
        let (lo, hi) = mesh.bounds();
        let diag = (hi - lo).length().max(1e-4);
        Stroke {
            radius: s.size * diag,
            settings: s,
            center: (lo + hi) * 0.5,
            last: None,
            last_texture_stamp: None,
            distance_since_stamp: 0.0,
            lazy: None,
            count: 0,
            last_direction: None,
            plane_normal: None,
            stamps: Vec::new(),
        }
    }

    /// Feed a pointer position (pixels) with pen pressure (1 for a mouse). Returns new stamps.
    pub fn add(&mut self, ctx: &PickCtx, screen: Vec2, pressure: f32) -> Vec<Stamp> {
        if self.last.is_some_and(|last| !last.screen.is_finite()) {
            // Reset before applying the lazy mouse when the previous point cannot project
            self.lift();
        }

        let mut sample = screen;
        let drag_radius_px = self.settings.lazy;
        if drag_radius_px > 0.0 {
            let anchor = *self.lazy.get_or_insert(screen);
            let offset = screen - anchor;
            let distance_px = offset.length();
            let dragged = if distance_px > drag_radius_px { anchor + offset * (1.0 - drag_radius_px / distance_px) } else { anchor };
            self.lazy = Some(dragged);
            if self.last.is_some() && dragged == anchor {
                return Vec::new();
            }

            sample = dragged;
        }

        let mut stamps = Vec::new();
        self.feed(ctx, sample, pressure, 0, &mut stamps);
        self.finish(stamps)
    }

    /// Feed a point already on the surface that the view cannot see (a 3D path sample on the
    /// far side, painted where it lies rather than where the view sees it): stamps between
    /// samples snap to the nearest surface. The caller rasterizes these stamps without view culling.
    /// Returns new stamps.
    pub fn add_surface(&mut self, ctx: &PickCtx, hit: SurfaceHit, pressure: f32) -> Vec<Stamp> {
        let radius = self.radius_at(ctx, &hit, pressure);

        // A later screen sample resumes from this projection or starts a run if it is missing
        let hit = SurfaceHit { screen: to_screen(ctx, hit.pos).unwrap_or(Vec2::NAN), ..hit };
        self.lazy = hit.screen.is_finite().then_some(hit.screen);

        // A point on the chord is at most half its length from one of the surface endpoints
        let half_chord = self.last.map_or(0.0, |last| last.pos.distance(hit.pos) * 0.5);
        let snap_reach = (radius * 2.0).max(half_chord + radius);
        let mut stamps = Vec::new();
        self.advance(ctx, hit, (radius, pressure), &mut stamps, |point| nearest_surface_filtered(ctx.mesh, ctx.bvh, point, snap_reach, &|_| true), true);
        self.finish(stamps)
    }

    /// The next point starts a new run: the curve left the surface in between
    pub fn lift(&mut self) {
        self.last = None;
        self.lazy = None;
    }

    /// Add symmetry copies and retain the resulting stamps for the stroke.
    fn finish(&mut self, originals: Vec<Stamp>) -> Vec<Stamp> {
        if !self.settings.symmetry.any() {
            self.stamps.extend_from_slice(&originals);
            return originals;
        }

        let mut stamps = Vec::with_capacity(originals.len() * 2);
        for stamp in originals {
            stamps.push(stamp);
            stamps.extend(self.mirrors(&stamp));
        }

        self.stamps.extend_from_slice(&stamps);
        stamps
    }

    /// The stamp radius at `hit` under `pressure`
    fn radius_at(&self, ctx: &PickCtx, hit: &SurfaceHit, pressure: f32) -> f32 {
        stamp_radius(&self.settings, self.radius, ctx.mesh, ctx.camera, hit, pressure)
    }

    fn feed(&mut self, ctx: &PickCtx, screen: Vec2, pressure: f32, subdivision_depth: u32, stamps: &mut Vec<Stamp>) {
        const MAX_SUBDIVISION_DEPTH: u32 = 4;
        const MAX_SUBDIVISIONS: u32 = 64;
        const SUBDIVIDE_RADIUS_MULTIPLIER: f32 = 4.0;

        let Some(hit) = pick(ctx, screen) else {
            self.last = None;
            return;
        };

        let radius = self.radius_at(ctx, &hit, pressure);
        if let Some(last) = self.last {
            let distance = hit.pos.distance(last.pos);
            if distance > SUBDIVIDE_RADIUS_MULTIPLIER * radius && subdivision_depth < MAX_SUBDIVISION_DEPTH {
                // Resample in screen space to follow the surface across a silhouette
                let subdivisions = ((distance / radius).ceil() as u32).clamp(2, MAX_SUBDIVISIONS);
                for index in 1..=subdivisions {
                    let sample = last.screen + (screen - last.screen) * (index as f32 / subdivisions as f32);
                    self.feed(ctx, sample, pressure, subdivision_depth + 1, stamps);
                }

                return;
            }
        }

        self.advance(ctx, hit, (radius, pressure), stamps, |point| to_screen(ctx, point).and_then(|screen| pick(ctx, screen)), false);
    }

    /// Stamp every spacing step from the last hit to `hit`, each snapped to the surface by
    /// `snap`. Hidden runs orient camera-aligned stamps toward the sampled surface.
    fn advance(
        &mut self,
        ctx: &PickCtx,
        hit: SurfaceHit,
        (radius, pressure): (f32, f32),
        out: &mut Vec<Stamp>,
        snap: impl Fn(Vec3) -> Option<SurfaceHit>,
        hidden: bool,
    ) {
        const MIN_MOVEMENT_WORLD: f32 = 1e-9;

        let Some(last) = self.last else {
            out.push(self.stamp(ctx, &hit, radius, hidden));
            self.last = Some(hit);
            self.last_texture_stamp = (self.settings.size_space == SizeSpace::Texture).then_some(hit);
            self.distance_since_stamp = 0.0;
            return;
        };

        let segment = hit.pos - last.pos;
        let length = segment.length();
        if !length.is_finite() || length < MIN_MOVEMENT_WORLD {
            return;
        }

        self.last_direction = Some(segment / length);
        self.last = Some(hit);
        if self.settings.size_space == SizeSpace::Texture {
            let sample = |stroke: &Self, offset: f32| {
                if offset == 0.0 {
                    return (last, stroke.radius_at(ctx, &last, pressure));
                }
                if offset == length {
                    return (hit, radius);
                }
                let point = last.pos + segment * (offset / length);
                if let Some(surface) = snap(point).filter(|surface| hidden || surface.pos.distance(point) < radius * SNAP_RADIUS_MULTIPLIER) {
                    return (surface, stroke.radius_at(ctx, &surface, pressure));
                }
                (SurfaceHit { pos: point, ..hit }, radius)
            };
            self.advance_texture(ctx, (length, radius, pressure), last, out, sample, hidden);
            return;
        }

        let step = (self.settings.spacing * 2.0 * radius).max(MIN_STEP_WORLD);
        let first = step - self.distance_since_stamp;
        let first = if first < 0.0 {
            // A walk that ended early can carry more than one step of distance into the next segment
            first.rem_euclid(step)
        } else {
            first
        };

        let mut last_stamp = first - step;
        for offset in stamp_distances(first, length, step) {
            let point = last.pos + segment * (offset / length);
            let surface = snap(point)
                .filter(|surface| hidden || surface.pos.distance(point) < radius * SNAP_RADIUS_MULTIPLIER)
                .unwrap_or(SurfaceHit { pos: point, ..hit });
            out.push(self.stamp(ctx, &surface, radius, hidden));
            last_stamp = offset;
        }

        self.distance_since_stamp = length - last_stamp;
    }

    fn advance_texture(
        &mut self,
        ctx: &PickCtx,
        (length, end_radius, pressure): (f32, f32, f32),
        start: SurfaceHit,
        out: &mut Vec<Stamp>,
        sample: impl Fn(&Self, f32) -> (SurfaceHit, f32),
        hidden: bool,
    ) {
        const SEAM_REFINEMENTS: usize = 12;

        let spacing = self.settings.spacing;
        let mut previous_radius = self.radius_at(ctx, &self.last_texture_stamp.unwrap_or(start), pressure);
        let mut walked = 0.0;
        let mut carried = self.distance_since_stamp;
        loop {
            let next_offset = |radii: f32| walked + ((spacing * radii).max(MIN_STEP_WORLD) - carried).max(0.0);
            let nominal = next_offset(2.0 * previous_radius);
            if nominal > length && end_radius >= previous_radius {
                break;
            }

            let mut offset = nominal.min(length);
            let mut candidate = sample(self, offset);
            if candidate.1 < previous_radius {
                // The smaller dab may not reach back to the last one. Allow a shorter gap based on both radii.
                let mut lower = next_offset(previous_radius + candidate.1);
                if lower > offset {
                    break;
                }
                // Try the shorter interval directly. If it crosses back to the large side,
                // refine the bracket between that point and the known valid smaller dab.
                let mut probe = lower;
                for _ in 0..=SEAM_REFINEMENTS {
                    if probe >= offset {
                        break;
                    }
                    let earlier = sample(self, probe);
                    if probe >= next_offset(previous_radius + earlier.1) {
                        offset = probe;
                        candidate = earlier;
                    } else {
                        lower = probe;
                    }
                    let midpoint = lower.midpoint(offset);
                    if midpoint <= lower {
                        break;
                    }
                    probe = midpoint;
                }
            } else if nominal > length {
                break;
            }

            if offset <= walked && carried == 0.0 {
                break;
            }
            let (surface, radius) = candidate;
            out.push(self.stamp(ctx, &surface, radius, hidden));
            self.last_texture_stamp = Some(surface);
            previous_radius = radius;
            walked = offset;
            carried = 0.0;
        }

        self.distance_since_stamp = carried + (length - walked);
    }

    /// The next stamp at `hit`: oriented to the surface or the camera, then jittered
    fn stamp(&mut self, ctx: &PickCtx, hit: &SurfaceHit, radius: f32, hidden: bool) -> Stamp {
        let settings = &self.settings;
        let seed = self.count;
        self.count = self.count.wrapping_add(1);
        let jitter = |channel: u32, amount: f32| {
            if amount > 0.0 {
                settings.jitter_distribution.sample(rand01(seed, channel), rand01(seed, channel + SECOND_NUMBER_CHANNEL_OFFSET)) * amount
            } else {
                0.0
            }
        };

        // Frame: the normal, and an up direction from the camera, the texture or the stroke's path
        let forward = ctx.camera.forward();
        let normal = match settings.alignment {
            Alignment::Tangent | Alignment::Uv => hit.nrm,
            // Use the camera axis from the side that faces the hidden surface
            Alignment::Camera if hidden && hit.nrm.dot(forward) > 0.0 => forward,
            Alignment::Camera => -forward,
            Alignment::Planar => *self.plane_normal.get_or_insert(hit.nrm),
        };
        let uv_frame = match settings.alignment {
            Alignment::Uv => uv_frame(ctx.mesh, hit.tri, normal),
            Alignment::Tangent | Alignment::Camera | Alignment::Planar => None,
        };
        let base_up = uv_frame.as_ref().map_or_else(|| camera_up(forward), |frame| frame.up);
        let up_source = if settings.follow_path { self.last_direction.unwrap_or(base_up) } else { base_up };
        let unturned_tangent = surface_tangent(normal, up_source);

        // Jitter: angle, size, position and flow
        let angle = (settings.angle + jitter(JITTER_ANGLE, settings.jitter_angle) * HALF_TURN_DEGREES).to_radians();
        let frame = tilted_frame(normal, unturned_tangent, angle, uv_frame.is_some_and(|frame| frame.mirrored));
        let (tangent, bitangent) = (frame.x_axis, frame.y_axis);
        let jittered_radius = radius * (1.0 + jitter(JITTER_SIZE, settings.jitter_size)).max(MIN_JITTERED_SIZE);
        let offset = match settings.jitter_axis {
            JitterAxis::Both => tangent * jitter(JITTER_ACROSS, 1.0) + bitangent * jitter(JITTER_ALONG, 1.0),
            JitterAxis::Single => {
                // Across the stroke's direction, whatever the stamp's turn; the first stamp has no direction yet
                let across = self.last_direction.and_then(|direction| normal.cross(direction).try_normalize()).unwrap_or(unturned_tangent);
                across * jitter(JITTER_ACROSS, 1.0)
            }
        } * settings.jitter_position
            * radius;
        let flow = (settings.flow * (1.0 - jitter(JITTER_FLOW, settings.jitter_flow).abs())).clamp(0.0, 1.0);

        Stamp {
            center: hit.pos + offset,
            normal,
            tangent,
            bitangent,
            radius: jittered_radius,
            flow,
            hardness: settings.hardness,
            depth: settings.depth,
            seed,
            source: None,
        }
    }

    /// Mirror copies of a stamp for the enabled symmetry axes, then radial copies of it and its mirrors
    fn mirrors(&self, stamp: &Stamp) -> Vec<Stamp> {
        let symmetry = self.settings.symmetry;
        if !symmetry.any() {
            return Vec::new();
        }

        let origin = symmetry.origin(self.center);
        let mut copies = Vec::new();
        let mut maps = Vec::new();
        let frame = Mat3::from_cols(stamp.tangent, stamp.bitangent, stamp.normal);
        for sign in symmetry.mirror_signs().skip(1) {
            let map = Mat3::from_diagonal(sign);
            let copy_frame = symmetry_stamp_frame(frame, map);
            let source = Some(StampSource { origin, to_source: map.transpose() });
            copies.push(Stamp {
                center: origin + (stamp.center - origin) * sign,
                normal: copy_frame.z_axis,
                tangent: copy_frame.x_axis,
                bitangent: copy_frame.y_axis,
                source,
                ..*stamp
            });
            maps.push(map);
        }

        if symmetry.radial_on() {
            let axis = symmetry.radial_axis();
            let to_turn: Vec<(Stamp, Mat3)> = std::iter::once((*stamp, Mat3::IDENTITY)).chain(copies.iter().copied().zip(maps)).collect();

            for copy in 1..symmetry.radial {
                let turn = Quat::from_axis_angle(axis, symmetry.radial_angle(copy));
                copies.extend(to_turn.iter().map(|(base, map)| Stamp {
                    center: origin + turn * (base.center - origin),
                    normal: turn * base.normal,
                    tangent: turn * base.tangent,
                    bitangent: turn * base.bitangent,
                    source: Some(StampSource { origin, to_source: (Mat3::from_quat(turn) * *map).transpose() }),
                    ..*base
                }));
            }
        }

        copies
    }

    /// The center of the mesh the stroke paints, which the symmetry planes are measured from
    pub fn center(&self) -> Vec3 {
        self.center
    }

    pub fn last_hit(&self) -> Option<SurfaceHit> {
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::JitterDistribution;
    use texturecraft_geom::primitives;

    fn ctx_parts() -> (Mesh, Bvh, OrbitCamera) {
        let m = primitives::sphere(1.0, 64, 32);
        let b = Bvh::new(&m);
        let mut c = OrbitCamera::default();
        c.pitch = 0.0;
        c.frame(Vec3::splat(-1.0), Vec3::splat(1.0));
        (m, b, c)
    }

    /// A far-side surface point (stored on a surface the view cannot see) and its hit
    fn far_side_hit(mesh: &Mesh, bvh: &Bvh, camera: &OrbitCamera) -> SurfaceHit {
        let far_side = camera.forward().normalize();
        nearest_surface_filtered(mesh, bvh, far_side, 0.1, &|_| true).unwrap()
    }

    /// After a hidden surface point, a distant screen sample resamples from where that point
    /// projects, not from the viewport origin (which would paint across the model)
    #[test]
    fn a_screen_sample_after_a_hidden_point_resamples_from_where_it_projects() {
        let (mesh, bvh, camera) = ctx_parts();
        let context = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport: Vec2::new(400.0, 400.0) };
        let mut stroke = Stroke::new(&BrushSettings { size: 0.01, ..BrushSettings::default() }, &mesh);
        assert!(!stroke.add_surface(&context, far_side_hit(&mesh, &bvh, &camera), 1.0).is_empty());

        // Move along the same screen row as the hidden point's projection
        let stamps = stroke.add(&context, Vec2::new(300.0, 200.0), 1.0);

        assert!(!stamps.is_empty(), "the visible point is painted");
        assert!(stamps.iter().all(|stamp| stamp.center.y.abs() < 0.1), "every stamp stays on the row between the two points");
    }

    /// With the lazy mouse on, a screen sample after a hidden point trails from where that point
    /// projects, not from the last visible sample (which would paint back across the model)
    #[test]
    fn the_lazy_mouse_follows_a_hidden_run() {
        let (mesh, bvh, camera) = ctx_parts();
        let context = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport: Vec2::new(400.0, 400.0) };
        let mut stroke = Stroke::new(&BrushSettings { size: 0.01, lazy: 100.0, ..BrushSettings::default() }, &mesh);
        assert!(!stroke.add(&context, Vec2::new(300.0, 200.0), 1.0).is_empty(), "the first visible sample paints");

        // The hidden point projects to the view center
        assert!(!stroke.add_surface(&context, far_side_hit(&mesh, &bvh, &camera), 1.0).is_empty());

        // The next pointer sample is within the lazy radius of the hidden point
        let stamps = stroke.add(&context, Vec2::new(120.0, 200.0), 1.0);

        assert!(stamps.is_empty(), "the lazy mouse waits at the hidden point's projection");
    }

    /// With the lazy mouse on, the first screen sample after a hidden point that does not project
    /// (behind the camera) starts a new run and paints, instead of being held back
    #[test]
    fn a_screen_sample_after_a_point_behind_the_camera_starts_a_new_run() {
        let (mesh, bvh, mut camera) = ctx_parts();
        camera.distance = 0.7;
        let context = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport: Vec2::splat(400.0) };
        let mut stroke = Stroke::new(&BrushSettings { lazy: 100.0, ..BrushSettings::default() }, &mesh);
        let behind = nearest_surface_filtered(&mesh, &bvh, Vec3::Z, 0.1, &|_| true).unwrap();
        assert!(to_screen(&context, behind.pos).is_none());

        stroke.add_surface(&context, behind, 1.0);
        let visible = stroke.add(&context, Vec2::splat(200.0), 1.0);

        assert!(!visible.is_empty(), "the visible sample paints");
    }

    /// Hidden stamps between two distant surface points stay on the curved surface, not on the
    /// chord between them
    #[test]
    fn hidden_stamps_between_distant_points_stay_on_the_surface() {
        let (mesh, bvh, camera) = ctx_parts();
        let context = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport: Vec2::new(400.0, 400.0) };
        let mut stroke = Stroke::new(&BrushSettings { size: 0.003, ..BrushSettings::default() }, &mesh);
        let on_sphere = |point: Vec3| nearest_surface_filtered(&mesh, &bvh, point.normalize(), 0.1, &|_| true).unwrap();
        let start = on_sphere(Vec3::new(0.3, 0.0, -1.0));
        let end = on_sphere(Vec3::new(-0.3, 0.0, -1.0));

        // This chord leaves the sphere by more than two brush radii
        stroke.add_surface(&context, start, 1.0);
        let stamps = stroke.add_surface(&context, end, 1.0);

        assert!(stamps.len() > 10, "the run is stamped: {}", stamps.len());
        assert!(stamps.iter().all(|stamp| (stamp.center.length() - 1.0).abs() < 0.01), "a stamp is off the surface");
    }

    #[test]
    fn a_long_run_stamps_to_its_end_and_the_next_segment_goes_on_from_there() {
        let mesh = primitives::plane(2.0, 1);
        let bvh = Bvh::new(&mesh);
        let camera = OrbitCamera::default();
        let context = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport: Vec2::splat(400.0) };
        let settings = BrushSettings { size: 0.0005, spacing: 0.01, ..BrushSettings::default() };
        let mut stroke = Stroke::new(&settings, &mesh);
        let hit = |x| nearest_surface_filtered(&mesh, &bvh, Vec3::new(x, 0.0, 0.0), 0.01, &|_| true).unwrap();
        let join = hit(0.2);
        stroke.add_surface(&context, hit(-0.6), 1.0);

        let long = stroke.add_surface(&context, join, 1.0);
        let next = stroke.add_surface(&context, hit(0.25), 1.0);

        let spacing = long.windows(2).map(|pair| pair[0].center.distance(pair[1].center)).fold(0.0, f32::max);

        assert!(long.last().is_some_and(|stamp| join.pos.x - stamp.center.x <= spacing * 1.01), "the first segment is stamped all the way to its end");
        assert!(!next.is_empty(), "the next segment still paints");
        assert!(next.iter().all(|stamp| stamp.center.x >= join.pos.x - 1e-6), "the next segment never backtracks");
    }

    /// After a lift (a gap in the curve), the next run starts at its own sample, not at the
    /// lazy mouse position left by the previous run
    #[test]
    fn a_lift_resets_the_lazy_mouse() {
        let (mesh, bvh, camera) = ctx_parts();
        let context = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport: Vec2::new(400.0, 400.0) };
        let mut stroke = Stroke::new(&BrushSettings { lazy: 100.0, ..BrushSettings::default() }, &mesh);
        stroke.add_surface(&context, far_side_hit(&mesh, &bvh, &camera), 1.0);
        stroke.lift();
        let target = pick(&context, Vec2::new(250.0, 200.0)).unwrap().pos;
        let stamps = stroke.add(&context, Vec2::new(250.0, 200.0), 1.0);

        assert!(stamps.first().is_some_and(|stamp| stamp.center.distance(target) < 0.01), "the run starts at its sample");
    }

    /// A camera-aligned stamp on a surface the view cannot see faces that surface's side
    #[test]
    fn a_hidden_camera_aligned_stamp_faces_its_surface() {
        let (mesh, bvh, camera) = ctx_parts();
        let context = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport: Vec2::new(400.0, 400.0) };
        let mut stroke = Stroke::new(&BrushSettings { alignment: Alignment::Camera, ..BrushSettings::default() }, &mesh);
        let hit = far_side_hit(&mesh, &bvh, &camera);
        let stamps = stroke.add_surface(&context, hit, 1.0);

        assert!(stamps.first().is_some_and(|stamp| stamp.normal.dot(hit.nrm) > 0.0), "the stamp faces the far-side surface");

        // A visible camera-aligned stamp still faces the camera
        let mut stroke = Stroke::new(&BrushSettings { alignment: Alignment::Camera, ..BrushSettings::default() }, &mesh);
        let visible = stroke.add(&context, Vec2::new(200.0, 200.0), 1.0);

        assert!(visible.first().is_some_and(|stamp| stamp.normal.dot(camera.forward()) < 0.0), "a visible stamp faces the camera");
    }

    #[test]
    fn a_long_segment_is_stamped_all_the_way_to_its_end() {
        let (len, step) = (10.0, 1e-4);

        let distances: Vec<f32> = stamp_distances(step, len, step).collect();

        assert!(distances.len() > 20_000, "far more stamps than a per-segment bound would allow");
        assert!(len - distances.last().copied().unwrap_or(0.0) <= step * 2.0, "the last stamp sits at the end of the segment");
        assert!(distances.windows(2).all(|pair| pair[1] > pair[0]));
    }

    #[test]
    fn a_step_too_small_to_move_the_distance_ends_the_walk() {
        assert_eq!(stamp_distances(1e8, 1e9, 1e-6).count(), 1);
    }

    #[test]
    fn spacing_controls_stamp_count() {
        let (m, b, c) = ctx_parts();
        let ctx = PickCtx { mesh: &m, bvh: &b, camera: &c, viewport: Vec2::new(400.0, 400.0) };
        let count = |spacing: f32| {
            let mut s = Stroke::new(&BrushSettings { spacing, ..BrushSettings::default() }, &m);
            let mut n = 0;
            for i in 0..=40 {
                n += s.add(&ctx, Vec2::new(150.0 + i as f32 * 2.5, 200.0), 1.0).len();
            }
            n
        };
        let dense = count(0.05);
        let sparse = count(0.5);
        assert!(dense > sparse * 5, "{dense} vs {sparse}");
        assert!(sparse >= 2);
    }

    #[test]
    fn size_spaces_measure_the_stamp_on_the_object_the_view_or_the_texture() {
        let (mesh, bvh, camera) = ctx_parts();

        // Off the sphere's vertex rows and columns, so every view's center hits inside one triangle
        let near = OrbitCamera { yaw: camera.yaw + 0.03, pitch: 0.05, ..camera };
        let far = OrbitCamera { distance: near.distance * 2.0, ..near };
        let mut large = mesh.clone();
        large.positions.iter_mut().for_each(|position| *position *= 2.0);
        let large_bvh = Bvh::new(&large);
        let mut large_view = near;
        large_view.frame(Vec3::splat(-2.0), Vec3::splat(2.0));
        let mut half_uvs = mesh.clone();
        half_uvs.uvs.iter_mut().for_each(|uv| *uv *= 0.5);

        // The first stamp at the view's center: its radius, the object radius and the view scale at its hit
        let stamp_in = |size_space: SizeSpace, mesh: &Mesh, bvh: &Bvh, camera: &OrbitCamera| {
            let ctx = PickCtx { mesh, bvh, camera, viewport: Vec2::new(400.0, 400.0) };
            let settings = BrushSettings { size_space, ..BrushSettings::default() };
            let mut stroke = Stroke::new(&settings, mesh);
            let radius = stroke.add(&ctx, Vec2::new(200.0, 200.0), 1.0)[0].radius;
            let hit = pick(&ctx, Vec2::new(200.0, 200.0)).unwrap();
            (radius, stroke.radius, hit.pos.distance(camera.eye()) / camera.distance)
        };

        let (object_near, object_size, near_view_scale) = stamp_in(SizeSpace::Object, &mesh, &bvh, &near);
        let (object_far, ..) = stamp_in(SizeSpace::Object, &mesh, &bvh, &far);
        let (object_half_uvs, ..) = stamp_in(SizeSpace::Object, &half_uvs, &bvh, &near);
        let (viewport_near, ..) = stamp_in(SizeSpace::Viewport, &mesh, &bvh, &near);
        let (viewport_far, _, far_view_scale) = stamp_in(SizeSpace::Viewport, &mesh, &bvh, &far);
        let (texture_near, ..) = stamp_in(SizeSpace::Texture, &mesh, &bvh, &near);
        let (texture_far, ..) = stamp_in(SizeSpace::Texture, &mesh, &bvh, &far);
        let (texture_large, ..) = stamp_in(SizeSpace::Texture, &large, &large_bvh, &large_view);
        let (texture_half_uvs, ..) = stamp_in(SizeSpace::Texture, &half_uvs, &bvh, &near);

        // Object keeps the world size, Viewport scales it by the hit's distance from the camera
        assert_eq!((object_near, object_far, object_half_uvs), (object_size, object_size, object_size));
        assert_eq!((viewport_near, viewport_far), (object_size * near_view_scale, object_size * far_view_scale));
        assert!(viewport_far > viewport_near, "{viewport_far} vs {viewport_near}");

        // Texture ignores the zoom and grows with the world each texel covers: twice the mesh or half the UVs double it
        assert_eq!(texture_far, texture_near);
        for doubled in [texture_large, texture_half_uvs] {
            assert!((doubled / texture_near - 2.0).abs() < 1e-3, "{doubled} vs {texture_near}");
        }

        // Brushes saved with the earlier flag load as Object or Viewport
        let mut saved = serde_json::to_value(BrushSettings::default()).unwrap();
        let fields = saved.as_object_mut().unwrap();
        fields.remove("size_space");
        let load = |fields: &serde_json::Map<String, serde_json::Value>| serde_json::from_value::<BrushSettings>(fields.clone().into()).unwrap().size_space;
        let mut flagged = fields.clone();
        flagged.insert("screen_space".into(), true.into());
        assert_eq!(load(&flagged), SizeSpace::Viewport);
        flagged.insert("screen_space".into(), false.into());
        assert_eq!(load(&flagged), SizeSpace::Object);
        assert_eq!(load(fields), SizeSpace::Object);
    }

    #[test]
    fn misses_produce_nothing_and_stamps_lie_on_the_surface() {
        let (m, b, c) = ctx_parts();
        let ctx = PickCtx { mesh: &m, bvh: &b, camera: &c, viewport: Vec2::new(400.0, 400.0) };
        let mut s = Stroke::new(&BrushSettings::default(), &m);
        assert!(s.add(&ctx, Vec2::new(2.0, 2.0), 1.0).is_empty());
        let st = s.add(&ctx, Vec2::new(200.0, 200.0), 1.0);
        assert_eq!(st.len(), 1);
        assert!((st[0].center.length() - 1.0).abs() < 0.01);
        assert!((st[0].tangent.dot(st[0].normal)).abs() < 1e-4);
    }

    #[test]
    fn planar_keeps_the_start_plane_and_uv_turns_to_the_texture_axes() {
        let (mut mesh, bvh, camera) = ctx_parts();

        // Swapped UVs put the texture's up along the sphere's latitudes, across the camera's up
        mesh.uvs.iter_mut().for_each(|uv| *uv = Vec2::new(uv.y, uv.x));
        let ctx = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport: Vec2::new(400.0, 400.0) };
        let stroke_stamps = |alignment: Alignment| {
            let mut stroke = Stroke::new(&BrushSettings { alignment, ..BrushSettings::default() }, &mesh);
            for step in 0..=40 {
                stroke.add(&ctx, Vec2::new(150.0 + step as f32 * 2.5, 200.0), 1.0);
            }
            stroke.stamps
        };
        let north_alignment = |stamp: &Stamp| stamp.bitangent.dot((Vec3::Y - stamp.normal * stamp.normal.dot(Vec3::Y)).normalize()).abs();

        let wrapped = stroke_stamps(Alignment::Tangent);
        let planar = stroke_stamps(Alignment::Planar);
        let uv = stroke_stamps(Alignment::Uv);
        assert!(wrapped.len() > 2 && planar.len() == wrapped.len() && uv.len() == wrapped.len(), "{} {} {}", wrapped.len(), planar.len(), uv.len());

        // Wrap turns with the curved surface; Planar keeps the first stamp's plane
        let (first, last) = (wrapped[0].normal, wrapped[wrapped.len() - 1].normal);
        assert!(first.dot(last) < 0.95, "the stroke crosses a curve: {first} {last}");
        assert!(planar.iter().all(|stamp| stamp.normal == planar[0].normal));
        assert_eq!(planar[0].normal, first, "the plane is the surface's where the stroke starts");

        // The camera's up runs along the meridians; the texture's up runs across them, towards smaller v
        let texture_up = |stamp: &Stamp| stamp.bitangent.dot(stamp.normal.cross(Vec3::Y).normalize());
        assert!(wrapped.iter().all(|stamp| north_alignment(stamp) > 0.9));
        assert!(uv.iter().all(|stamp| texture_up(stamp) > 0.9), "{:?}", uv.iter().map(texture_up).collect::<Vec<_>>());
    }

    #[test]
    fn symmetry_mirrors_stamps() {
        let (m, b, c) = ctx_parts();
        let ctx = PickCtx { mesh: &m, bvh: &b, camera: &c, viewport: Vec2::new(400.0, 400.0) };
        let mut st = BrushSettings::default();
        st.symmetry.x = true;
        let mut s = Stroke::new(&st, &m);
        let out = s.add(&ctx, Vec2::new(250.0, 200.0), 1.0);
        assert_eq!(out.len(), 2);
        assert!((out[0].center.x + out[1].center.x).abs() < 1e-4);

        st.symmetry.y = true;
        st.symmetry.z = true;
        let mut s = Stroke::new(&st, &m);
        assert_eq!(s.add(&ctx, Vec2::new(250.0, 180.0), 1.0).len(), 8);
    }

    #[test]
    fn symmetry_mirrors_about_the_moved_plane() {
        let (mesh, bvh, camera) = ctx_parts();
        let ctx = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport: Vec2::new(400.0, 400.0) };
        let mut settings = BrushSettings::default();
        settings.symmetry.x = true;
        settings.symmetry.offset = [0.25, 0.0, 0.0];
        let mut stroke = Stroke::new(&settings, &mesh);
        let stamps = stroke.add(&ctx, Vec2::new(250.0, 200.0), 1.0);
        assert_eq!(stamps.len(), 2, "one stamp and its copy");
        let (painted, copy) = (stamps[0], stamps[1]);

        // Mirrored about x = 0.25 instead of the mesh center (x = 0)
        assert!((painted.center.x + copy.center.x - 0.5).abs() < 1e-4, "{} {}", painted.center, copy.center);
        assert!((painted.center.y - copy.center.y).abs() < 1e-4 && (painted.center.z - copy.center.z).abs() < 1e-4);
    }

    #[test]
    fn default_symmetry_copies_match_the_mesh_centered_formula_bit_for_bit() {
        let (mesh, bvh, camera) = ctx_parts();
        let ctx = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport: Vec2::new(400.0, 400.0) };
        let mut settings = BrushSettings::default();
        settings.symmetry = crate::brush::Symmetry { x: true, y: true, radial: 3, axis: 1, ..settings.symmetry };
        let mut stroke = Stroke::new(&settings, &mesh);
        let stamps = stroke.add(&ctx, Vec2::new(250.0, 180.0), 1.0);

        // Copies as painting computed them before the plane could move: mirrors, then radial turns of each
        let (lo, hi) = mesh.bounds();
        let center = (lo + hi) * 0.5;
        let source = stamps[0].center;
        let mirrored = [Vec3::new(-1.0, 1.0, 1.0), Vec3::new(1.0, -1.0, 1.0), Vec3::new(-1.0, -1.0, 1.0)].map(|sign| center + (source - center) * sign);
        let to_turn: Vec<Vec3> = std::iter::once(source).chain(mirrored).collect();
        let turned = (1..3u8).flat_map(|copy| {
            let turn = Quat::from_axis_angle(Vec3::Y, f32::from(copy) * std::f32::consts::TAU / 3.0);
            to_turn.iter().map(move |point| center + turn * (*point - center)).collect::<Vec<_>>()
        });
        let expected: Vec<Vec3> = mirrored.into_iter().chain(turned).collect();

        let copies: Vec<Vec3> = stamps[1..].iter().map(|stamp| stamp.center).collect();
        assert_eq!(copies, expected);
    }

    #[test]
    fn a_double_mirror_keeps_the_alpha_of_a_mirrored_uv_stamp() {
        use crate::brush::{BrushAlpha, Shape};

        let mut mesh = primitives::plane(2.0, 1);
        mesh.uvs.iter_mut().for_each(|uv| uv.x = 1.0 - uv.x);
        let bvh = Bvh::new(&mesh);
        let camera = OrbitCamera::default();
        let ctx = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport: Vec2::splat(400.0) };
        let params = crate::AlphaParams { size_x: 0.75, size_y: 0.25, rotation: 30.0, ..Default::default() };
        let brush = BrushSettings {
            alignment: Alignment::Uv,
            angle: 20.0,
            alpha: BrushAlpha::Square,
            alpha_params: params,
            hardness: 1.0,
            symmetry: crate::Symmetry { x: true, z: true, ..Default::default() },
            ..Default::default()
        };
        let mut stroke = Stroke::new(&brush, &mesh);
        let hit = SurfaceHit { pos: Vec3::new(0.25, 0.0, 0.25), nrm: Vec3::Y, tri: 0, uv: Vec2::splat(0.5), material: 0, screen: Vec2::splat(200.0) };
        let stamps = stroke.add_surface(&ctx, hit, 1.0);
        let map = Mat3::from_diagonal(Vec3::new(-1.0, 1.0, -1.0));
        let source = stamps[0];
        let copy = stamps.iter().find(|stamp| stamp.source.is_some_and(|source| source.to_source == map)).unwrap();
        let (sin, cos) = params.rotation.to_radians().sin_cos();
        let offset = source.tangent * (0.6 * cos) + source.bitangent * (0.6 * sin);
        let shape = Shape::new(brush.alpha, None, None, params);
        let sample = |stamp: &Stamp, offset: Vec3| shape.sample(stamp.tangent.dot(offset), stamp.bitangent.dot(offset), stamp.hardness, stamp.seed);

        assert!(source.normal.cross(source.tangent).dot(source.bitangent) < 0.0);
        assert!(sample(&source, offset) > 0.9, "the source dab reaches the point on its long axis");
        assert!((sample(copy, map * offset) - sample(&source, offset)).abs() < 1e-5, "the copy paints the corresponding point");
    }

    #[test]
    fn a_zero_angle_span_paints_no_radial_copies() {
        let (mesh, bvh, camera) = ctx_parts();
        let ctx = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport: Vec2::new(400.0, 400.0) };
        let mut settings = BrushSettings::default();
        settings.symmetry.radial = 6;
        settings.symmetry.angle_span = 0.0;
        let mut stroke = Stroke::new(&settings, &mesh);

        // Six copies with no angle between them would all paint over the stroke
        assert_eq!(stroke.add(&ctx, Vec2::new(250.0, 180.0), 1.0).len(), 1);
    }

    /// Where Position Jitter puts each stamp of a stroke through the view's center along screen `direction`, relative to its
    /// unjittered place: (across, along) the stroke in stamp radii, from the second stamp on (the first has no direction yet)
    fn position_jitter_offsets(axis: JitterAxis, distribution: JitterDistribution, direction: Vec2) -> Vec<(f32, f32)> {
        let (mesh, bvh, camera) = ctx_parts();
        let ctx = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport: Vec2::new(400.0, 400.0) };
        let stamps_with = |jitter_position: f32| {
            let settings = BrushSettings { spacing: 0.01, jitter_position, jitter_axis: axis, jitter_distribution: distribution, ..BrushSettings::default() };
            let mut stroke = Stroke::new(&settings, &mesh);

            (0..=40).flat_map(|step| stroke.add(&ctx, Vec2::splat(200.0) + direction * (step as f32 * 2.5 - 50.0), 1.0)).collect::<Vec<_>>()
        };
        let (unjittered, jittered) = (stamps_with(0.0), stamps_with(1.0));
        assert_eq!(unjittered.len(), jittered.len());
        assert!(jittered.len() >= 100, "{} stamps", jittered.len());

        unjittered
            .windows(2)
            .zip(&jittered[1..])
            .map(|(steady, moved)| {
                let normal = steady[1].normal;
                let path = steady[1].center - steady[0].center;
                let along_path = (path - normal * normal.dot(path)).normalize();
                let offset = moved.center - steady[1].center;
                (offset.dot(normal.cross(along_path)) / moved.radius, offset.dot(along_path) / moved.radius)
            })
            .collect()
    }

    #[test]
    fn position_jitter_follows_its_axis_and_distribution() {
        let spread = |values: Vec<f32>| (values.iter().map(|value| value * value).sum::<f32>() / values.len() as f32).sqrt();
        let across = |offsets: &[(f32, f32)]| offsets.iter().map(|offset| offset.0).collect::<Vec<_>>();
        let along = |offsets: &[(f32, f32)]| offsets.iter().map(|offset| offset.1).collect::<Vec<_>>();
        let (horizontal, vertical) = (Vec2::X, Vec2::Y);

        // Both moves the stamps along the stroke too; Single only across it, whichever way the stroke runs (Follow Path off)
        let both = position_jitter_offsets(JitterAxis::Both, JitterDistribution::Uniform, horizontal);
        assert!(spread(along(&both)) > 0.3);
        for direction in [horizontal, vertical] {
            let single = position_jitter_offsets(JitterAxis::Single, JitterDistribution::Uniform, direction);
            assert!(spread(across(&single)) > 0.3, "{direction}");
            assert!(spread(along(&single)) < 0.1 * spread(across(&single)), "{direction}: {} along", spread(along(&single)));
        }

        // Gaussian bunches the stamps nearer the stroke than Uniform and never passes the full amount
        let uniform = position_jitter_offsets(JitterAxis::Single, JitterDistribution::Uniform, horizontal);
        let gaussian = position_jitter_offsets(JitterAxis::Single, JitterDistribution::Gaussian, horizontal);
        assert!(spread(across(&gaussian)) < 0.7 * spread(across(&uniform)));
        assert!(gaussian.iter().all(|offset| offset.0.hypot(offset.1) <= 1.0 + 1e-4));
    }

    /// The direction world vector `vector` on triangle `triangle` has in the texture
    fn texture_direction(mesh: &Mesh, triangle: u32, vector: Vec3) -> Vec2 {
        let [a, b, c] = mesh.tri(triangle as usize).unwrap();
        let (edge_b, edge_c) = (mesh.positions[b] - mesh.positions[a], mesh.positions[c] - mesh.positions[a]);
        let (uv_edge_b, uv_edge_c) = (mesh.uvs[b] - mesh.uvs[a], mesh.uvs[c] - mesh.uvs[a]);

        // The vector as a mix of the two edges, carried over to their UV edges
        let (bb, bc, cc) = (edge_b.dot(edge_b), edge_b.dot(edge_c), edge_c.dot(edge_c));
        let (vb, vc) = (vector.dot(edge_b), vector.dot(edge_c));
        let determinant = bb * cc - bc * bc;
        let (weight_b, weight_c) = ((vb * cc - vc * bc) / determinant, (vc * bb - vb * bc) / determinant);
        (uv_edge_b * weight_b + uv_edge_c * weight_c).normalize()
    }

    #[test]
    fn uv_alignment_shows_the_same_stamp_on_a_mirrored_uv_island() {
        let (mesh, bvh, camera) = ctx_parts();
        let camera = OrbitCamera { yaw: camera.yaw + 0.03, pitch: 0.05, ..camera };
        let mut mirrored = mesh.clone();
        mirrored.uvs.iter_mut().for_each(|uv| uv.x = 1.0 - uv.x);

        // The first stamp of a turned UV-aligned brush, with its tangent and bitangent as the 2D view shows them
        let stamp_on = |mesh: &Mesh| {
            let ctx = PickCtx { mesh, bvh: &bvh, camera: &camera, viewport: Vec2::new(400.0, 400.0) };
            let mut stroke = Stroke::new(&BrushSettings { alignment: Alignment::Uv, angle: 30.0, ..BrushSettings::default() }, mesh);
            let stamp = stroke.add(&ctx, Vec2::splat(200.0), 1.0)[0];
            let triangle = pick(&ctx, Vec2::splat(200.0)).unwrap().tri;
            (texture_direction(mesh, triangle, stamp.tangent), texture_direction(mesh, triangle, stamp.bitangent))
        };

        let (tangent, bitangent) = stamp_on(&mesh);
        let (mirrored_tangent, mirrored_bitangent) = stamp_on(&mirrored);

        // The unmirrored island keeps the stamp's frame: its tangent runs towards growing u
        assert!(tangent.x > 0.0, "{tangent}");

        // Equal up to the smooth normal leaning off the triangle; a mirrored stamp would turn the tangent around
        assert!(tangent.distance(mirrored_tangent) < 1e-2, "{tangent} vs {mirrored_tangent}");
        assert!(bitangent.distance(mirrored_bitangent) < 1e-2, "{bitangent} vs {mirrored_bitangent}");
    }

    /// Two unit planes side by side, the right one with twice the UV per unit (half the texture-size stamp radius), seen from above
    fn uv_density_seam() -> (Mesh, Bvh, OrbitCamera) {
        let mut mesh = primitives::plane(1.0, 1);
        mesh.positions.iter_mut().for_each(|position| position.x -= 0.5);
        let mut right_plane = primitives::plane(1.0, 1);
        right_plane.positions.iter_mut().for_each(|position| position.x += 0.5);
        right_plane.uvs.iter_mut().for_each(|uv| *uv *= 2.0);
        mesh.append(&right_plane);
        let bvh = Bvh::new(&mesh);
        let mut camera = OrbitCamera { yaw: 0.03, pitch: 1.4, ..OrbitCamera::default() };
        camera.frame(Vec3::new(-1.0, 0.0, -0.5), Vec3::new(1.0, 0.0, 0.5));
        (mesh, bvh, camera)
    }

    /// The pixel showing the point at `x` on the seam planes' center line
    fn seam_screen(camera: &OrbitCamera, viewport: Vec2, x: f32) -> Vec2 {
        let ndc = camera.project(Vec3::new(x, 0.0, 0.0), 1.0).unwrap();
        Vec2::new((ndc.x * 0.5 + 0.5) * viewport.x, (0.5 - ndc.y * 0.5) * viewport.y)
    }

    #[test]
    fn texture_size_measures_each_stamp_on_its_own_triangle() {
        let (mesh, bvh, camera) = uv_density_seam();
        let viewport = Vec2::new(400.0, 400.0);
        let ctx = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport };
        let screen = |x: f32| seam_screen(&camera, viewport, x);
        let settings = BrushSettings { size_space: SizeSpace::Texture, size: 0.02, ..BrushSettings::default() };

        // One pointer move across the seam, ending on the right plane
        let mut stroke = Stroke::new(&settings, &mesh);
        stroke.add(&ctx, screen(-0.03), 1.0);
        let stamps = stroke.add(&ctx, screen(0.03), 1.0);
        let (left_stamps, right_stamps): (Vec<&Stamp>, Vec<&Stamp>) = stamps.iter().partition(|stamp| stamp.center.x < 0.0);

        assert!(!left_stamps.is_empty() && !right_stamps.is_empty(), "{} stamps left, {} right of the seam", left_stamps.len(), right_stamps.len());
        assert!(left_stamps.iter().all(|stamp| (stamp.radius - 0.04).abs() < 1e-4), "{left_stamps:?}");
        assert!(right_stamps.iter().all(|stamp| (stamp.radius - 0.02).abs() < 1e-4), "{right_stamps:?}");
    }

    #[test]
    fn texture_size_never_stamps_behind_the_previous_hit_when_the_step_shrinks_at_a_seam() {
        let (mesh, bvh, camera) = uv_density_seam();
        let viewport = Vec2::new(400.0, 400.0);
        let ctx = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport };
        let screen = |x: f32| seam_screen(&camera, viewport, x);
        let settings = BrushSettings { size_space: SizeSpace::Texture, size: 0.02, spacing: 1.0, ..BrushSettings::default() };

        // Steps of 0.08 left and 0.04 right: stop 0.07 after the first stamp, then cross the seam
        let mut stroke = Stroke::new(&settings, &mesh);
        stroke.add(&ctx, screen(-0.1), 1.0);
        assert!(stroke.add(&ctx, screen(-0.03), 1.0).is_empty());
        let previous_hit_x = stroke.last.unwrap().pos.x;
        let stamps = stroke.add(&ctx, screen(0.01), 1.0);

        assert!(!stamps.is_empty());
        assert!(stamps.iter().all(|stamp| stamp.center.x >= previous_hit_x - 1e-5), "previous hit at {previous_hit_x}, stamps {stamps:?}");
    }

    #[test]
    fn texture_spacing_uses_the_local_diameter_on_both_sides_of_a_seam() {
        let (mesh, bvh, camera) = uv_density_seam();
        let viewport = Vec2::splat(400.0);
        let ctx = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport };
        let settings = BrushSettings { size_space: SizeSpace::Texture, size: 0.02, spacing: 0.25, ..BrushSettings::default() };
        let walk = |points: &[f32]| {
            let mut stroke = Stroke::new(&settings, &mesh);
            for &x in points {
                stroke.add(&ctx, seam_screen(&camera, viewport, x), 1.0);
            }
            stroke.stamps
        };

        for points in [[-0.033, -0.024, 0.023, 0.03], [0.063, 0.039, -0.017, -0.03]] {
            let direct = walk(&[points[0], points[3]]);
            let split = walk(&points);
            let direction = (points[3] - points[0]).signum();
            assert_eq!(direct.len(), split.len());
            let centers = |stamps: &[Stamp]| stamps.iter().map(|stamp| stamp.center.x).collect::<Vec<_>>();
            assert!(
                direct.iter().zip(&split).all(|(direct, split)| (direct.center.x - split.center.x).abs() < 2e-5),
                "{points:?}: direct {:?}, split {:?}",
                centers(&direct),
                centers(&split),
            );

            for side in [-1.0, 1.0] {
                let same_side: Vec<_> = direct.iter().filter(|stamp| stamp.center.x * side > 0.0).collect();
                assert!(same_side.len() >= 2, "side {side}: {direct:?}");
                for pair in same_side.windows(2) {
                    let distance = (pair[1].center.x - pair[0].center.x) * direction;
                    let expected = 2.0 * pair[0].radius * settings.spacing;
                    assert!((distance - expected).abs() < 2e-5, "distance {distance} vs {expected} on side {side}");
                }
            }
        }
    }

    #[test]
    fn texture_spacing_shortens_the_first_interval_on_the_smaller_side_of_a_seam() {
        let (mesh, bvh, camera) = uv_density_seam();
        let viewport = Vec2::splat(400.0);
        let ctx = PickCtx { mesh: &mesh, bvh: &bvh, camera: &camera, viewport };
        let settings = BrushSettings { size_space: SizeSpace::Texture, size: 0.02, spacing: 1.0, ..BrushSettings::default() };
        let mut stroke = Stroke::new(&settings, &mesh);
        let left = stroke.add(&ctx, seam_screen(&camera, viewport, -0.005), 1.0)[0];
        let right = stroke.add(&ctx, seam_screen(&camera, viewport, 0.072), 1.0)[0];
        assert!(left.center.x < 0.0 && right.center.x > 0.0);
        let distance = left.center.distance(right.center);
        assert!((distance - (left.radius + right.radius)).abs() < 2e-5, "distance {distance} for {left:?} and {right:?}");
    }

    #[test]
    fn texture_size_on_a_triangle_without_uv_area_takes_the_material_density() {
        let (mut mesh, _, camera) = ctx_parts();
        let triangle = mesh.triangle_count() / 2;
        let corners = mesh.tri(triangle).unwrap();
        let collapsed = mesh.uvs[corners[0]];
        corners.into_iter().for_each(|corner| mesh.uvs[corner] = collapsed);
        let hit =
            SurfaceHit { pos: mesh.positions[corners[0]], nrm: mesh.normals[corners[0]], tri: triangle as u32, uv: collapsed, material: 0, screen: Vec2::ZERO };
        let settings = BrushSettings { size_space: SizeSpace::Texture, ..BrushSettings::default() };
        let object_radius = 100.0;
        assert_eq!(mesh.triangle_uv_density(triangle), None);

        let radius = stamp_radius(&settings, object_radius, &mesh, &camera, &hit, 1.0);

        let material_radius = settings.uv_stamp_radius(1.0) * mesh.uv_density(0).unwrap();
        assert!((radius / material_radius - 1.0).abs() < 1e-4, "{radius} vs {material_radius}");
    }

    #[test]
    fn radial_symmetry_spreads_copies_around_the_axis() {
        let (m, b, c) = ctx_parts();
        let ctx = PickCtx { mesh: &m, bvh: &b, camera: &c, viewport: Vec2::new(400.0, 400.0) };
        let mut st = BrushSettings::default();
        st.symmetry.radial = 4;
        let mut s = Stroke::new(&st, &m);
        let out = s.add(&ctx, Vec2::new(250.0, 180.0), 1.0);
        assert_eq!(out.len(), 4);
        // Same height and distance from the Y axis, a quarter turn apart: they sum to the axis.
        let sum = out.iter().fold(Vec3::ZERO, |a, x| a + x.center);
        assert!(sum.x.abs() < 1e-3 && sum.z.abs() < 1e-3, "{sum}");
        assert!(out.iter().all(|x| (x.center.y - out[0].center.y).abs() < 1e-4 && (x.normal.dot(x.tangent)).abs() < 1e-4));
        // With mirror X as well: each mirror is spread too.
        st.symmetry.x = true;
        let mut s = Stroke::new(&st, &m);
        assert_eq!(s.add(&ctx, Vec2::new(250.0, 180.0), 1.0).len(), 8);
        // Out-of-range settings are clamped.
        st.symmetry = crate::brush::Symmetry { radial: 200, axis: 9, ..st.symmetry };
        let clean = st.sanitized().symmetry;
        assert_eq!((clean.radial, clean.axis), (32, 2));
    }
}
