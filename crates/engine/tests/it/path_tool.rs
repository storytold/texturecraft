//! The Path tool (stroked and filled paths, 3D and 2D) and brush symmetry, driven through commands.

use serde_json::{Value, json};
use texturecraft_engine::core::Channel;
use texturecraft_engine::geom::glam::{Vec2, Vec3, Vec4};
use texturecraft_engine::geom::{Mesh, primitives};
use texturecraft_engine::{Session, execute};

use crate::red_paint::{RES, red_at, red_session, red_uv};

fn session(mesh: Mesh) -> Session {
    let mut s = red_session(mesh);
    execute(&mut s, "tool.brush", &json!({"size": 6, "hardness": 90})).unwrap();
    s
}

#[test]
fn path_stroke_paints_along_the_curve() {
    let mut s = session(primitives::sphere(1.0, 48, 24));
    let r = execute(&mut s, "tool.path", &json!({"points": [[140, 210], [200, 180], [260, 210]]})).unwrap();
    assert_eq!(r["points"], 3);
    assert_eq!(s.tool.tool, texturecraft_engine::Tool::Path);
    assert!(red_at(&s, 200.0, 180.0), "the path is previewed before it is applied");
    let r = execute(&mut s, "tool.path", &json!({"commit": true})).unwrap();
    assert!(r["committed"]["stamps"].as_u64().unwrap() > 10, "{r}");
    assert_eq!(r["points"], 0, "commit clears the path");
    for (x, y) in [(140.0, 210.0), (200.0, 180.0), (260.0, 210.0), (170.0, 191.0)] {
        assert!(red_at(&s, x, y), "on the curve at {x},{y}");
    }
    assert!(!red_at(&s, 200.0, 240.0), "below the curve");
    assert!(!red_at(&s, 200.0, 130.0), "above the curve");
    // One undo step
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    s.update();
    assert!(!red_at(&s, 200.0, 180.0));
    // Errors: no points, points off the mesh
    assert!(execute(&mut s, "tool.path", &json!({"commit": true})).is_err());
    assert!(execute(&mut s, "tool.path", &json!({"points": [[2, 2]]})).is_err());
}

#[test]
fn uv_path_strokes_in_texture_space() {
    let mut s = session(primitives::sphere(1.0, 48, 24));
    execute(&mut s, "tool.path", &json!({"uvPoints": [[0.2, 0.5], [0.5, 0.45], [0.8, 0.5]], "commit": true})).unwrap();
    assert!(red_uv(&s, 0.5, 0.45) && red_uv(&s, 0.2, 0.5) && red_uv(&s, 0.8, 0.5));
    assert!(!red_uv(&s, 0.5, 0.6));
}

#[test]
fn closed_filled_path_fills_the_inside_only() {
    let mut s = session(primitives::sphere(1.0, 48, 24));
    let square = json!([[160, 160], [240, 160], [240, 240], [160, 240]]);
    execute(&mut s, "tool.path", &json!({"points": square, "closed": true, "fill": true, "commit": true})).unwrap();
    for (x, y) in [(200.0, 200.0), (170.0, 170.0), (230.0, 230.0)] {
        assert!(red_at(&s, x, y), "inside at {x},{y}");
    }
    for (x, y) in [(200.0, 125.0), (275.0, 200.0), (125.0, 200.0), (200.0, 275.0)] {
        assert!(!red_at(&s, x, y), "outside at {x},{y}");
    }
    // The far side of the sphere, hidden from the camera, stays clean.
    s.camera.yaw = std::f32::consts::PI;
    assert!(!red_at(&s, 200.0, 200.0), "hidden back side");

    // A 2D lasso fills the UV region.
    let mut s = session(primitives::sphere(1.0, 48, 24));
    execute(&mut s, "tool.path", &json!({"uvPoints": [[0.3, 0.3], [0.7, 0.3], [0.7, 0.7], [0.3, 0.7]], "closed": true, "fill": true, "commit": true})).unwrap();
    assert!(red_uv(&s, 0.5, 0.5) && red_uv(&s, 0.35, 0.65));
    assert!(!red_uv(&s, 0.2, 0.5) && !red_uv(&s, 0.5, 0.85));
    // Options persist between paths; a filled path needs three points.
    assert!(execute(&mut s, "tool.path", &json!({"uvPoints": [[0.1, 0.1], [0.2, 0.2]], "closed": false, "commit": true})).is_ok());
    assert!(execute(&mut s, "tool.path", &json!({"uvPoints": [[0.1, 0.1], [0.2, 0.2]], "closed": true, "fill": true, "commit": true})).is_err());
}

#[test]
fn closed_filled_path_is_symmetrized() {
    let mut s = session(primitives::sphere(1.0, 48, 24));
    execute(&mut s, "tool.brush", &json!({"symmetryX": true})).unwrap();

    let square = json!([[230, 160], [270, 160], [270, 240], [230, 240]]);
    execute(&mut s, "tool.path", &json!({"points": square, "closed": true, "fill": true, "commit": true})).unwrap();

    assert!(red_at(&s, 250.0, 200.0), "the drawn side");
    assert!(red_at(&s, 150.0, 200.0), "the mirrored side");
    assert!(!red_at(&s, 200.0, 200.0), "between the two");
}

#[test]
fn closed_filled_path_copies_from_visible_source_to_backfacing_destination() {
    let mut mesh = wall();
    for (position, normal) in mesh.positions.iter().zip(&mut mesh.normals) {
        *normal = if position.x < 0.0 { Vec3::NEG_Z } else { Vec3::Z };
    }

    let mut s = session(mesh.clone());
    execute(&mut s, "tool.brush", &json!({"symmetryX": true})).unwrap();

    let square = json!([[230, 170], [270, 170], [270, 230], [230, 230]]);
    execute(&mut s, "tool.path", &json!({"points": square, "closed": true, "fill": true, "commit": true})).unwrap();

    assert!(red_at(&s, 250.0, 200.0), "visible source");
    assert!(red_at(&s, 150.0, 200.0), "backfacing symmetry copy");
    assert!(!red_at(&s, 200.0, 200.0), "outside the lasso and its copy");

    let mut s = session(mesh);
    execute(&mut s, "tool.brush", &json!({"symmetryX": true})).unwrap();

    let square = json!([[130, 170], [170, 170], [170, 230], [130, 230]]);
    execute(&mut s, "tool.path", &json!({"points": square, "closed": true, "fill": true, "commit": true})).unwrap();

    assert!(!red_at(&s, 150.0, 200.0), "backfacing source");
    assert!(!red_at(&s, 250.0, 200.0), "no copy from a hidden source");
}

/// A 2×2 wall facing the camera (+Z): v grows downward (world −Y).
fn wall() -> Mesh {
    let mut m = primitives::plane(2.0, 8);
    for p in &mut m.positions {
        *p = Vec3::new(p.x, -p.z, 0.0);
    }
    m.normals.iter_mut().for_each(|n| *n = Vec3::Z);
    m.tangents.iter_mut().for_each(|t| *t = Vec4::new(1.0, 0.0, 0.0, 1.0));
    m
}

#[test]
fn radial_symmetry_paints_copies_around_the_axis() {
    let mut s = session(primitives::sphere(1.0, 48, 24));
    assert!(execute(&mut s, "tool.brush", &json!({"symmetryRadial": 2, "symmetryAxis": "w"})).is_err());
    let r = execute(&mut s, "tool.brush", &json!({"symmetryRadial": 2, "symmetryAxis": "y"})).unwrap();
    assert_eq!(r["radialSymmetry"], json!({"copies": 2, "axis": "y"}));
    execute(&mut s, "tool.stroke", &json!({"points": [[200, 200]]})).unwrap();
    s.update();
    assert!(red_at(&s, 200.0, 200.0));
    // Half a turn around Y: the copy faces the other way.
    s.camera.yaw = std::f32::consts::PI;
    assert!(red_at(&s, 200.0, 200.0), "the radial copy on the back");
}

/// The selected layer's content path sublayers: (effect id, stored paths).
fn path_sublayers(s: &Session) -> Vec<(u64, usize)> {
    let l = s.doc.project.layer(s.selected_layer().unwrap()).unwrap();
    l.content_effects.iter().filter_map(|e| s.paths(e.id).map(|p| (e.id.0, p.len()))).collect()
}

#[test]
fn committed_paths_stay_editable_in_a_path_sublayer() {
    let mut s = session(primitives::sphere(1.0, 48, 24));
    let r = execute(&mut s, "tool.path", &json!({"points": [[140, 210], [200, 180], [260, 210]], "commit": true})).unwrap();
    let eid = r["committed"]["effect"].as_u64().unwrap();
    assert_eq!(r["committed"]["index"], 0);
    assert_eq!(path_sublayers(&s), vec![(eid, 1)]);
    // The next path goes into the same (selected) sublayer.
    let r = execute(&mut s, "tool.path", &json!({"uvPoints": [[0.2, 0.9], [0.8, 0.9]], "commit": true})).unwrap();
    assert_eq!((r["committed"]["effect"].as_u64(), r["committed"]["index"].as_u64()), (Some(eid), Some(1)));
    assert_eq!(path_sublayers(&s), vec![(eid, 2)]);
    assert!(red_at(&s, 200.0, 180.0) && red_uv(&s, 0.5, 0.9));
    let inspect = execute(&mut s, "project.inspect", &Value::Null).unwrap().to_string();
    assert!(inspect.contains("\"paths\""), "inspect lists the paths");
    // Paths are saved with the project; editing a loaded path repaints only once it changes.
    let saved = serde_json::to_string(&s.doc.project).unwrap();
    s.doc.project = serde_json::from_str(&saved).unwrap();
    assert_eq!(path_sublayers(&s), vec![(eid, 2)]);
    execute(&mut s, "path.edit", &json!({"effect": eid, "index": 0})).unwrap();
    assert!(!s.path_live().unwrap(), "a loaded path matches its settings");
    execute(&mut s, "tool.path", &json!({"clear": true})).unwrap();

    // Manual strokes can't paint over a path sublayer.
    let err = execute(&mut s, "tool.stroke", &json!({"points": [[200, 240]]})).unwrap_err().to_string();
    assert!(err.contains("path sublayer"), "{err}");

    // Edit the first path: moving its points repaints it live, the other path stays.
    let undo_before = s.history_labels().len();
    let r = execute(&mut s, "path.edit", &json!({"effect": eid, "index": 0})).unwrap();
    assert_eq!(r["points"], 3);
    let r = execute(&mut s, "tool.path", &json!({"points": [[140, 250], [200, 230], [260, 250]]})).unwrap();
    assert_eq!(r["editing"]["index"], 0, "{r}");
    assert!(red_at(&s, 200.0, 230.0), "the edited curve shows at once");
    assert!(!red_at(&s, 200.0, 180.0), "the old curve is gone");
    assert!(red_uv(&s, 0.5, 0.9), "the other path is kept");
    // Brush changes repaint too, merged into the same undo step.
    execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [0.0, 0.0, 1.0]})).unwrap();
    execute(&mut s, "tool.path", &json!({})).unwrap();
    assert!(!red_at(&s, 200.0, 230.0), "repainted with the new color");
    assert_eq!(s.history_labels().len(), undo_before + 1);
    execute(&mut s, "tool.path", &json!({"commit": true})).unwrap();
    assert_eq!(s.history_labels().len(), undo_before + 1, "one step for the whole edit");
    assert!(s.tool.path.editing.is_none() && s.tool.path.points.is_empty());
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    s.update();
    assert!(red_at(&s, 200.0, 180.0) && !red_at(&s, 200.0, 230.0), "undo restores the original path");

    // Remove a path: its paint goes, the sublayer keeps the rest.
    execute(&mut s, "path.remove", &json!({"effect": eid, "index": 0})).unwrap();
    assert_eq!(path_sublayers(&s), vec![(eid, 1)]);
    assert!(!red_at(&s, 200.0, 180.0) && red_uv(&s, 0.5, 0.9));
    assert!(execute(&mut s, "path.edit", &json!({"effect": eid, "index": 5})).is_err());
    assert!(execute(&mut s, "path.remove", &json!({"effect": 999999, "index": 0})).is_err());
}

#[test]
fn undo_while_editing_a_path_stops_the_edit() {
    let mut s = session(primitives::sphere(1.0, 48, 24));
    let r = execute(&mut s, "tool.path", &json!({"points": [[140, 210], [200, 180], [260, 210]], "commit": true})).unwrap();
    let eid = r["committed"]["effect"].as_u64().unwrap();
    execute(&mut s, "path.edit", &json!({"effect": eid, "index": 0})).unwrap();
    execute(&mut s, "tool.path", &json!({"points": [[140, 250], [200, 230], [260, 250]]})).unwrap();
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    assert!(s.tool.path.editing.is_none());
    assert!(!s.path_live().unwrap(), "nothing repaints over the undone state");
    s.update();
    assert!(red_at(&s, 200.0, 180.0));
}

#[test]
fn each_path_and_each_edit_of_one_is_its_own_undo_step() {
    let mut s = session(primitives::sphere(1.0, 48, 24));
    let steps = |s: &Session| s.history_labels().len();
    let start = steps(&s);
    let r = execute(&mut s, "tool.path", &json!({"points": [[140, 210], [200, 180], [260, 210]], "commit": true})).unwrap();
    let eid = r["committed"]["effect"].as_u64().unwrap();
    execute(&mut s, "tool.path", &json!({"uvPoints": [[0.2, 0.9], [0.8, 0.9]], "commit": true})).unwrap();
    assert_eq!(steps(&s), start + 2, "two paths, two steps");
    for y in [250, 230] {
        execute(&mut s, "path.edit", &json!({"effect": eid, "index": 0})).unwrap();
        execute(&mut s, "tool.path", &json!({"points": [[140, y], [200, y - 20], [260, y]]})).unwrap();
        execute(&mut s, "tool.path", &json!({"commit": true})).unwrap();
    }
    assert_eq!(steps(&s), start + 4, "a second edit of the same path doesn't join the first");
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    s.update();
    assert!(red_at(&s, 200.0, 230.0), "undo brings back the first edit");
}

/// The pixels of every path sublayer of the selected layer, comparable
fn path_pixels(s: &Session) -> Vec<String> {
    let ids: Vec<u64> = path_sublayers(s).into_iter().map(|(id, _)| id).collect();
    let mut v: Vec<String> = s.doc.pixels.layers.iter().filter(|((id, _), _)| ids.contains(&id.0)).map(|(k, img)| format!("{k:?}{img:?}")).collect();
    v.sort();
    v
}

#[test]
fn placing_points_previews_the_path_with_no_undo_step_until_it_is_applied() {
    let points = json!([[140, 210], [200, 180], [260, 210]]);
    let mut direct = session(primitives::sphere(1.0, 48, 24));
    execute(&mut direct, "tool.path", &json!({"points": points, "commit": true})).unwrap();

    let mut s = session(primitives::sphere(1.0, 48, 24));
    let start = s.history_labels();
    execute(&mut s, "tool.path", &json!({"points": [[140, 280], [260, 280]]})).unwrap();
    assert!(red_at(&s, 200.0, 280.0));
    execute(&mut s, "tool.path", &json!({"points": points})).unwrap();
    assert!(red_at(&s, 200.0, 180.0) && !red_at(&s, 200.0, 280.0), "the preview follows the points");
    assert_eq!(s.history_labels(), start, "no undo step while placing");
    execute(&mut s, "tool.path", &json!({"commit": true})).unwrap();
    assert_eq!(s.history_labels().len(), start.len() + 1, "applying is one undo step");
    assert_eq!(s.undo_label(), Some("Path"));
    assert_eq!(path_pixels(&s), path_pixels(&direct), "the same pixels as applying without a preview");

    // Cancelling removes the preview
    execute(&mut s, "tool.path", &json!({"points": [[140, 260], [200, 250], [260, 260]]})).unwrap();
    assert!(red_at(&s, 200.0, 250.0));
    execute(&mut s, "tool.path", &json!({"clear": true})).unwrap();
    s.update();
    assert!(!red_at(&s, 200.0, 250.0) && red_at(&s, 200.0, 180.0));
    assert_eq!(s.history_labels().len(), start.len() + 1);
}

#[test]
fn undo_while_placing_removes_the_preview_only() {
    let mut s = session(primitives::sphere(1.0, 48, 24));
    execute(&mut s, "tool.path", &json!({"points": [[140, 210], [200, 180], [260, 210]], "commit": true})).unwrap();
    let steps = s.history_labels().len();
    execute(&mut s, "tool.path", &json!({"points": [[140, 260], [200, 250], [260, 260]]})).unwrap();
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    s.update();
    assert!(!red_at(&s, 200.0, 250.0), "the preview is gone");
    assert!(red_at(&s, 200.0, 180.0), "the applied path stays");
    assert_eq!(s.history_labels().len(), steps);
    assert!(s.tool.path.points.is_empty() && s.tool.path.editing.is_none());
}

#[test]
fn another_change_while_placing_makes_the_path_its_own_step_first() {
    let mut s = session(primitives::sphere(1.0, 48, 24));
    let steps = s.history_labels().len();
    execute(&mut s, "tool.path", &json!({"points": [[140, 210], [200, 180], [260, 210]]})).unwrap();
    execute(&mut s, "layer.add.paint", &Value::Null).unwrap();
    let labels = s.history_labels();
    assert_eq!(labels.len(), steps + 2);
    assert_eq!(labels.get(steps).map(String::as_str), Some("Path"));
    // Undoing the other change keeps the path; undoing again removes it
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    s.update();
    assert!(red_at(&s, 200.0, 180.0));
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    s.update();
    assert!(!red_at(&s, 200.0, 180.0));
}

#[test]
fn editing_another_path_while_placing_applies_the_new_one() {
    let mut s = session(primitives::sphere(1.0, 48, 24));
    let r = execute(&mut s, "tool.path", &json!({"points": [[140, 210], [200, 180], [260, 210]], "commit": true})).unwrap();
    let eid = r["committed"]["effect"].as_u64().unwrap();
    execute(&mut s, "tool.path", &json!({"points": [[140, 260], [200, 250], [260, 260]]})).unwrap();
    execute(&mut s, "path.edit", &json!({"effect": eid, "index": 0})).unwrap();
    assert_eq!(path_sublayers(&s), vec![(eid, 2)], "the new path was applied");
    assert_eq!(s.undo_label(), Some("Path"));
    assert_eq!(s.tool.path.editing, Some((texturecraft_engine::core::LayerId(eid), 0)));
}

#[test]
fn the_next_path_starts_open_after_a_closed_one() {
    let mut s = session(primitives::sphere(1.0, 48, 24));
    execute(&mut s, "tool.path", &json!({"points": [[140, 210], [200, 180], [260, 210]], "closed": true, "commit": true})).unwrap();
    assert!(!s.tool.path.closed, "applying a closed path leaves the tool open for the next one");
    execute(&mut s, "tool.path", &json!({"points": [[140, 260], [200, 250], [260, 260]], "closed": true})).unwrap();
    execute(&mut s, "tool.path", &json!({"clear": true})).unwrap();
    assert!(!s.tool.path.closed, "cancelling does too");
}

/// A short path's repaint marks under 1/N of a 1024-texel set's 256 tiles
const SHORT_PATH_TILE_SHARE_DIVISOR: usize = 4;

/// Move the middle point of the Path tool's curve down to viewport row `y` and repaint, returning the (dirty, all) tile counts
fn move_middle_point(s: &mut Session, y: f32) -> (usize, usize) {
    s.tool.path.points[1] = s.pick(Vec2::new(200.0, y), s.viewport).unwrap().pos;
    assert!(s.path_live().unwrap());
    (s.caches[0].dirty.len(), s.caches[0].covered_tiles.len())
}

#[test]
fn moving_a_point_recomposites_only_the_paths_tiles() {
    // 1024 texels: 256 tiles, so a short path covers few of them
    let mut s = Session::new_project("t", primitives::sphere(1.0, 48, 24), "builtin:test", None, 1024).unwrap();
    s.viewport = Vec2::new(400.0, 400.0);
    (s.camera.yaw, s.camera.pitch) = (0.0, 0.0);
    execute(&mut s, "tool.brush", &json!({"size": 6})).unwrap();
    execute(&mut s, "tool.path", &json!({"points": [[140, 210], [200, 180], [260, 210]]})).unwrap();
    s.update();

    let (dirty, all) = move_middle_point(&mut s, 190.0);
    assert!(dirty > 0 && dirty * SHORT_PATH_TILE_SHARE_DIVISOR < all, "a new path: {dirty} of {all} tiles to recomposite");
    s.update();

    let r = execute(&mut s, "tool.path", &json!({"commit": true})).unwrap();
    execute(&mut s, "path.edit", &json!({"effect": r["committed"]["effect"], "index": 0})).unwrap();
    s.update();
    // Another row than the applied one, so the edit changes the path
    let (dirty, all) = move_middle_point(&mut s, 200.0);
    assert!(dirty > 0 && dirty * SHORT_PATH_TILE_SHARE_DIVISOR < all, "an applied path being edited: {dirty} of {all} tiles to recomposite");
}

#[test]
fn moving_a_mask_path_refreshes_the_blur_outside_its_old_tile() {
    let mut s = session(primitives::plane(1.0, 1));
    let layer = execute(&mut s, "layer.add.fill", &json!({"color": [1.0, 1.0, 1.0]})).unwrap()["layer"].clone();
    execute(&mut s, "mask.add.black", &json!({})).unwrap();
    execute(&mut s, "layer.select", &json!({"layer": layer, "target": "mask"})).unwrap();
    execute(&mut s, "tool.brush", &json!({"size": 2.0, "hardness": 100})).unwrap();
    execute(&mut s, "tool.material", &json!({"maskValue": 1.0})).unwrap();
    let clear = s.caches[0].composite.value(Channel::BaseColor, 64, 38);
    let u = 60.5 / RES;
    let original = json!([[u, 32.5 / RES], [u, 44.5 / RES]]);
    let result = execute(&mut s, "tool.path", &json!({"uvPoints": original, "commit": true})).unwrap();
    let effect = result["committed"]["effect"].clone();
    execute(&mut s, "effect.add.filter", &json!({"target": "mask", "filter": "blur", "radius": 32})).unwrap();
    s.update();
    assert_ne!(s.caches[0].composite.value(Channel::BaseColor, 64, 38), clear, "blur crosses the boundary");

    execute(&mut s, "path.edit", &json!({"effect": effect, "index": 0})).unwrap();
    execute(&mut s, "tool.path", &json!({"uvPoints": [[0.8, 0.8], [0.85, 0.8]]})).unwrap();
    assert_eq!(s.caches[0].composite.value(Channel::BaseColor, 64, 38), clear, "the halo at the old location clears");
}

#[test]
fn another_change_ends_the_point_undo_of_an_edited_path() {
    let mut s = session(primitives::sphere(1.0, 48, 24));
    let r = execute(&mut s, "tool.path", &json!({"points": [[140, 210], [200, 180], [260, 210]], "commit": true})).unwrap();
    let eid = texturecraft_engine::core::LayerId(r["committed"]["effect"].as_u64().unwrap());
    execute(&mut s, "path.edit", &json!({"effect": eid.0, "index": 0})).unwrap();
    s.path_checkpoint();
    s.tool.path.points[1] = s.pick(Vec2::new(200.0, 230.0), s.viewport).unwrap().pos;
    assert!(s.path_live().unwrap());
    let moved: Vec<[f32; 3]> = s.tool.path.points.iter().map(|p| p.to_array()).collect();
    let layers = s.doc.project.layers.len();

    execute(&mut s, "layer.add.paint", &Value::Null).unwrap();
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    assert_eq!(s.doc.project.layers.len(), layers, "undo removes the new layer");
    assert_eq!(s.paths(eid).unwrap()[0].points, moved, "the path keeps its moved point");
}

#[test]
fn placing_a_path_ends_redo() {
    let mut s = session(primitives::sphere(1.0, 48, 24));
    execute(&mut s, "tool.path", &json!({"points": [[140, 210], [200, 180], [260, 210]], "commit": true})).unwrap();
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    assert!(s.can_redo());
    execute(&mut s, "tool.path", &json!({"points": [[140, 260], [200, 250], [260, 260]]})).unwrap();
    assert!(!s.can_redo(), "redo would throw the path being placed away");
}

#[test]
fn switching_texture_sets_applies_the_path_being_placed() {
    let mut s = texturecraft_engine::sample_session(256, 64).unwrap();
    execute(&mut s, "layer.add.paint", &Value::Null).unwrap();
    let steps = s.history_labels().len();
    execute(&mut s, "tool.path", &json!({"uvPoints": [[0.2, 0.5], [0.5, 0.45], [0.8, 0.5]]})).unwrap();

    execute(&mut s, "textureSet.select", &json!({"ts": 1})).unwrap();
    assert_eq!(s.history_labels().len(), steps + 1);
    assert_eq!(s.undo_label(), Some("Path"));
    assert!(s.tool.path.points.is_empty() && s.tool.path.editing.is_none(), "the path no longer paints into the other set");
}

#[test]
fn applying_after_orbit_preserves_preview_pixels_and_storage() {
    let mut session = session(primitives::sphere(1.0, 48, 24));
    execute(&mut session, "tool.path", &json!({"points": [[140, 210], [200, 180], [260, 210]]})).unwrap();
    let preview = session.doc.clone();
    let steps = session.history_labels().len();
    session.camera.yaw += 0.6;
    session.viewport = Vec2::new(600.0, 400.0);
    assert!(!session.path_live().unwrap());

    execute(&mut session, "tool.path", &json!({"commit": true})).unwrap();

    assert_eq!(session.doc.project, preview.project, "apply must keep the preview's camera and viewport");
    assert_eq!(session.doc.pixels.layers, preview.pixels.layers, "apply must keep the preview pixels");
    for (key, image) in &preview.pixels.layers {
        for (x, y) in image.allocated() {
            assert!(std::sync::Arc::ptr_eq(image.tile_handle(x, y).unwrap(), session.doc.pixels.layers[key].tile_handle(x, y).unwrap()));
        }
    }
    assert_eq!(session.history_labels().len(), steps + 1);
}

#[test]
fn applying_an_unchanged_stored_path_after_orbit_adds_no_history() {
    let mut session = session(primitives::sphere(1.0, 48, 24));
    let report = execute(&mut session, "tool.path", &json!({"points": [[140, 210], [200, 180], [260, 210]], "commit": true})).unwrap();
    execute(&mut session, "path.edit", &json!({"effect": report["committed"]["effect"], "index": 0})).unwrap();
    let before = session.doc.clone();
    let history = session.history_labels();
    session.camera.yaw += 0.6;
    assert!(!session.path_live().unwrap());

    execute(&mut session, "tool.path", &json!({"commit": true})).unwrap();

    assert_eq!(session.history_labels(), history, "accepting an unchanged path is not an edit");
    assert_eq!(session.doc.project, before.project);
    assert_eq!(session.doc.pixels.layers, before.pixels.layers);
    assert!(session.tool.path.editing.is_none());
}

#[test]
fn removing_the_final_preview_point_removes_its_pixels() {
    let mut session = session(wall());
    let before = session.doc.clone();
    let history = session.history_labels();
    execute(&mut session, "tool.path", &json!({"uvPoints": [[0.5, 0.5]]})).unwrap();
    assert!(!path_sublayers(&session).is_empty());

    session.path_checkpoint();
    session.tool.path.remove_selected();
    assert!(session.path_live().unwrap());
    session.update();

    assert_eq!(session.doc.project, before.project);
    assert_eq!(session.doc.pixels.layers, before.pixels.layers);
    assert_eq!(session.history_labels(), history);
    assert!(session.tool.path.editing.is_none());
}

#[test]
fn preview_uses_the_commands_explicit_viewport() {
    let mut session = session(primitives::sphere(1.0, 48, 24));
    let params = json!({"points": [[170, 210], [200, 180], [230, 210]], "viewport": [400, 600]});
    execute(&mut session, "tool.path", &params).unwrap();
    let preview = path_pixels(&session);
    let (effect, index) = session.tool.path.editing.unwrap();

    let mut direct = self::session(primitives::sphere(1.0, 48, 24));
    let mut params = params;
    params["commit"] = json!(true);
    execute(&mut direct, "tool.path", &params).unwrap();

    assert_eq!(session.paths(effect).unwrap()[index].viewport, [400.0, 600.0]);
    assert_eq!(preview, path_pixels(&direct));
}

/// An opposite-view placement must preserve the stored curve, painted pixels and point redo
#[test]
fn stored_paths_ignore_point_placement_from_the_other_view() {
    for uv in [false, true] {
        let mut session = session(wall());
        let params =
            if uv { json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]], "commit": true}) } else { json!({"points": [[140, 210], [260, 210]], "commit": true}) };
        let report = execute(&mut session, "tool.path", &params).unwrap();
        execute(&mut session, "path.edit", &json!({"effect": report["committed"]["effect"], "index": 0})).unwrap();
        let (effect, index) = session.tool.path.editing.unwrap();
        let uv_point = Vec3::new(0.5, 0.6, 0.0);
        let world_point = session.pick(Vec2::new(200.0, 240.0), session.viewport).unwrap().pos;
        assert_eq!(session.append_path_point(if uv { uv_point } else { world_point }, uv), Some(2));
        session.path_live().unwrap();
        let extended = session.tool.path.points.clone();
        session.undo().unwrap();
        let before = session.doc.clone();
        let path = session.tool.path.clone();
        let history = session.history_labels();

        let placed = session.append_path_point(if uv { world_point } else { uv_point }, !uv);
        session.path_live().unwrap();

        assert_eq!(session.paths(effect).unwrap()[index].uv, uv, "the stored path must keep its coordinate space");
        assert_eq!(placed, None);
        assert_eq!(session.tool.path, path);
        assert_eq!(session.doc.project, before.project);
        assert_eq!(session.doc.pixels.layers, before.pixels.layers);
        assert_eq!(session.doc.pixels.masks, before.pixels.masks);
        assert_eq!(session.history_labels(), history);
        assert!(session.can_redo(), "ignored placement must preserve point redo");

        session.redo().unwrap();
        assert_eq!(session.tool.path.points, extended);
    }
}

/// A new, uncommitted curve can still switch views and cancel without changing the document
#[test]
fn draft_paths_can_switch_to_the_other_view() {
    for uv in [false, true] {
        let mut session = session(wall());
        let before = session.doc.clone();
        let history = session.history_labels();
        let params = if uv { json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]]}) } else { json!({"points": [[140, 210], [260, 210]]}) };
        execute(&mut session, "tool.path", &params).unwrap();
        let point = if uv { session.pick(Vec2::new(200.0, 240.0), session.viewport).unwrap().pos } else { Vec3::new(0.5, 0.6, 0.0) };

        assert_eq!(session.append_path_point(point, !uv), Some(0));
        session.path_live().unwrap();

        assert_eq!(session.tool.path.points, vec![point]);
        assert_eq!(session.tool.path.uv, !uv);
        assert_eq!(session.history_labels(), history);
        session.cancel_path();
        assert_eq!(session.doc.project, before.project);
        assert_eq!(session.doc.pixels.layers, before.pixels.layers);
    }
}

/// Headless history commands must restore geometry and pixels before any frame or subsequent edit
#[test]
fn stored_point_edits_undo_and_redo_in_order_without_selection_steps() {
    let mut session = session(wall());
    let report = execute(&mut session, "tool.path", &json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]], "commit": true})).unwrap();
    let effect = texturecraft_engine::core::LayerId(report["committed"]["effect"].as_u64().unwrap());
    execute(&mut session, "path.edit", &json!({"effect": effect.0, "index": 0})).unwrap();
    let original = session.tool.path.points.clone();
    let original_pixels = session.doc.pixels.clone();
    let history = session.history_labels().len();
    session.insert_path_point(1, Vec3::new(0.5, 0.5, 0.0));
    session.path_live().unwrap();
    let inserted = session.tool.path.points.clone();
    let inserted_pixels = session.doc.pixels.clone();
    session.move_path_point(1, Vec3::new(0.5, 0.6, 0.0), true);
    session.move_path_point(1, Vec3::new(0.5, 0.7, 0.0), false);
    session.path_live().unwrap();
    let moved = session.tool.path.points.clone();
    let moved_pixels = session.doc.pixels.clone();
    session.remove_selected_path_point();
    session.path_live().unwrap();
    let removed = session.tool.path.points.clone();
    let removed_pixels = session.doc.pixels.clone();

    for (expected, pixels) in [(&moved, &moved_pixels), (&inserted, &inserted_pixels), (&original, &original_pixels)] {
        execute(&mut session, "edit.undo", &Value::Null).unwrap();
        assert_eq!(&session.tool.path.points, expected);
        assert_eq!(session.paths(effect).unwrap()[0].points, expected.iter().map(|point| point.to_array()).collect::<Vec<_>>());
        assert_eq!(session.doc.pixels.layers, pixels.layers);
        assert_eq!(session.doc.pixels.masks, pixels.masks);
    }

    session.select_path_point(0);
    assert!(session.can_redo(), "selection must preserve point redo");
    for (expected, pixels) in [(&inserted, &inserted_pixels), (&moved, &moved_pixels), (&removed, &removed_pixels)] {
        execute(&mut session, "edit.redo", &Value::Null).unwrap();
        assert_eq!(&session.tool.path.points, expected);
        assert_eq!(session.paths(effect).unwrap()[0].points, expected.iter().map(|point| point.to_array()).collect::<Vec<_>>());
        assert_eq!(session.doc.pixels.layers, pixels.layers);
        assert_eq!(session.doc.pixels.masks, pixels.masks);
    }
    assert_eq!(session.history_labels().len(), history + 1, "all point edits share one document step");

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    execute(&mut session, "layer.add.paint", &Value::Null).unwrap();
    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(session.paths(effect).unwrap()[0].points, moved.iter().map(|point| point.to_array()).collect::<Vec<_>>());
    assert_eq!(session.doc.pixels.layers, moved_pixels.layers, "a subsequent command keeps the undone path pixels");
}

/// A bad path above the edited one must not consume undo or redo when repainting fails
#[test]
fn point_history_repaint_errors_preserve_the_edit_and_can_be_retried() {
    use texturecraft_engine::core::{EffectKind, LayerId};

    let mut session = session(wall());
    let report = execute(&mut session, "tool.path", &json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]], "commit": true})).unwrap();
    let effect = LayerId(report["committed"]["effect"].as_u64().unwrap());
    execute(&mut session, "tool.path", &json!({"uvPoints": [[0.2, 0.8], [0.8, 0.8]], "commit": true})).unwrap();
    let paint = session.paths(effect).unwrap()[1].paint.clone();
    execute(&mut session, "path.edit", &json!({"effect": effect.0, "index": 0})).unwrap();
    let original = session.tool.path.points.clone();
    session.move_path_point(0, Vec3::new(0.2, 0.3, 0.0), true);
    session.path_live().unwrap();
    let moved = session.tool.path.points.clone();

    for (command, expected) in [("edit.undo", &original), ("edit.redo", &moved)] {
        let EffectKind::Path(paths) = &mut session.doc.project.effect_mut(effect).unwrap().kind else { panic!("path sublayer") };
        paths[1].paint = Value::Null;
        let before = session.doc.clone();
        let path = session.tool.path.clone();
        let history = (session.history_labels(), session.redo_labels());

        let error = execute(&mut session, command, &Value::Null).unwrap_err();

        assert!(error.to_string().contains("unreadable path settings"), "{error}");
        assert_eq!(session.tool.path, path);
        assert_eq!(session.doc.project, before.project);
        assert_eq!(session.doc.pixels.layers, before.pixels.layers);
        assert_eq!((session.history_labels(), session.redo_labels()), history);

        let EffectKind::Path(paths) = &mut session.doc.project.effect_mut(effect).unwrap().kind else { panic!("path sublayer") };
        paths[1].paint = paint.clone();
        execute(&mut session, command, &Value::Null).unwrap();
        assert_eq!(&session.tool.path.points, expected, "the failed step remains available");
        assert_eq!(session.paths(effect).unwrap()[0].points, expected.iter().map(|point| point.to_array()).collect::<Vec<_>>());
    }
}

/// Point history repaints an uncommitted preview without creating document undo steps
#[test]
fn draft_point_history_repaints_immediately_and_undoing_all_points_cancels() {
    let mut session = session(wall());
    execute(&mut session, "tool.select", &json!({"tool": "path"})).unwrap();
    let before = session.doc.clone();
    let history = session.history_labels();
    session.append_path_point(Vec3::new(0.2, 0.5, 0.0), true);
    session.path_live().unwrap();
    let one_point = session.doc.clone();
    session.append_path_point(Vec3::new(0.8, 0.5, 0.0), true);
    session.path_live().unwrap();
    let two_points = session.doc.clone();

    for (command, expected) in [("edit.undo", &one_point), ("edit.redo", &two_points), ("edit.undo", &one_point), ("edit.undo", &before)] {
        execute(&mut session, command, &Value::Null).unwrap();

        assert_eq!(session.doc.project, expected.project);
        assert_eq!(session.doc.pixels.layers, expected.pixels.layers);
        assert_eq!(session.history_labels(), history);
    }
    assert!(session.tool.path.points.is_empty());
    assert!(session.tool.path.editing.is_none());
}

#[test]
fn removing_the_final_stored_point_removes_the_path_and_undo_restores_it() {
    let mut session = session(wall());
    let report = execute(&mut session, "tool.path", &json!({"uvPoints": [[0.5, 0.5]], "commit": true})).unwrap();
    let effect = texturecraft_engine::core::LayerId(report["committed"]["effect"].as_u64().unwrap());
    execute(&mut session, "path.edit", &json!({"effect": effect.0, "index": 0})).unwrap();
    let before = session.doc.clone();

    session.remove_selected_path_point();
    assert!(session.path_live().unwrap());

    assert!(session.paths(effect).unwrap().is_empty());
    assert!(session.doc.pixels.layers.keys().all(|(id, _)| *id != effect));
    assert!(session.tool.path.editing.is_none());
    session.undo().unwrap();
    assert_eq!(session.doc.project, before.project);
    assert_eq!(session.doc.pixels.layers, before.pixels.layers);
}

const SQUARE_UV: [[f32; 2]; 4] = [[0.2, 0.2], [0.8, 0.2], [0.8, 0.8], [0.2, 0.8]];

/// A closed path of corner points runs straight along its edges; the smooth one bulges past them
#[test]
fn corner_points_make_a_path_with_straight_edges() {
    let mut s = session(wall());
    execute(&mut s, "tool.path", &json!({"uvPoints": SQUARE_UV, "closed": true, "commit": true})).unwrap();
    assert!(red_uv(&s, 0.5, 0.125), "a smooth closed path bulges outside the square's edge");
    assert!(!red_uv(&s, 0.5, 0.2));

    let mut s = session(wall());
    execute(&mut s, "tool.path", &json!({"uvPoints": SQUARE_UV, "corners": [true, true, true, true], "closed": true, "commit": true})).unwrap();
    assert!(red_uv(&s, 0.5, 0.2) && red_uv(&s, 0.8, 0.5) && red_uv(&s, 0.5, 0.8) && red_uv(&s, 0.2, 0.5), "the edges are straight");
    assert!(!red_uv(&s, 0.5, 0.125) && !red_uv(&s, 0.875, 0.5), "no bulge past the edges");

    // The fill of a corner path is the quadrilateral too
    let mut s = session(wall());
    execute(&mut s, "tool.path", &json!({"uvPoints": SQUARE_UV, "corners": [true, true, true, true], "closed": true, "fill": true, "commit": true})).unwrap();
    assert!(red_uv(&s, 0.5, 0.21) && !red_uv(&s, 0.5, 0.15));

    assert!(execute(&mut s, "tool.path", &json!({"corners": [true, 3]})).is_err());
}

#[test]
fn invalid_corner_flags_leave_the_current_curve_unchanged() {
    let mut session = session(wall());
    execute(&mut session, "tool.path", &json!({"uvPoints": [[0.2, 0.2], [0.5, 0.8], [0.8, 0.2]], "corners": [true, false, true]})).unwrap();
    let before = session.tool.path.clone();

    assert!(execute(&mut session, "tool.path", &json!({"uvPoints": SQUARE_UV, "corners": [true, 3]})).is_err());
    assert_eq!(session.tool.path, before, "malformed flags leave the curve intact");

    assert!(execute(&mut session, "tool.path", &json!({"corners": [true, true, true, true]})).is_err());
    assert_eq!(session.tool.path, before, "extra flags cannot outlive their points");
}

/// Toggling a corner repaints the edited path, is one undo step that also restores the pixels, and is saved with the project
#[test]
fn toggling_a_corner_is_one_undo_step_and_is_saved() {
    let mut s = session(wall());
    let report = execute(&mut s, "tool.path", &json!({"uvPoints": [[0.2, 0.2], [0.5, 0.8], [0.8, 0.2]], "commit": true})).unwrap();
    let effect = texturecraft_engine::core::LayerId(report["committed"]["effect"].as_u64().unwrap());
    execute(&mut s, "path.edit", &json!({"effect": effect.0, "index": 0})).unwrap();
    let smooth_pixels = s.doc.pixels.clone();
    let history = s.history_labels().len();
    assert!(s.paths(effect).unwrap()[0].corners.is_empty());
    assert!(execute(&mut s, "path.corner", &json!({"index": 3})).is_err(), "no such point");
    assert!(execute(&mut s, "path.corner", &json!({})).is_err(), "no point selected");

    let report = execute(&mut s, "path.corner", &json!({"index": 1})).unwrap();
    assert_eq!(report["corner"], true);
    assert_eq!(s.paths(effect).unwrap()[0].corners, vec![false, true, false]);
    assert_ne!(s.doc.pixels.layers, smooth_pixels.layers, "the sharp turn repaints the path");
    let corner_pixels = s.doc.pixels.clone();
    assert_eq!(s.history_labels().len(), history + 1);

    // Saved: the flags survive a project round trip
    let saved = serde_json::to_string(&s.doc.project).unwrap();
    let loaded: texturecraft_engine::core::Project = serde_json::from_str(&saved).unwrap();
    s.doc.project = loaded;
    assert_eq!(s.paths(effect).unwrap()[0].corners, vec![false, true, false]);

    // One undo returns to the smooth curve and its pixels, one redo to the corner
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    assert!(s.tool.path.corners.is_empty() && !s.tool.path.is_corner(1));
    assert!(s.paths(effect).unwrap()[0].corners.is_empty());
    assert_eq!(s.doc.pixels.layers, smooth_pixels.layers);
    execute(&mut s, "edit.redo", &Value::Null).unwrap();
    assert_eq!(s.paths(effect).unwrap()[0].corners, vec![false, true, false]);
    assert_eq!(s.doc.pixels.layers, corner_pixels.layers);

    // The selected point toggles back to smooth; the stored flags are empty again
    s.select_path_point(1);
    let report = execute(&mut s, "path.corner", &json!({})).unwrap();
    assert_eq!(report["corner"], false);
    assert!(s.paths(effect).unwrap()[0].corners.is_empty(), "an all-smooth path is stored like an old one");
    assert_eq!(s.doc.pixels.layers, smooth_pixels.layers);
}

/// Commit a stored path, open it for editing and select its first point
fn edit_stored_path(s: &mut Session, params: &Value) -> texturecraft_engine::core::LayerId {
    let report = execute(s, "tool.path", params).unwrap();
    let effect = texturecraft_engine::core::LayerId(report["committed"]["effect"].as_u64().unwrap());
    execute(s, "path.edit", &json!({"effect": effect.0, "index": 0})).unwrap();
    s.select_path_point(0);
    effect
}

/// The stroke of a stored path restarts at its other end, with the corner flag and the selection on their points
#[test]
fn reversing_a_path_repaints_the_stroke_from_its_other_end() {
    let mut s = session(wall());

    // Widely spaced stamps land in different places when the starting point changes
    execute(&mut s, "tool.brush", &json!({"spacing": 300})).unwrap();
    let points = [[0.2, 0.5], [0.5, 0.5], [0.8, 0.5]];
    let effect = edit_stored_path(&mut s, &json!({"uvPoints": points, "corners": [true, false, false], "commit": true}));
    s.update();
    let at = |s: &Session, us: [f32; 2]| us.map(|u| red_uv(s, u, 0.5));
    assert_eq!(at(&s, [0.2, 0.38]), [true, true], "stamps run from the first point");
    assert_eq!(at(&s, [0.8, 0.62]), [false, false]);

    let before = s.paths(effect).unwrap()[0].clone();
    let history = s.history_labels().len();
    let revision = s.revision;
    let report = execute(&mut s, "path.reverse", &json!({})).unwrap();
    assert_eq!(report["reversed"], true);
    assert_ne!(s.revision, revision, "a reversal that happened is a new revision");
    // Read the composite refreshed by the command, before any separate update.
    assert_eq!(at(&s, [0.8, 0.62]), [true, true], "stamps run from the old last point");
    assert_eq!(at(&s, [0.2, 0.38]), [false, false]);

    let reversed = s.paths(effect).unwrap()[0].clone();
    assert_eq!(reversed.points, vec![[0.8, 0.5, 0.0], [0.5, 0.5, 0.0], [0.2, 0.5, 0.0]]);
    assert_eq!(reversed.corners, vec![false, false, true], "the corner stays on its point");
    assert_eq!(s.tool.path.selected, Some(2), "the selection stays on its point");
    assert_eq!(s.history_labels().len(), history + 1);

    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    s.update();
    assert_eq!(s.paths(effect).unwrap()[0], before);
    assert_eq!(s.tool.path.selected, Some(0));
    assert_eq!(at(&s, [0.2, 0.8]), [true, false]);

    execute(&mut s, "edit.redo", &Value::Null).unwrap();
    s.update();
    assert_eq!(s.paths(effect).unwrap()[0], reversed);
    assert_eq!(s.tool.path.selected, Some(2));
    assert_eq!(at(&s, [0.2, 0.8]), [false, true]);
}

#[test]
fn each_stored_path_reversal_can_be_undone_after_applying_the_edit() {
    let mut s = session(wall());
    execute(&mut s, "tool.brush", &json!({"spacing": 300})).unwrap();
    let effect = edit_stored_path(&mut s, &json!({"uvPoints": [[0.2, 0.5], [0.5, 0.5], [0.8, 0.5]], "commit": true}));
    let before = s.paths(effect).unwrap()[0].clone();

    execute(&mut s, "path.reverse", &Value::Null).unwrap();
    let reversed = s.paths(effect).unwrap()[0].clone();
    assert_ne!(reversed.points, before.points);
    execute(&mut s, "path.reverse", &Value::Null).unwrap();
    assert_eq!(s.paths(effect).unwrap()[0], before);
    execute(&mut s, "tool.path", &json!({"commit": true})).unwrap();
    assert_eq!(s.tool.path.editing, None);

    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    s.update();
    assert_eq!(s.paths(effect).unwrap()[0], reversed);
    assert!(red_uv(&s, 0.8, 0.5));
    assert!(!red_uv(&s, 0.2, 0.5));

    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    s.update();
    assert_eq!(s.paths(effect).unwrap()[0], before);
    assert!(red_uv(&s, 0.2, 0.5));
    assert!(!red_uv(&s, 0.8, 0.5));
}

#[test]
fn undoing_a_stored_reversal_before_apply_keeps_one_document_redo() {
    let mut s = session(wall());
    execute(&mut s, "tool.brush", &json!({"spacing": 300})).unwrap();
    let effect = edit_stored_path(&mut s, &json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]], "commit": true}));
    let before = s.paths(effect).unwrap()[0].clone();
    let history = s.history_labels();

    execute(&mut s, "path.reverse", &Value::Null).unwrap();
    let reversed = s.paths(effect).unwrap()[0].clone();
    assert_eq!(s.history_undo_steps(1), 1, "one call reaches the preceding document row");
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    assert_eq!(s.paths(effect).unwrap()[0], before);
    assert_eq!(s.tool.path.editing, Some((effect, 0)));
    assert_eq!(s.tool.path.selected, Some(0));
    assert_eq!(s.history_labels(), history);
    assert_eq!(s.redo_labels().len(), 1);
    assert_eq!(s.history_redo_steps(1), 1, "the active editor and History share the same Redo");

    execute(&mut s, "tool.path", &json!({"commit": true})).unwrap();
    assert_eq!(s.history_labels(), history);
    execute(&mut s, "edit.redo", &Value::Null).unwrap();
    s.update();
    assert_eq!(s.paths(effect).unwrap()[0], reversed);
    assert!(red_uv(&s, 0.8, 0.5));
    assert!(!red_uv(&s, 0.2, 0.5));
    assert_eq!(s.history_labels().len(), history.len() + 1);
    assert!(!s.can_redo());
}

#[test]
fn ordinary_point_edits_after_a_reversal_remain_one_document_step() {
    let mut s = session(wall());
    let effect = edit_stored_path(&mut s, &json!({"uvPoints": [[0.2, 0.5], [0.5, 0.5], [0.8, 0.5]], "commit": true}));
    let original = s.paths(effect).unwrap()[0].clone();
    let history = s.history_labels().len();

    execute(&mut s, "path.reverse", &Value::Null).unwrap();
    let reversed = s.paths(effect).unwrap()[0].clone();
    for y in [0.6, 0.7] {
        assert!(s.move_path_point(1, Vec3::new(0.5, y, 0.0), true));
        s.path_live().unwrap();
    }
    let moved = s.paths(effect).unwrap()[0].clone();
    assert_eq!(s.history_labels().len(), history + 2);
    assert_eq!(s.history_undo_steps(1), 2, "reach the Reverse entry after undoing both point edits");

    for _ in 0..2 {
        execute(&mut s, "edit.undo", &Value::Null).unwrap();
    }
    assert_eq!(s.paths(effect).unwrap()[0], reversed);
    assert_eq!(s.history_labels().len(), history + 1);
    assert_eq!(s.redo_labels().len(), 1);
    execute(&mut s, "tool.path", &json!({"commit": true})).unwrap();

    execute(&mut s, "edit.redo", &Value::Null).unwrap();
    assert_eq!(s.paths(effect).unwrap()[0], moved);
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    assert_eq!(s.paths(effect).unwrap()[0], reversed);
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    assert_eq!(s.paths(effect).unwrap()[0], original);
}

#[test]
fn undoing_a_merged_point_and_brush_edit_restores_the_saved_paint_and_pixels() {
    let mut s = session(wall());
    execute(&mut s, "tool.brush", &json!({"size": 6})).unwrap();
    let effect = edit_stored_path(&mut s, &json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]], "commit": true}));
    let original = s.paths(effect).unwrap()[0].clone();
    let original_brush = s.tool.brush.clone();
    let original_pixels = s.doc.pixels.clone();
    let before = s.history_labels();

    assert!(s.move_path_point(0, Vec3::new(0.2, 0.7, 0.0), true));
    assert!(s.path_live().unwrap());
    execute(&mut s, "tool.brush", &json!({"size": 24})).unwrap();
    assert!(s.path_live().unwrap());
    let edited = s.paths(effect).unwrap()[0].clone();
    let edited_brush = s.tool.brush.clone();
    let edited_pixels = s.doc.pixels.clone();
    assert_ne!(edited.points, original.points);
    assert_ne!(edited.paint, original.paint);
    assert_ne!(edited_pixels.layers, original_pixels.layers);
    assert_eq!(s.history_labels().len(), before.len() + 1, "the point and brush repaints share one document row");

    let steps = s.history_undo_steps(1);
    assert_eq!(steps, 1);
    execute(&mut s, "edit.undo", &json!({"steps": steps})).unwrap();
    assert_eq!(s.history_labels(), before);
    assert_eq!(s.paths(effect).unwrap()[0], original);
    assert_eq!(s.doc.pixels.layers, original_pixels.layers);
    assert_eq!(s.doc.pixels.masks, original_pixels.masks);
    assert_eq!(s.tool.brush, original_brush);
    assert_eq!(s.tool.path.editing, Some((effect, 0)));

    let steps = s.history_redo_steps(1);
    assert_eq!(steps, 1);
    execute(&mut s, "edit.redo", &json!({"steps": steps})).unwrap();
    assert_eq!(s.paths(effect).unwrap()[0], edited);
    assert_eq!(s.doc.pixels.layers, edited_pixels.layers);
    assert_eq!(s.doc.pixels.masks, edited_pixels.masks);
    assert_eq!(s.tool.brush, edited_brush);

    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    execute(&mut s, "tool.path", &json!({"commit": true})).unwrap();
    assert_eq!(s.history_labels(), before, "applying the restored path does not repaint it with the newer brush");
    assert_eq!(s.paths(effect).unwrap()[0], original);
    assert_eq!(s.doc.pixels.layers, original_pixels.layers);
    assert_eq!(s.redo_labels().len(), 1);
}

#[test]
fn an_intermediate_point_redo_does_not_restore_the_groups_final_brush() {
    let mut s = session(wall());
    execute(&mut s, "tool.brush", &json!({"size": 6})).unwrap();
    let effect = edit_stored_path(&mut s, &json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]], "commit": true}));

    for (point, y) in [(0, 0.7), (1, 0.7), (1, 0.5)] {
        let x = if point == 0 { 0.2 } else { 0.8 };
        assert!(s.move_path_point(point, Vec3::new(x, y, 0.0), true));
        assert!(s.path_live().unwrap());
    }
    let intermediate = s.paths(effect).unwrap()[0].clone();
    let intermediate_pixels = s.doc.pixels.clone();
    execute(&mut s, "tool.brush", &json!({"size": 24})).unwrap();
    assert!(s.path_live().unwrap());
    let final_paint = s.paths(effect).unwrap()[0].clone();
    let final_pixels = s.doc.pixels.clone();
    assert_eq!(intermediate.points, final_paint.points);
    assert_ne!(intermediate.paint, final_paint.paint);

    let steps = s.history_undo_steps(1);
    assert_eq!(steps, 3);
    execute(&mut s, "edit.undo", &json!({"steps": steps})).unwrap();
    execute(&mut s, "edit.redo", &Value::Null).unwrap();
    assert_eq!(s.paths(effect).unwrap()[0], intermediate);
    assert_eq!(s.doc.pixels.layers, intermediate_pixels.layers);

    execute(&mut s, "edit.redo", &json!({"steps": 2})).unwrap();
    assert_eq!(s.paths(effect).unwrap()[0], final_paint);
    assert_eq!(s.doc.pixels.layers, final_pixels.layers);
}

#[test]
fn history_jump_and_redo_preserve_points_moved_before_a_stored_reverse() {
    for (preview_before_reverse, preview_each_point) in [(false, false), (true, false), (true, true)] {
        let mut s = session(wall());
        let before = s.history_labels();
        let before_pixels = s.doc.pixels.clone();
        let effect = edit_stored_path(&mut s, &json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]], "commit": true}));
        let initial = s.paths(effect).unwrap()[0].clone();

        for y in [0.6, 0.7] {
            assert!(s.move_path_point(0, Vec3::new(0.2, y, 0.0), true));
            if preview_each_point {
                assert!(s.path_live().unwrap());
            }
        }
        if preview_before_reverse && !preview_each_point {
            assert!(s.path_live().unwrap());
        }
        assert_eq!(s.paths(effect).unwrap()[0] == initial, !preview_before_reverse);
        execute(&mut s, "path.reverse", &Value::Null).unwrap();
        let reversed = s.paths(effect).unwrap()[0].clone();
        let reversed_pixels = s.doc.pixels.clone();
        let history = s.history_labels();
        let document_steps = history.len() - before.len();
        assert_eq!(document_steps, 3, "Path, the point edits, and Reverse each occupy their own row");
        assert_eq!(history.last().map(String::as_str), Some("Reverse path direction"));

        let steps = s.history_undo_steps(document_steps);
        assert_eq!(steps, 4, "the grouped point drags each have a point checkpoint");
        let undone = execute(&mut s, "edit.undo", &json!({"steps": steps})).unwrap();
        assert_eq!(undone["steps"], steps);
        assert_eq!(s.history_labels(), before, "the History jump lands before Path in either preview schedule");
        assert!(s.paths(effect).is_none());
        assert_eq!(s.doc.pixels.layers, before_pixels.layers);
        assert_eq!(s.doc.pixels.masks, before_pixels.masks);
        assert_eq!(s.redo_labels().as_slice(), &history[before.len()..]);

        let steps = s.history_redo_steps(document_steps);
        assert_eq!(steps, document_steps);
        let redone = execute(&mut s, "edit.redo", &json!({"steps": steps})).unwrap();
        assert_eq!(redone["steps"], steps);
        assert_eq!(s.history_labels(), history);
        assert_eq!(s.paths(effect).unwrap()[0], reversed);
        assert_eq!(s.doc.pixels.layers, reversed_pixels.layers);
        assert_eq!(s.doc.pixels.masks, reversed_pixels.masks);
        assert!(!s.can_redo());
    }
}

#[test]
fn a_brush_settings_edit_after_reverse_keeps_its_own_history_step() {
    let mut s = session(wall());
    execute(&mut s, "tool.brush", &json!({"size": 8})).unwrap();
    let effect = edit_stored_path(&mut s, &json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]], "commit": true}));
    let original = s.paths(effect).unwrap()[0].clone();
    execute(&mut s, "path.reverse", &Value::Null).unwrap();
    let reversed = s.paths(effect).unwrap()[0].clone();

    execute(&mut s, "tool.brush", &json!({"size": 24})).unwrap();
    assert!(s.path_live().unwrap());
    assert_ne!(s.paths(effect).unwrap()[0].paint, reversed.paint);

    let steps = s.history_undo_steps(1);
    assert_eq!(steps, 1);
    execute(&mut s, "edit.undo", &json!({"steps": steps})).unwrap();
    assert_eq!(s.paths(effect).unwrap()[0], reversed);
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    assert_eq!(s.paths(effect).unwrap()[0], original);
}

#[test]
fn a_paint_stroke_after_reverse_is_undone_before_the_reversal() {
    let mut s = session(wall());
    let effect = edit_stored_path(&mut s, &json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]], "commit": true}));
    let original = s.paths(effect).unwrap()[0].clone();
    execute(&mut s, "path.reverse", &Value::Null).unwrap();
    let reversed = s.paths(effect).unwrap()[0].clone();
    let before_stroke = s.doc.pixels.layers.clone();
    let owner = s.doc.project.effect(effect).unwrap().0;

    execute(&mut s, "tool.select", &json!({"tool": "paint"})).unwrap();
    execute(&mut s, "layer.select", &json!({"layer": owner.0, "target": "content"})).unwrap();
    s.begin_stroke_uv(Vec2::new(0.5, 0.2), 1.0).unwrap();
    s.end_stroke().unwrap();
    assert_ne!(s.doc.pixels.layers, before_stroke);

    execute(&mut s, "tool.select", &json!({"tool": "path"})).unwrap();
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    assert_eq!(s.doc.pixels.layers, before_stroke);
    assert_eq!(s.paths(effect).unwrap()[0], reversed);
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    assert_eq!(s.paths(effect).unwrap()[0], original);
}

#[test]
fn reversing_live_points_back_to_the_stored_curve_needs_only_a_point_checkpoint() {
    let mut s = session(wall());
    let effect = edit_stored_path(&mut s, &json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]], "commit": true}));
    let stored = s.paths(effect).unwrap()[0].clone();
    let points = s.tool.path.points.clone();
    let pixels = s.doc.pixels.clone();
    let history = s.history_labels();

    // Both handles moved before the next preview frame
    assert!(s.move_path_point(0, points[1], true));
    assert!(s.move_path_point(1, points[0], false));
    let live = s.tool.path.points.clone();
    let (revision, saved) = (s.revision, s.saved_data_revision());
    let result = execute(&mut s, "path.reverse", &Value::Null).unwrap();

    assert_eq!(result["reversed"], true);
    assert_ne!(s.revision, revision);
    assert_eq!(s.saved_data_revision(), saved);
    assert_eq!(s.tool.path.points, points);
    assert_eq!(s.tool.path.selected, Some(1));
    assert_eq!(s.paths(effect).unwrap()[0], stored);
    assert_eq!(s.doc.pixels.layers, pixels.layers);
    assert_eq!(s.history_labels(), history);

    s.undo().unwrap();
    assert_eq!(s.tool.path.points, live);
    assert_eq!(s.tool.path.selected, Some(0));
    s.redo().unwrap();
    assert_eq!(s.tool.path.points, points);
    assert_eq!(s.tool.path.selected, Some(1));

    s.undo().unwrap();
    assert_eq!(s.history_labels().len(), history.len() + 1, "undo now repaints the stored curve");
    execute(&mut s, "tool.path", &json!({"commit": true})).unwrap();
    assert_ne!(s.paths(effect).unwrap()[0], stored);
    s.undo().unwrap();
    assert_eq!(s.paths(effect).unwrap()[0], stored);
}

#[test]
fn reversing_past_an_unprojectable_control_preserves_the_adjacent_visible_segment() {
    const PICK_TOLERANCE: f32 = 1e-4;
    let mut s = session(wall());
    s.camera.ortho = false;
    let behind = s.camera.eye() - s.camera.forward();
    assert!(s.camera.project(behind, 1.0).is_none());
    let a = Vec3::new(-0.6, -0.4, 0.0);
    let b = Vec3::new(-0.3, 0.3, 0.0);
    let c = Vec3::new(0.5, 0.3, 0.0);

    // Compare the screen samples from b to c and back, including a missing projection at the loop join
    for (closed, mut points, forward, backward) in [(false, [a, behind, b, c], 2, 0), (true, [behind, b, c, a], 1, 2)] {
        let original = s.path_surface(&points, closed, s.camera, s.viewport);
        points[usize::from(closed)..].reverse();
        let reversed = s.path_surface(&points, closed, s.camera, s.viewport);
        let (out, back) = (&original[forward], &reversed[backward]);

        assert!(out.len() > 2);
        assert_eq!(out.len(), back.len());
        for (first, second) in out.iter().zip(back.iter().rev()) {
            assert!(first.unwrap().distance(second.unwrap()) < PICK_TOLERANCE, "{first:?} vs {second:?}");
        }
    }
}

/// A repaint error must not leave the curve reversed: no point change, no checkpoint, and a retry reverses once
#[test]
fn a_failed_reversal_leaves_the_curve_history_and_revision_unchanged() {
    use texturecraft_engine::core::{EffectKind, LayerId};

    let mut s = session(wall());
    let report = execute(&mut s, "tool.path", &json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]], "commit": true})).unwrap();
    let effect = LayerId(report["committed"]["effect"].as_u64().unwrap());
    execute(&mut s, "tool.path", &json!({"uvPoints": [[0.2, 0.8], [0.8, 0.8]], "commit": true})).unwrap();
    let paint = s.paths(effect).unwrap()[1].paint.clone();
    execute(&mut s, "path.edit", &json!({"effect": effect.0, "index": 0})).unwrap();
    s.select_path_point(0);

    // A bad path above the edited one makes the repaint fail
    let EffectKind::Path(paths) = &mut s.doc.project.effect_mut(effect).unwrap().kind else { panic!("path sublayer") };
    paths[1].paint = Value::Null;
    let before = s.doc.clone();
    let path = s.tool.path.clone();
    let undo_steps = s.history_undo_steps(s.history_labels().len());
    let marks = (s.revision, s.modified, s.saved_data_revision());

    let error = execute(&mut s, "path.reverse", &json!({})).unwrap_err();

    assert!(error.to_string().contains("unreadable path settings"), "{error}");
    assert_eq!(s.tool.path, path, "the curve is not reversed");
    assert_eq!(s.history_undo_steps(s.history_labels().len()), undo_steps, "no point checkpoint is left behind");
    assert_eq!((s.revision, s.modified, s.saved_data_revision()), marks, "a failed reversal is not a change");
    assert_eq!(s.doc.project, before.project);
    assert_eq!(s.doc.pixels.layers, before.pixels.layers);

    // Once the repaint works again, one reversal flips the curve and a second one flips it back
    let EffectKind::Path(paths) = &mut s.doc.project.effect_mut(effect).unwrap().kind else { panic!("path sublayer") };
    paths[1].paint = paint;
    execute(&mut s, "path.reverse", &json!({})).unwrap();
    assert_eq!(s.paths(effect).unwrap()[0].points, vec![[0.8, 0.5, 0.0], [0.2, 0.5, 0.0]]);
    execute(&mut s, "path.reverse", &json!({})).unwrap();
    assert_eq!(s.paths(effect).unwrap()[0].points, vec![[0.2, 0.5, 0.0], [0.8, 0.5, 0.0]]);
}

#[test]
fn reversing_with_another_tool_active_is_refused_and_changes_nothing() {
    let mut s = session(wall());
    let effect = edit_stored_path(&mut s, &json!({"uvPoints": [[0.2, 0.2], [0.5, 0.8], [0.8, 0.3]], "commit": true}));
    let stored = s.paths(effect).unwrap()[0].clone();
    let history = s.history_labels();
    let undo_steps = s.history_undo_steps(history.len());
    let redo_steps = s.history_redo_steps(1);
    execute(&mut s, "tool.select", &json!({"tool": "paint"})).unwrap();
    let path = s.tool.path.clone();
    let marks = (s.revision, s.modified, s.saved_data_revision());

    let error = execute(&mut s, "path.reverse", &json!({})).unwrap_err();

    assert!(error.to_string().contains("Path tool"), "{error}");
    assert_eq!(s.paths(effect).unwrap()[0], stored, "the stored path is unchanged");
    assert_eq!(s.tool.path, path, "the curve is not reversed");
    assert_eq!(s.history_labels(), history);
    assert_eq!((s.revision, s.modified, s.saved_data_revision()), marks);

    // Point steps only count while the Path tool is active
    execute(&mut s, "tool.select", &json!({"tool": "path"})).unwrap();
    assert_eq!(s.history_undo_steps(history.len()), undo_steps, "no point checkpoint is left behind");
    assert_eq!(s.history_redo_steps(1), redo_steps);
    let report = execute(&mut s, "path.reverse", &json!({})).unwrap();
    assert_eq!(report["reversed"], true);
    assert_eq!(s.paths(effect).unwrap()[0].points, stored.points.iter().rev().copied().collect::<Vec<_>>());
}

#[test]
fn reversing_a_missing_path_keeps_the_live_draft_and_its_history() {
    let mut s = session(wall());
    execute(&mut s, "tool.path", &json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]]})).unwrap();
    s.select_path_point(0);
    execute(&mut s, "path.corner", &Value::Null).unwrap();
    let (effect, index) = s.tool.path.editing.unwrap();
    s.tool.path.editing = Some((effect, index + 1));
    let path = s.tool.path.clone();
    let steps = s.history_undo_steps(1);
    let pixels = s.doc.pixels.clone();

    assert!(execute(&mut s, "path.reverse", &Value::Null).is_err());
    assert_eq!(s.tool.path, path);
    assert_eq!(s.history_undo_steps(1), steps);
    assert_eq!(s.doc.pixels.layers, pixels.layers);
}

#[test]
fn reversing_a_curve_that_reads_the_same_both_ways_changes_nothing() {
    let pair = [[0.2, 0.5], [0.8, 0.5]];
    let mirror = [[0.2, 0.5], [0.5, 0.8], [0.2, 0.5]];
    for (points, closed) in [(pair.as_slice(), true), (mirror.as_slice(), false)] {
        let mut s = session(wall());
        execute(&mut s, "tool.path", &json!({"uvPoints": points, "closed": closed})).unwrap();

        // Undo one point edit so that the point history holds something to redo
        s.select_path_point(0);
        execute(&mut s, "path.corner", &json!({})).unwrap();
        execute(&mut s, "edit.undo", &Value::Null).unwrap();
        let (path, undo_steps, redo_steps) = (s.tool.path.clone(), s.history_undo_steps(s.history_labels().len()), s.history_redo_steps(1));
        assert!(redo_steps > 1, "there is a point edit to redo");
        let marks = (s.revision, s.modified, s.saved_data_revision());

        let report = execute(&mut s, "path.reverse", &json!({})).unwrap();

        assert_eq!(report["reversed"], false, "{points:?}");
        assert_eq!(s.tool.path, path);
        assert_eq!(s.history_undo_steps(s.history_labels().len()), undo_steps);
        assert_eq!(s.history_redo_steps(1), redo_steps, "the redo history survives");
        assert_eq!((s.revision, s.modified, s.saved_data_revision()), marks);
    }
}

/// A closed path keeps its first point as the start of the stroke and runs the loop the other way
#[test]
fn reversing_a_closed_path_keeps_its_start_point() {
    let mut s = session(wall());
    let points = [[0.2, 0.2], [0.8, 0.2], [0.8, 0.8], [0.2, 0.8]];
    execute(&mut s, "tool.path", &json!({"uvPoints": points, "corners": [false, true], "closed": true})).unwrap();
    s.select_path_point(1);
    let before = s.tool.path.clone();

    execute(&mut s, "path.reverse", &json!({})).unwrap();
    let path = &s.tool.path;
    let uv = |p: &Vec3| [p.x, p.y];
    assert_eq!(path.points.iter().map(uv).collect::<Vec<_>>(), vec![[0.2, 0.2], [0.2, 0.8], [0.8, 0.8], [0.8, 0.2]]);
    assert_eq!(path.corner_flags(), vec![false, false, false, true], "the corner stays on its point");
    assert_eq!(path.selected, Some(3), "the selection stays on its point");

    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    assert_eq!(s.tool.path, before);
    execute(&mut s, "edit.redo", &Value::Null).unwrap();
    assert_eq!(s.tool.path.selected, Some(3));
}

/// With fewer than two points there is nothing to reverse and no undo step is added
#[test]
fn reversing_fewer_than_two_points_does_nothing() {
    let mut s = session(wall());
    let history = s.history_labels().len();
    for count in [0, 1] {
        s.tool.path.points = vec![Vec3::new(0.5, 0.5, 0.0); count];
        let report = execute(&mut s, "path.reverse", &json!({})).unwrap();
        assert_eq!(report["reversed"], false);
        assert_eq!(s.history_labels().len(), history);
    }
}

/// Inserting and removing points keeps the corner flags on their points
#[test]
fn corner_flags_follow_their_points_when_points_are_inserted_or_removed() {
    let mut s = session(wall());
    execute(&mut s, "tool.path", &json!({"uvPoints": [[0.2, 0.2], [0.5, 0.8], [0.8, 0.2]], "corners": [false, true, false]})).unwrap();
    s.insert_path_corner(1, Vec3::new(0.35, 0.5, 0.0)).unwrap();
    assert_eq!(s.tool.path.corner_flags(), vec![false, true, true, false]);
    s.insert_path_point(0, Vec3::new(0.1, 0.1, 0.0)).unwrap();
    assert_eq!(s.tool.path.corner_flags(), vec![false, false, true, true, false]);
    s.select_path_point(2);
    s.remove_selected_path_point();
    assert_eq!(s.tool.path.corner_flags(), vec![false, false, true, false]);
    s.append_path_point(Vec3::new(0.9, 0.9, 0.0), true).unwrap();
    assert_eq!(s.tool.path.corner_flags(), vec![false, false, true, false, false]);
    assert!(s.toggle_selected_path_corner(), "the appended point is selected");
    assert_eq!(s.tool.path.corner_flags(), vec![false, false, true, false, true]);

    // Undo steps through each change with its flags
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    assert_eq!(s.tool.path.corner_flags(), vec![false, false, true, false, false]);
}

/// A path saved before corner points existed has no `corners` key: it loads smooth and unchanged
#[test]
fn paths_saved_without_corner_flags_load_smooth() {
    let mut s = session(wall());
    let report = execute(&mut s, "tool.path", &json!({"uvPoints": [[0.2, 0.2], [0.5, 0.8], [0.8, 0.2]], "commit": true})).unwrap();
    let effect = texturecraft_engine::core::LayerId(report["committed"]["effect"].as_u64().unwrap());
    let stored = s.paths(effect).unwrap()[0].clone();
    let mut json = serde_json::to_value(&stored).unwrap();
    assert!(json.get("corners").is_none(), "a smooth path writes the same JSON as before");
    json.as_object_mut().unwrap().remove("corners");
    let old: texturecraft_engine::core::PathShape = serde_json::from_value(json).unwrap();
    assert_eq!(old, stored);

    let pixels = s.doc.pixels.clone();
    execute(&mut s, "path.edit", &json!({"effect": effect.0, "index": 0})).unwrap();
    assert!(s.tool.path.corners.is_empty());
    assert!(!s.path_live().unwrap(), "a loaded smooth path matches what is stored");
    assert_eq!(s.doc.pixels.layers, pixels.layers);
}

/// Reproduction for #552: dragging one point of a 3D path must not re-project the other points
#[test]
fn dragging_one_point_keeps_the_other_points_where_they_are_stored() {
    let mut s = session(primitives::sphere(1.0, 48, 24));
    execute(&mut s, "tool.path", &json!({"points": [[200, 200], [150, 200]]})).unwrap();

    // The far point is behind the near side of the sphere
    let far = Vec3::new(-0.53, 0.0, -0.848);
    assert!((far.length() - 1.0).abs() < 0.01, "the far point is on the sphere");
    s.tool.path.points = vec![Vec3::new(0.0, 0.0, 1.0), Vec3::new(-0.707, 0.0, 0.707), far];
    s.path_live().unwrap();

    // Drag the first point the way the 3D view does: pick under the pointer, move that point only
    let before = s.tool.path.points.clone();
    let pointer = Vec2::new(230.0, 200.0);
    let target = s.pick(pointer, s.viewport).unwrap().pos;
    assert!(s.move_path_point(0, target, true), "the drag moved the point");
    s.path_live().unwrap();
    s.update();

    assert_eq!(&s.tool.path.points[1..], &before[1..], "the other points stay where they are stored");
    assert_ne!(s.tool.path.points[0], before[0], "the dragged point changed");
    assert!((s.tool.path.points[0].length() - 1.0).abs() < 0.02, "the dragged point lies on the surface: {:?}", s.tool.path.points[0]);

    // Verify the rendered curve and paint against the same stored far point
    let surface = s.path_surface(&s.tool.path.points, false, s.camera, s.viewport);
    let painted_far = surface.last().and_then(|segment| segment.last().copied()).flatten();
    assert!(painted_far.is_some_and(|p| p.distance(far) < 0.05), "the untouched far point is drawn at {painted_far:?}, stored at {far:?}");

    s.camera.yaw = std::f32::consts::PI;
    let ndc = s.camera.project(far, 1.0).unwrap();
    let screen = Vec2::new((ndc.x * 0.5 + 0.5) * s.viewport.x, (0.5 - ndc.y * 0.5) * s.viewport.y);
    assert!(red_at(&s, screen.x, screen.y), "the far point is painted where it is stored");
}

/// Two camera-facing sheets with separate UV regions for the visible and occluded paint.
fn two_sheets(separation: f32) -> Mesh {
    let front = [Vec3::new(-1.0, -1.0, 0.05), Vec3::new(1.0, -1.0, 0.05), Vec3::new(1.0, 1.0, 0.05), Vec3::new(-1.0, 1.0, 0.05)];
    let back = front.map(|p| p - Vec3::Z * separation);
    let uv = |half: f32, p: Vec3| Vec2::new(half + (p.x + 1.0) * 0.25, (p.y + 1.0) * 0.5);
    let uvs = front.iter().map(|p| uv(0.0, *p)).chain(back.iter().map(|p| uv(0.5, *p))).collect();
    let positions = front.into_iter().chain(back).collect();
    let normals = [Vec3::Z; 8].to_vec();
    let quad = [0u32, 1, 2, 0, 2, 3];
    let indices = quad.iter().copied().chain(quad.iter().map(|i| i + 4)).collect();
    Mesh::from_parts(positions, Some(normals), uvs, indices, "two sheets").unwrap()
}

/// A path the view can see entirely must paint exactly like a pointer stroke: with backface
/// culling on, the sheet hidden behind the painted one (within the brush radius) stays clean
#[test]
fn a_visible_3d_path_does_not_paint_the_surface_hidden_behind_it() {
    let mut s = session(two_sheets(0.1));
    execute(&mut s, "tool.brush", &json!({"size": 60, "backfaceCulling": true})).unwrap();

    // Both points lie on the front sheet
    execute(&mut s, "tool.path", &json!({"points": [[170, 200], [230, 200]], "commit": true})).unwrap();

    assert!(red_uv(&s, 0.25, 0.5), "the visible sheet is painted where the path runs");
    assert!(!red_uv(&s, 0.75, 0.5), "the sheet hidden behind it, within the brush radius, stays clean");
}

#[test]
fn a_thin_occluder_does_not_take_over_the_stored_path() {
    let separation = 0.006;
    let mut session = session(two_sheets(separation));
    execute(&mut session, "tool.brush", &json!({"size": 2, "stampDepth": 0.05})).unwrap();
    execute(&mut session, "tool.path", &json!({})).unwrap();
    let back_z = 0.05 - separation;
    session.tool.path.points = vec![Vec3::new(-0.3, 0.0, back_z), Vec3::new(0.3, 0.0, back_z)];

    execute(&mut session, "tool.path", &json!({"commit": true})).unwrap();

    assert!(red_uv(&session, 0.75, 0.5), "the stored path paints its own sheet");
    assert!(!red_uv(&session, 0.25, 0.5), "the closer sheet remains clean");
}

#[test]
fn a_filled_world_path_preview_still_follows_its_lasso_projection() {
    let mut session = session(two_sheets(0.1));
    execute(&mut session, "tool.path", &json!({"closed": true, "fill": true})).unwrap();
    session.tool.path.points = vec![Vec3::new(-0.4, -0.4, -0.05), Vec3::new(0.4, -0.4, -0.05), Vec3::new(0.0, 0.4, -0.05)];
    let live = session.live_path_surface(&session.tool.path, session.camera, session.viewport);

    let result = execute(&mut session, "tool.path", &json!({"commit": true})).unwrap();
    let effect = texturecraft_engine::core::LayerId(result["committed"]["effect"].as_u64().unwrap());
    let stored = session.stored_path_surface(effect, 0).unwrap();

    for curve in [live, stored] {
        let points = curve.into_iter().flatten().flatten().collect::<Vec<_>>();
        assert!(!points.is_empty());
        assert!(points.iter().all(|point| point.z > 0.0), "the outline follows the visible lasso surface");
    }
    assert!(red_uv(&session, 0.25, 0.5));
    assert!(!red_uv(&session, 0.75, 0.5));
}

/// Guards the held path samples drifting from the document: a committed stored path's samples are the curve it
/// paints, and undoing the commit takes them away with the path.
#[test]
fn a_stored_paths_held_samples_follow_its_commit_and_undo() {
    let mut session = session(two_sheets(0.1));
    execute(&mut session, "tool.path", &json!({})).unwrap();
    session.tool.path.points = vec![Vec3::new(-0.3, 0.0, 0.05), Vec3::new(0.3, 0.0, 0.05)];
    let result = execute(&mut session, "tool.path", &json!({"commit": true})).unwrap();
    let effect = texturecraft_engine::core::LayerId(result["committed"]["effect"].as_u64().unwrap());

    let held = session.stored_path_samples(effect, 0).expect("the commit holds the path's samples");
    assert_eq!(*held, session.stored_path_surface(effect, 0).unwrap(), "the held samples are the stored curve");
    execute(&mut session, "edit.undo", &json!({})).unwrap();
    assert!(session.stored_path_samples(effect, 0).is_none(), "undoing the commit drops the samples with the path");
}
