//! Where a mirror plane cuts the mesh, held by the session so no panel recomputes it per frame.

use texturecraft_geom::Mesh;
use texturecraft_geom::glam::Vec3;

/// Each visible triangle's crossing with the plane `p[axis] = position`
pub(crate) fn cut_lines(mesh: &Mesh, axis: usize, position: f32, visible: Option<&[bool]>) -> Vec<[Vec3; 2]> {
    let mut segments = Vec::new();
    for triangle in 0..mesh.triangle_count() {
        if visible.and_then(|mask| mask.get(triangle)) == Some(&false) {
            continue;
        }

        let Some([first, second, third]) = mesh.tri(triangle) else { continue };
        let (Some(&first), Some(&second), Some(&third)) = (mesh.positions.get(first), mesh.positions.get(second), mesh.positions.get(third)) else {
            continue;
        };

        let corners = [first, second, third];

        // Each edge whose ends lie on opposite sides crosses the plane once
        let side = |corner: usize| corners[corner][axis] - position;
        let mut crossings = [Vec3::ZERO; 2];
        let mut count = 0;
        for (start, end) in [(0, 1), (1, 2), (2, 0)] {
            if (side(start) < 0.0) != (side(end) < 0.0) && count < crossings.len() {
                crossings[count] = corners[start].lerp(corners[end], side(start) / (side(start) - side(end)));
                count += 1;
            }
        }
        if count == crossings.len() {
            segments.push(crossings);
        }
    }
    segments
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use crate::{Session, ToolSettings, execute};

    fn sphere_session() -> Session {
        Session::new_project("cuts", texturecraft_geom::primitives::sphere(1.0, 24, 12), "builtin:sphere", None, 128).unwrap()
    }

    fn plane(session: &Session, axis: usize) -> f32 {
        let (lo, hi) = session.mesh.bounds();
        (lo[axis] + hi[axis]) * 0.5 + session.tool.brush.symmetry.offset[axis]
    }

    fn on_plane(session: &Session, axis: usize) -> bool {
        let cuts = session.symmetry_cut_lines(axis);
        let at = plane(session, axis);
        !cuts.is_empty() && cuts.iter().flatten().all(|point| (point[axis] - at).abs() < 1e-3)
    }

    #[test]
    fn visibility_and_history_clip_the_cut_without_moving_the_plane() {
        let mut floor = texturecraft_geom::primitives::plane(2.0, 1);
        let mut shelf = floor.clone();
        shelf.materials[0] = "Shelf".into();
        for point in &mut shelf.positions {
            point.x += 0.5;
            point.y += 1.0;
        }
        floor.append(&shelf);
        let mut session = Session::new_project("cuts", floor, "builtin:test", None, 128).unwrap();
        execute(&mut session, "tool.brush", &json!({"symmetryX": true, "symmetryOffset": [0.25, 0.0, 0.0]})).unwrap();
        let both = session.symmetry_cut_lines(0);
        assert!(on_plane(&session, 0));

        // Visibility itself is not a history step, but an earlier edit restores a snapshot with both sets visible
        execute(&mut session, "textureSet.rename", &json!({"ts": 1, "name": "Top"})).unwrap();
        assert!(Arc::ptr_eq(&both, &session.symmetry_cut_lines(0)));
        execute(&mut session, "textureSet.visible", &json!({"ts": 1, "visible": false})).unwrap();
        let bottom = session.symmetry_cut_lines(0);
        assert!(on_plane(&session, 0));
        assert!(bottom.len() < both.len() && bottom.iter().flatten().all(|point| point.y == 0.0));

        session.undo().unwrap();
        assert_eq!(session.symmetry_cut_lines(0), both);
        session.redo().unwrap();
        assert_eq!(session.symmetry_cut_lines(0), bottom);

        execute(&mut session, "textureSet.visibility", &json!({"mode": "invert"})).unwrap();
        let top = session.symmetry_cut_lines(0);
        assert!(on_plane(&session, 0));
        assert!(top.iter().flatten().all(|point| point.y == 1.0));
        assert_eq!(top.len() + bottom.len(), both.len());

        execute(&mut session, "textureSet.visibility", &json!({"mode": "hideAll"})).unwrap();
        assert!(session.symmetry_cut_lines(0).is_empty());
        execute(&mut session, "textureSet.visibility", &json!({"mode": "showAll"})).unwrap();
        assert_eq!(session.symmetry_cut_lines(0), both);
    }

    #[test]
    fn the_last_texture_set_for_a_material_controls_its_cut() {
        let mut session = sphere_session();
        let mut duplicate = session.doc.project.texture_sets[0].clone();
        duplicate.stack.clear();
        session.doc.project.texture_sets.push(duplicate);
        execute(&mut session, "tool.brush", &json!({"symmetryX": true})).unwrap();

        execute(&mut session, "textureSet.visibility", &json!({"mode": "solo", "ts": 0})).unwrap();
        assert!(session.symmetry_cut_lines(0).is_empty());
        execute(&mut session, "textureSet.visibility", &json!({"mode": "solo", "ts": 1})).unwrap();
        assert!(on_plane(&session, 0));
    }

    #[test]
    fn the_mirror_cut_follows_the_offset_and_a_new_mesh() {
        let mut session = sphere_session();
        assert!(session.symmetry_cut_lines(0).is_empty(), "no mirror is on in a new session, so nothing is cut");
        execute(&mut session, "tool.brush", &json!({"symmetryX": true})).unwrap();
        assert!(on_plane(&session, 0));

        // An axis whose mirror is off is not cut
        execute(&mut session, "tool.brush", &json!({"symmetryZ": true})).unwrap();
        assert!(on_plane(&session, 2));
        execute(&mut session, "tool.brush", &json!({"symmetryZ": false})).unwrap();
        assert!(session.symmetry_cut_lines(2).is_empty());

        execute(&mut session, "tool.brush", &json!({"symmetryOffset": [0.3, 0.0, 0.0]})).unwrap();
        assert!(on_plane(&session, 0), "the cut moved with the plane");

        // A command that leaves the offset alone keeps the same cut
        let before = session.symmetry_cut_lines(0);
        execute(&mut session, "tool.brush", &json!({"hardness": 20})).unwrap();
        assert!(Arc::ptr_eq(&before, &session.symmetry_cut_lines(0)), "no recompute");

        execute(&mut session, "tool.brush", &json!({"symmetryOffset": [50.0, 0.0, 0.0]})).unwrap();
        assert!(session.symmetry_cut_lines(0).is_empty(), "a plane past the mesh cuts nothing");

        // Another project opening with the carried offset
        execute(&mut session, "tool.brush", &json!({"symmetryOffset": [0.25, 0.0, 0.0]})).unwrap();
        let carried = ToolSettings::of(&session.tool).brush.symmetry.offset;
        session.switch_to(sphere_session());
        assert_eq!(session.tool.brush.symmetry.offset, carried);
        assert!(on_plane(&session, 0), "the new project's cut lies on the carried plane");
    }
}
