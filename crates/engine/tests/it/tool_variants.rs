//! Each `tool.variant.*` command sets its tool and setting, and `tool.variants` reports what the settings say

use serde_json::{Value, json};
use texturecraft_engine::core::Channel;
use texturecraft_engine::geom::glam::{Vec2, Vec3};
use texturecraft_engine::geom::primitives;
use texturecraft_engine::tool_variant::ToolVariant;
use texturecraft_engine::{Session, StackTarget, Tool, execute};

const RES: f32 = 256.0;
const SQUARE_UV: [[f32; 2]; 4] = [[0.3, 0.3], [0.7, 0.3], [0.7, 0.7], [0.3, 0.7]];
// Wide enough that its middle stays clear of the line its first two points paint
const TRIANGLE_UV: [[f32; 2]; 3] = [[0.1, 0.1], [0.9, 0.1], [0.5, 0.9]];

fn session() -> Session {
    let mut s = Session::new_project("t", primitives::sphere(1.0, 48, 24), "builtin:test", None, 256).unwrap();
    s.viewport = Vec2::new(400.0, 400.0);
    s.camera.yaw = 0.0;
    s.camera.pitch = 0.0;
    s.update();
    execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [1.0, 0.0, 0.0]})).unwrap();
    execute(&mut s, "tool.brush", &json!({"size": 6, "hardness": 90})).unwrap();
    s
}

fn red_uv(s: &Session, u: f32, v: f32) -> bool {
    let c = s.caches[0].composite.value(Channel::BaseColor, (u * RES) as u32, (v * RES) as u32);
    c[0] > 0.85 && c[1] < 0.15
}

fn variant_of(s: &mut Session, tool: &str) -> String {
    let variants = execute(s, "tool.variants", &Value::Null).unwrap();
    variants[tool].as_str().unwrap_or_default().to_string()
}

#[test]
fn each_variant_command_sets_its_tool_and_setting() {
    let mut s = session();
    for variant in ToolVariant::ALL {
        execute(&mut s, "tool.colorPicker", &Value::Null).unwrap();

        let result = execute(&mut s, variant.command_id(), &Value::Null).unwrap();

        assert_eq!(s.tool.tool, variant.tool(), "{} selects its tool", variant.id());
        assert_eq!(ToolVariant::current(&s.tool, variant.tool()), Some(variant), "{} sets its setting", variant.id());
        assert_eq!(result["variant"], variant.id());
    }

    // The settings the variants map onto, read directly
    execute(&mut s, "tool.variant.cloneAbsolute", &Value::Null).unwrap();
    assert!(!s.tool.clone_aligned);
    execute(&mut s, "tool.variant.pathFilled", &Value::Null).unwrap();
    assert!(s.tool.path.closed && s.tool.path.fill);

    // A plain tool pick keeps the variant the tool is in
    execute(&mut s, "tool.paint", &Value::Null).unwrap();
    execute(&mut s, "tool.clone", &Value::Null).unwrap();
    assert!(!s.tool.clone_aligned, "tool.clone keeps the absolute source");
}

#[test]
fn variants_query_follows_settings() {
    let mut s = session();
    assert_eq!(variant_of(&mut s, "clone"), "cloneRelative");
    assert_eq!(variant_of(&mut s, "path"), "pathAlong");

    execute(&mut s, "tool.brush", &json!({"cloneAligned": false})).unwrap();
    execute(&mut s, "tool.path", &json!({"closed": true, "fill": true})).unwrap();

    for (tool, variant) in [("clone", "cloneAbsolute"), ("path", "pathFilled")] {
        assert_eq!(variant_of(&mut s, tool), variant, "{tool}");
    }
    let listed = execute(&mut s, "tool.variants", &Value::Null).unwrap();
    for tool in ["paint", "eraser", "projection", "smudge"] {
        assert!(listed.get(tool).is_none(), "{tool} has no variants, so it is not listed");
    }
}

#[test]
fn filled_path_is_one_point_undo_step() {
    let mut s = session();
    execute(&mut s, "tool.path", &json!({"uvPoints": SQUARE_UV})).unwrap();

    execute(&mut s, "tool.variant.pathFilled", &Value::Null).unwrap();
    execute(&mut s, "edit.undo", &Value::Null).unwrap();

    assert!(!s.tool.path.closed && !s.tool.path.fill, "one undo restores both flags");
    assert_eq!(s.tool.path.points.len(), SQUARE_UV.len(), "the points stay");
}

#[test]
fn paint_along_path_keeps_a_closed_outline_closed() {
    let mut s = session();
    execute(&mut s, "tool.path", &json!({"uvPoints": SQUARE_UV, "closed": true})).unwrap();

    execute(&mut s, "tool.variant.pathFilled", &Value::Null).unwrap();
    execute(&mut s, "tool.variant.pathAlong", &Value::Null).unwrap();

    assert!(s.tool.path.closed && !s.tool.path.fill);
}

#[test]
fn path_variant_repaints_an_edited_stored_path() {
    let mut s = session();
    let report = execute(&mut s, "tool.path", &json!({"uvPoints": SQUARE_UV, "closed": true, "commit": true})).unwrap();
    assert!(!red_uv(&s, 0.5, 0.5), "a stroked outline leaves the middle unpainted");

    execute(&mut s, "path.edit", &json!({"effect": report["committed"]["effect"], "index": 0})).unwrap();
    execute(&mut s, "tool.variant.pathFilled", &Value::Null).unwrap();

    assert!(red_uv(&s, 0.5, 0.5), "the edited path fills at once");
}

#[test]
fn filled_path_survives_commit() {
    let mut s = session();
    execute(&mut s, "tool.variant.pathFilled", &Value::Null).unwrap();

    execute(&mut s, "tool.path", &json!({"uvPoints": SQUARE_UV, "commit": true})).unwrap();
    assert_eq!(variant_of(&mut s, "path"), "pathFilled", "Apply keeps the variant");
    execute(&mut s, "tool.path", &json!({"uvPoints": [[0.75, 0.75], [0.95, 0.75], [0.85, 0.95]], "commit": true})).unwrap();

    assert!(red_uv(&s, 0.85, 0.82), "the next path fills without picking Filled path again");
    execute(&mut s, "tool.path", &json!({"uvPoints": SQUARE_UV})).unwrap();
    execute(&mut s, "tool.path", &json!({"clear": true})).unwrap();
    assert_eq!(variant_of(&mut s, "path"), "pathFilled", "cancelling keeps it too");
}

#[test]
fn removing_a_point_keeps_filled() {
    let mut s = session();
    execute(&mut s, "tool.variant.pathFilled", &Value::Null).unwrap();
    execute(&mut s, "tool.path", &json!({"uvPoints": [[0.3, 0.3], [0.7, 0.3], [0.5, 0.7]]})).unwrap();

    s.remove_selected_path_point();

    assert_eq!(s.tool.path.points.len(), 2);
    assert_eq!(variant_of(&mut s, "path"), "pathFilled");
}

#[test]
fn a_filled_preview_goes_below_three_points() {
    let mut s = session();
    execute(&mut s, "tool.variant.pathFilled", &Value::Null).unwrap();
    execute(&mut s, "tool.path", &json!({"uvPoints": TRIANGLE_UV})).unwrap();
    assert!(red_uv(&s, 0.5, 0.5), "three points preview the fill");

    s.remove_selected_path_point();
    s.path_live().unwrap();
    s.path_live().unwrap();
    s.update();

    assert!(!red_uv(&s, 0.5, 0.5), "two points fill nothing");
    assert_eq!(s.tool.path.points.len(), 2, "the points stay");
    assert_eq!(variant_of(&mut s, "path"), "pathFilled");
}

#[test]
fn picking_filled_path_over_a_two_point_preview_keeps_the_points() {
    let mut s = session();
    execute(&mut s, "tool.path", &json!({"uvPoints": [[0.3, 0.3], [0.7, 0.3]]})).unwrap();

    execute(&mut s, "tool.variant.pathFilled", &Value::Null).unwrap();
    s.path_live().unwrap();
    s.path_live().unwrap();
    s.update();

    assert_eq!(s.tool.path.points.len(), 2);
    assert!(!red_uv(&s, 0.5, 0.3), "the open line's preview goes");
}

#[test]
fn removing_a_point_of_a_stored_filled_path_repaints_it_open() {
    let mut s = session();
    let report = execute(&mut s, "tool.path", &json!({"uvPoints": TRIANGLE_UV, "closed": true, "fill": true, "commit": true})).unwrap();
    execute(&mut s, "path.edit", &json!({"effect": report["committed"]["effect"], "index": 0})).unwrap();

    s.remove_selected_path_point();
    s.path_live().unwrap();
    s.update();

    assert!(!red_uv(&s, 0.5, 0.5), "the old fill is repainted away");
    assert!(red_uv(&s, 0.5, 0.1), "the two points paint as an open line");
}

#[test]
fn filled_path_is_refused_on_a_stored_two_point_path() {
    let mut s = session();
    let report = execute(&mut s, "tool.path", &json!({"uvPoints": [[0.1, 0.5], [0.9, 0.5]], "commit": true})).unwrap();
    execute(&mut s, "path.edit", &json!({"effect": report["committed"]["effect"], "index": 0})).unwrap();

    assert!(execute(&mut s, "tool.variant.pathFilled", &Value::Null).is_err(), "two stored points enclose no area to fill");
    assert_eq!(variant_of(&mut s, "path"), "pathAlong", "the path stays an open line");
    execute(&mut s, "tool.path", &json!({"commit": true})).expect("so Apply still works");
}

#[test]
fn a_filled_path_opened_by_hand_stays_open() {
    let mut s = session();
    execute(&mut s, "tool.variant.pathFilled", &Value::Null).unwrap();
    execute(&mut s, "tool.path", &json!({"closed": false})).unwrap();

    execute(&mut s, "tool.path", &json!({"uvPoints": SQUARE_UV, "commit": true})).unwrap();

    assert_eq!(variant_of(&mut s, "path"), "pathAlong");
    assert!(!s.tool.path.closed);
}

#[test]
fn paint_along_path_without_points_starts_an_open_path() {
    let mut s = session();
    execute(&mut s, "tool.variant.pathFilled", &Value::Null).unwrap();

    execute(&mut s, "tool.variant.pathAlong", &Value::Null).unwrap();

    assert!(!s.tool.path.closed);
}

#[test]
fn a_history_jump_over_a_filled_preview_undoes_only_what_was_asked() {
    let mut s = session();
    execute(&mut s, "tool.variant.pathFilled", &Value::Null).unwrap();
    for [u, v] in [TRIANGLE_UV[0], TRIANGLE_UV[1]] {
        s.append_path_point(Vec3::new(u, v, 0.0), true).unwrap();
        s.path_live().unwrap();
    }
    execute(&mut s, "layer.add.paint", &Value::Null).unwrap();
    execute(&mut s, "layer.add.paint", &Value::Null).unwrap();
    let layer_count = s.doc.project.layers.len();
    let [u, v] = TRIANGLE_UV[2];
    s.append_path_point(Vec3::new(u, v, 0.0), true).unwrap();
    s.path_live().unwrap();

    for _ in 0..s.history_undo_steps(1) {
        execute(&mut s, "edit.undo", &Value::Null).unwrap();
    }

    assert_eq!(s.doc.project.layers.len(), layer_count - 1, "one document step back, not two");
}

#[test]
fn finishing_a_stored_edit_keeps_that_paths_variant() {
    let mut s = session();
    let report = execute(&mut s, "tool.path", &json!({"uvPoints": SQUARE_UV, "closed": true, "fill": true, "commit": true})).unwrap();
    execute(&mut s, "tool.variant.pathAlong", &Value::Null).unwrap();

    execute(&mut s, "path.edit", &json!({"effect": report["committed"]["effect"], "index": 0})).unwrap();
    assert_eq!(variant_of(&mut s, "path"), "pathFilled", "editing loads the stored path's variant");
    execute(&mut s, "tool.path", &json!({"commit": true})).unwrap();

    assert_eq!(s.tool.tool, Tool::Path);
    assert_eq!(variant_of(&mut s, "path"), "pathFilled", "the tool stays in it after the edit");
}

#[test]
fn a_removed_preview_keeps_its_selection_on_the_mask() {
    let mut s = session();
    execute(&mut s, "mask.add.black", &Value::Null).unwrap();
    let layer = s.selected_layer().unwrap().0;
    execute(&mut s, "layer.select", &json!({"layer": layer, "target": "mask"})).unwrap();
    execute(&mut s, "tool.variant.pathFilled", &Value::Null).unwrap();
    execute(&mut s, "tool.path", &json!({"uvPoints": TRIANGLE_UV})).unwrap();
    let preview = s.tool.path.editing.unwrap().0;
    execute(&mut s, "layer.select", &json!({"layer": layer, "target": preview.0})).unwrap();

    s.remove_selected_path_point();
    s.path_live().unwrap();

    assert_eq!(s.target, StackTarget::Mask, "the selection leaves the removed preview for its mask");
    assert!(s.tool_usable(Tool::Path), "so the third point can go back");
}

#[test]
fn removing_a_filled_preview_keeps_the_display_settings() {
    let mut s = session();
    execute(&mut s, "tool.variant.pathFilled", &Value::Null).unwrap();
    execute(&mut s, "tool.path", &json!({"uvPoints": TRIANGLE_UV})).unwrap();
    let before = s.doc.project.display.env_rotation;
    execute(&mut s, "display.set", &json!({"rotation": 90})).unwrap();

    s.remove_selected_path_point();
    s.path_live().unwrap();

    assert_ne!(s.doc.project.display.env_rotation, before, "the rotation set during the preview stays");
}
