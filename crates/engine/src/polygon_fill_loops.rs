//! Quad strips for Polygon Fill. Opposite sides carry the strip across each source quad.

use std::collections::{BTreeSet, HashMap, HashSet};

use texturecraft_geom::glam::Vec2;
use texturecraft_geom::{Mesh, TrianglePartition, triangle_partition::CORNER_GRID_STEPS};

use crate::{FillHitTest, FillSelection};

type Edge = (usize, usize);
type PositionKey = [i64; 3];
type Side = (usize, usize);

/// The four edges of each quad, in opposite pairs, and the other face across each edge.
pub(crate) struct QuadLoops {
    edges: Vec<Option<[Edge; 4]>>,
    neighbors: Vec<[Option<Side>; 4]>,
}

impl QuadLoops {
    pub fn new(mesh: &Mesh, polygons: &TrianglePartition) -> Self {
        let mut edges: Vec<Option<[Edge; 4]>> = Vec::with_capacity(polygons.groups.len());
        let mut sides = HashMap::<(PositionKey, PositionKey), Vec<(usize, Option<usize>)>>::new();
        let position = |vertex: usize| mesh.positions.get(vertex).map(|point| (*point * CORNER_GRID_STEPS).round().to_array().map(|step| step as i64));
        for (polygon, triangles) in polygons.groups.iter().enumerate() {
            let boundary = polygon_boundary(mesh, triangles);
            let quad = if triangles.len() == 2 { opposite_pairs(&boundary) } else { None };
            for edge in boundary {
                let (Some(first), Some(second)) = (position(edge.0), position(edge.1)) else { continue };
                if first != second {
                    let side = quad.and_then(|quad| quad.iter().position(|candidate| *candidate == edge));
                    sides.entry((first.min(second), first.max(second))).or_default().push((polygon, side));
                }
            }

            edges.push(quad);
        }

        let mut neighbors = vec![[None; 4]; edges.len()];
        for faces in sides.into_values() {
            if let &[(a, Some(ea)), (b, Some(eb))] = faces.as_slice()
                && a != b
            {
                neighbors[a][ea] = Some((b, eb));
                neighbors[b][eb] = Some((a, ea));
            }
        }

        Self { edges, neighbors }
    }

    /// Fill the strip through the quad under the pointer, or only the interval beside a drag.
    pub fn select(
        &self,
        seed: usize,
        points: &[Option<Vec2>],
        segment: [Vec2; 2],
        selection: FillSelection,
        hit_test: FillHitTest,
        corners: impl Fn(usize) -> Option<[[Vec2; 3]; 2]>,
    ) -> BTreeSet<usize> {
        let [start, end] = segment;
        let Some(edges) = self.edges.get(seed).copied().flatten() else { return BTreeSet::new() };
        let Some(first) = corners(seed) else { return BTreeSet::new() };
        let screen_edge = |(first, second): Edge| Some([points.get(first).copied().flatten()?, points.get(second).copied().flatten()?]);
        let Some(screen_edges) = edges.into_iter().map(screen_edge).collect::<Option<Vec<_>>>() else { return BTreeSet::new() };
        let direction = (end - start).normalize_or_zero();
        let mut selected = BTreeSet::new();

        if selection == FillSelection::WholeLoop {
            if direction != Vec2::ZERO && !hit_test.selects(&first, start.min(end), start.max(end)) {
                return selected;
            }

            let Some(side) = (0..4).min_by(|&a, &b| edge_distance(screen_edges[a], start).total_cmp(&edge_distance(screen_edges[b], start))) else {
                return selected;
            };
            let mut seen = HashSet::from([seed]);
            selected.insert(seed);
            for side in [side, side ^ 1] {
                self.walk(seed, side, &mut seen, |polygon| {
                    selected.insert(polygon);
                    true
                });
            }
        } else if direction != Vec2::ZERO {
            let midpoint = |side: usize| (screen_edges[side][0] + screen_edges[side][1]) * 0.5;
            let side = (0..4).max_by(|&a, &b| {
                (midpoint(a) - midpoint(a ^ 1))
                    .normalize_or_zero()
                    .dot(direction)
                    .total_cmp(&(midpoint(b) - midpoint(b ^ 1)).normalize_or_zero().dot(direction))
            });
            let Some(side) = side else { return selected };
            let span = (end - start).dot(direction);
            // The projection defines the interval beside the drag while the quad graph supplies its width.
            let along_drag = |point: Vec2| (point - start).dot(direction);
            let intersects = |points: &[[Vec2; 3]; 2]| {
                let (low, high) = points
                    .iter()
                    .flatten()
                    .map(|point| along_drag(*point))
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), point| (point.min(low), point.max(high)));
                low <= span && high >= 0.0
            };
            let mut add = |polygon, quad: [[Vec2; 3]; 2]| {
                let selected_by_hit = match hit_test {
                    FillHitTest::Intersection => true,
                    FillHitTest::ContainedCenter => crate::fill_hit_test::center(&quad).is_some_and(|center| (0.0..=span).contains(&along_drag(center))),
                };
                if selected_by_hit {
                    selected.insert(polygon);
                }
            };
            add(seed, first);
            self.walk(seed, side, &mut HashSet::from([seed]), |polygon| {
                let Some(quad) = corners(polygon) else { return false };
                if !intersects(&quad) {
                    return false;
                }

                add(polygon, quad);
                true
            });
        }

        selected
    }

    fn walk(&self, seed: usize, side: usize, seen: &mut HashSet<usize>, mut visit: impl FnMut(usize) -> bool) {
        let mut cursor = (seed, side);
        while let Some((next, entry)) = self.neighbors[cursor.0][cursor.1] {
            if !seen.insert(next) || !visit(next) {
                break;
            }

            cursor = (next, entry ^ 1);
        }
    }
}

fn polygon_boundary(mesh: &Mesh, triangles: &[u32]) -> Vec<Edge> {
    triangles
        .iter()
        .flat_map(|&triangle| {
            let triangle = triangle as usize;
            let diagonals = mesh.diagonals.get(triangle).copied().unwrap_or_default();
            mesh.tri(triangle).into_iter().flat_map(move |vertices| {
                (0..3).filter(move |&side| diagonals >> side & 1 == 0).map(move |side| {
                    let (a, b) = (vertices[side], vertices[(side + 1) % 3]);
                    (a.min(b), a.max(b))
                })
            })
        })
        .collect()
}

fn opposite_pairs(boundary: &[Edge]) -> Option<[Edge; 4]> {
    let [first, second, third, fourth] = *boundary else { return None };
    let rest = [second, third, fourth];
    let opposite = |(a, b): Edge| a != first.0 && a != first.1 && b != first.0 && b != first.1;
    let other = rest.into_iter().find(|edge| opposite(*edge))?;
    let mut rest = rest.into_iter().filter(|&edge| edge != other);
    Some([first, other, rest.next()?, rest.next()?])
}

fn edge_distance([first, second]: [Vec2; 2], point: Vec2) -> f32 {
    let edge = second - first;
    let weight = (point - first).dot(edge) / edge.length_squared().max(f32::EPSILON);
    point.distance_squared(first + edge * weight.clamp(0.0, 1.0))
}
