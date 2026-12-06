use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, LayerId, MAX_RESOLUTION, MIN_RESOLUTION};
use texturecraft_engine::geom::glam::Vec2;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, ViewMode, execute};

fn plane_session() -> Session {
    let mut s = Session::new_project("t", primitives::plane(2.0, 1), "builtin:plane", None, 128).unwrap();
    s.update();
    s
}

#[test]
fn viewport_channels_and_view_command_accept_present_user_channels() {
    let mut s = plane_session();
    let before: Vec<Channel> = s.doc.project.texture_set(0).unwrap().viewport_channels().collect();
    assert!(!before.contains(&Channel::User0));

    let rejected = execute(&mut s, "viewport.view", &json!({"mode": "user0"}));
    assert!(rejected.is_err(), "User0 is absent from the active texture set");
    assert_eq!(s.view, ViewMode::Material);

    execute(&mut s, "textureSet.channel.add", &json!({"channel": "user0"})).unwrap();
    let after: Vec<Channel> = s.doc.project.texture_set(0).unwrap().viewport_channels().collect();
    assert_eq!(after.last(), Some(&Channel::User0));
    assert_eq!(&after[..before.len()], before.as_slice());

    execute(&mut s, "viewport.view", &json!({"mode": "user0"})).unwrap();
    assert_eq!(s.view, ViewMode::Channel(Channel::User0));

    // Removing the viewed unshaded channel returns to the lit material view
    execute(&mut s, "textureSet.channel.remove", &json!({"channel": "user0"})).unwrap();
    assert_eq!(s.view, ViewMode::Material);
}

#[test]
fn removing_the_viewed_channel_from_the_active_set_returns_to_the_material_view() {
    let mut s = plane_session();
    let second = s.doc.project.texture_sets[0].clone();
    s.doc.project.texture_sets.push(second);
    s.update();
    for ts in [0, 1] {
        execute(&mut s, "textureSet.channel.add", &json!({"ts": ts, "channel": "user0"})).unwrap();
    }
    execute(&mut s, "viewport.view", &json!({"mode": "user0"})).unwrap();

    // The other set still has User0, but the view shows the active set's composite
    execute(&mut s, "textureSet.channel.remove", &json!({"ts": 0, "channel": "user0"})).unwrap();
    assert_eq!(s.ts(), 0);
    assert_eq!(s.view, ViewMode::Material);
}

#[test]
fn user_channel_view_rgba_shows_painted_values_and_updates_on_undo() {
    let mut s = plane_session();
    execute(&mut s, "textureSet.channel.add", &json!({"channel": "user0"})).unwrap();
    execute(&mut s, "viewport.view", &json!({"mode": "user0"})).unwrap();
    s.update();

    let unpainted = s.channel_view_rgba(0, Channel::User0, (128, 128)).unwrap();
    let center = (64 * 128 + 64) * 4;
    assert_eq!(&unpainted[center..center + 4], &[0, 0, 0, 255], "default User0 is black");

    execute(&mut s, "tool.material", &json!({"channel": "user0", "solo": true, "value": 0.8})).unwrap();
    execute(&mut s, "tool.brush", &json!({"size": 40, "hardness": 100, "flow": 100})).unwrap();
    execute(&mut s, "tool.strokeUv", &json!({"points": [[0.5, 0.5]]})).unwrap();
    s.update();

    let painted = s.channel_view_rgba(0, Channel::User0, (128, 128)).unwrap();
    assert!(
        painted[center] > 180 && painted[center] == painted[center + 1] && painted[center + 1] == painted[center + 2],
        "painted gray: {:?}",
        &painted[center..center + 4]
    );
    assert_eq!(painted[center + 3], 255);
    assert_eq!(&painted[0..4], &[0, 0, 0, 255], "unpainted corner stays black");

    // Undo restores the unpainted channel view
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    s.update();
    let undone = s.channel_view_rgba(0, Channel::User0, (128, 128)).unwrap();
    assert_eq!(&undone[center..center + 4], &[0, 0, 0, 255]);

    // Invalid or oversized extents fail cleanly without allocating
    assert!(s.channel_view_rgba(0, Channel::User0, (0, 128)).is_none());
    assert!(s.channel_view_rgba(0, Channel::User0, (u32::MAX, 1)).is_none());
    assert!(s.channel_view_rgba(99, Channel::User0, (64, 64)).is_none());
}

#[test]
fn unshaded_color_and_signed_channels_encode_as_display_views() {
    let mut s = plane_session();
    execute(&mut s, "textureSet.channels", &json!({"add": ["diffuse", "displacement"]})).unwrap();
    execute(&mut s, "layer.add.fill", &json!({})).unwrap();
    execute(&mut s, "layer.fill.set", &json!({"channel": "diffuse", "color": [0.25, 0.0, 1.0]})).unwrap();
    s.update();

    // Linear 0.25 encodes above mid-gray in sRGB (~137), matching BaseColor display
    let diffuse = s.channel_view_rgba(0, Channel::Diffuse, (64, 64)).unwrap();
    let mid = (32 * 64 + 32) * 4;
    assert!(diffuse[mid] > 120 && diffuse[mid + 1] == 0 && diffuse[mid + 2] == 255, "sRGB diffuse: {:?}", &diffuse[mid..mid + 4]);

    // Signed displacement 0 maps to mid-gray (~128), matching the Height channel view
    let displacement = s.channel_view_rgba(0, Channel::Displacement, (64, 64)).unwrap();
    assert!(displacement[mid].abs_diff(128) <= 1, "zero displacement is mid-gray: {:?}", &displacement[mid..mid + 4]);
}

#[test]
fn switching_texture_sets_drops_an_absent_channel_view_and_keeps_a_present_one() {
    let mut mesh = primitives::plane(2.0, 1);
    mesh.append(&primitives::plane(2.0, 1));
    mesh.append(&primitives::plane(2.0, 1));
    let mut s = Session::new_project("t", mesh, "three-planes", None, 128).unwrap();
    assert_eq!(s.set_count(), 3);

    // Sets 0 and 1 have User0; set 2 does not
    for ts in [0, 1] {
        execute(&mut s, "textureSet.channel.add", &json!({"ts": ts, "channel": "user0"})).unwrap();
    }
    let layer_1 = s.doc.project.texture_set(1).unwrap().stack[0];
    let layer_2 = s.doc.project.texture_set(2).unwrap().stack[0];

    // textureSet.select keeps the view when the target set has User0 and drops it when absent
    execute(&mut s, "viewport.view", &json!({"mode": "user0"})).unwrap();
    execute(&mut s, "textureSet.select", &json!({"ts": 1})).unwrap();
    assert_eq!(s.ts(), 1);
    assert_eq!(s.view, ViewMode::Channel(Channel::User0));

    execute(&mut s, "textureSet.select", &json!({"ts": 2})).unwrap();
    assert_eq!(s.ts(), 2);
    assert_eq!(s.view, ViewMode::Material);

    // Cross-set layer.select (single, toggle, and list) follows the same rule
    execute(&mut s, "textureSet.select", &json!({"ts": 0})).unwrap();
    execute(&mut s, "viewport.view", &json!({"mode": "user0"})).unwrap();
    execute(&mut s, "layer.select", &json!({"layer": layer_1.0})).unwrap();
    assert_eq!(s.ts(), 1);
    assert_eq!(s.view, ViewMode::Channel(Channel::User0));

    execute(&mut s, "layer.select", &json!({"layer": layer_2.0})).unwrap();
    assert_eq!(s.ts(), 2);
    assert_eq!(s.view, ViewMode::Material);

    execute(&mut s, "textureSet.select", &json!({"ts": 0})).unwrap();
    execute(&mut s, "viewport.view", &json!({"mode": "user0"})).unwrap();
    execute(&mut s, "layer.select", &json!({"layer": layer_2.0, "toggle": true})).unwrap();
    assert_eq!(s.ts(), 2);
    assert_eq!(s.view, ViewMode::Material);

    execute(&mut s, "textureSet.select", &json!({"ts": 0})).unwrap();
    execute(&mut s, "viewport.view", &json!({"mode": "user0"})).unwrap();
    execute(&mut s, "layer.select", &json!({"layers": [layer_1.0]})).unwrap();
    assert_eq!(s.ts(), 1);
    assert_eq!(s.view, ViewMode::Channel(Channel::User0));

    execute(&mut s, "layer.select", &json!({"layers": [layer_2.0]})).unwrap();
    assert_eq!(s.ts(), 2);
    assert_eq!(s.view, ViewMode::Material);
}

#[test]
fn picking_a_layer_in_a_set_without_the_viewed_channel_returns_to_material_and_succeeds() {
    let shifted_sphere = |offset_x: f32| {
        let mut mesh = primitives::sphere(0.8, 32, 16);
        for position in &mut mesh.positions {
            position.x += offset_x;
        }
        mesh
    };
    let mut mesh = shifted_sphere(-2.5);
    mesh.append(&shifted_sphere(0.0));
    mesh.append(&shifted_sphere(2.5));
    let mut s = Session::new_project("t", mesh, "three-spheres", None, 128).unwrap();
    assert_eq!(s.set_count(), 3);
    s.viewport = Vec2::splat(400.0);
    s.camera.yaw = 0.0;
    s.camera.pitch = 0.0;

    // Sets 0 and 1 have User0; set 2 does not
    for ts in [0, 1] {
        execute(&mut s, "textureSet.channel.add", &json!({"ts": ts, "channel": "user0"})).unwrap();
    }
    let add_fill = |s: &mut Session, ts: usize, color: [f32; 3]| -> LayerId {
        execute(s, "textureSet.select", &json!({"ts": ts})).unwrap();
        let reply = execute(s, "layer.add.fill", &json!({"color": color})).unwrap();
        LayerId(reply["layer"].as_u64().unwrap())
    };
    let _fill_0 = add_fill(&mut s, 0, [0.8, 0.2, 0.2]);
    let fill_1 = add_fill(&mut s, 1, [0.2, 0.8, 0.2]);
    let fill_2 = add_fill(&mut s, 2, [0.2, 0.2, 0.8]);
    s.update();

    let hit_point = |target_ts: usize| {
        (0..400)
            .step_by(8)
            .flat_map(|y| (0..400).step_by(8).map(move |x| Vec2::new(x as f32, y as f32)))
            .find(|&point| {
                s.texel_under(point, s.viewport).is_some_and(|(ts, (x, y))| {
                    let gbuf = &s.caches[ts].gbuf;
                    ts == target_ts && gbuf.surface(&s.mesh, (y * gbuf.width + x) as usize).is_some()
                })
            })
            .expect("a covered texel of the target texture set")
    };
    let point_1 = hit_point(1);
    let point_2 = hit_point(2);

    // Picking into set 1 (which has User0) keeps the User0 view
    execute(&mut s, "textureSet.select", &json!({"ts": 0})).unwrap();
    execute(&mut s, "viewport.view", &json!({"mode": "user0"})).unwrap();
    let picked_1 = execute(&mut s, "layer.pickAt", &json!({"x": point_1.x, "y": point_1.y})).unwrap();
    assert_eq!(picked_1["layer"].as_u64(), Some(fill_1.0));
    assert_eq!(s.ts(), 1);
    assert_eq!(s.selected_layer(), Some(fill_1));
    assert_eq!(s.view, ViewMode::Channel(Channel::User0));

    // Picking into set 2 (which lacks User0) falls back to Material and succeeds
    let listed_2 = execute(&mut s, "layer.layersAt", &json!({"x": point_2.x, "y": point_2.y})).unwrap();
    assert_eq!(listed_2["layers"][0]["layer"].as_u64(), Some(fill_2.0));
    let picked_2 = execute(&mut s, "layer.pickAt", &json!({"x": point_2.x, "y": point_2.y})).unwrap();
    assert_eq!(picked_2["layer"].as_u64(), Some(fill_2.0));
    assert_eq!(s.ts(), 2);
    assert_eq!(s.selected_layer(), Some(fill_2));
    assert_eq!(s.view, ViewMode::Material);

    // A failed cross-set pick into set 2 leaves the active set and channel view unchanged
    execute(&mut s, "textureSet.select", &json!({"ts": 0})).unwrap();
    execute(&mut s, "viewport.view", &json!({"mode": "user0"})).unwrap();
    let rejected = execute(&mut s, "layer.pickAt", &json!({"x": point_2.x, "y": point_2.y, "layer": fill_1.0}));
    assert!(rejected.is_err());
    assert_eq!(s.ts(), 0);
    assert_eq!(s.view, ViewMode::Channel(Channel::User0));
}

#[test]
fn channel_view_rgba_accepts_uv_atlas_extents_above_max_resolution() {
    let mut mesh = primitives::udim_plane();
    mesh.append(&primitives::plane(2.0, 1));
    let mut s = Session::new_project("t", mesh, "udim-and-plane", None, MIN_RESOLUTION).unwrap();
    assert_eq!(s.set_count(), 2);
    assert_eq!(s.doc.project.texture_sets[0].uv_tiles, [1001, 1002]);

    execute(&mut s, "textureSet.resolution", &json!({"ts": 0, "resolution": MAX_RESOLUTION, "height": MIN_RESOLUTION})).unwrap();
    execute(&mut s, "textureSet.channel.add", &json!({"ts": 0, "channel": "user0"})).unwrap();
    let extent = s.doc.project.texture_sets[0].size();
    assert!(extent.0 > MAX_RESOLUTION);
    assert_eq!(s.caches[0].size, extent);

    // Paint distinct User0 values in tile 1001 and beyond column MAX_RESOLUTION in tile 1002
    execute(&mut s, "tool.brush", &json!({"size": 0.5, "hardness": 100, "flow": 100})).unwrap();
    execute(&mut s, "tool.material", &json!({"channel": "user0", "solo": true, "value": 0.3})).unwrap();
    execute(&mut s, "tool.strokeUv", &json!({"points": [[0.25, 0.5]]})).unwrap();
    execute(&mut s, "tool.material", &json!({"channel": "user0", "solo": true, "value": 0.8})).unwrap();
    execute(&mut s, "tool.strokeUv", &json!({"points": [[0.75, 0.5]]})).unwrap();
    s.update();

    let atlas = s.channel_view_rgba(0, Channel::User0, extent).expect("a legal two-block atlas still has a channel view");
    assert_eq!(atlas.len(), extent.0 as usize * extent.1 as usize * 4);
    let pixel = |x: u32, y: u32| -> &[u8] {
        let offset = (y as usize * extent.0 as usize + x as usize) * 4;
        &atlas[offset..offset + 4]
    };
    let row = extent.1 / 2;
    let left = pixel(MAX_RESOLUTION / 2, row);
    let beyond_column = MAX_RESOLUTION + MAX_RESOLUTION / 2;
    assert!(beyond_column > MAX_RESOLUTION);
    let beyond = pixel(beyond_column, row);
    assert!(left[0] > 50 && left[0] < 120 && left[0] == left[1] && left[1] == left[2] && left[3] == 255, "tile 1001 painted gray: {left:?}");
    assert!(
        beyond[0] > 180 && beyond[0] == beyond[1] && beyond[1] == beyond[2] && beyond[3] == 255,
        "tile 1002 painted gray beyond MAX_RESOLUTION: {beyond:?}"
    );
    assert!(beyond[0] > left[0] + 60, "distinct painted values across tiles: left={left:?}, beyond={beyond:?}");
    assert_eq!(pixel(0, 0), &[0, 0, 0, 255]);

    // Extents beyond the requested set's own size (or zero) are still rejected
    assert!(s.channel_view_rgba(0, Channel::User0, (extent.0 + 1, extent.1)).is_none());
    assert!(s.channel_view_rgba(0, Channel::User0, (extent.0, extent.1 + 1)).is_none());
    assert!(s.channel_view_rgba(1, Channel::User0, extent).is_none(), "another set's smaller size caps its own view");
    assert!(s.channel_view_rgba(0, Channel::User0, (0, extent.1)).is_none());
    assert!(s.channel_view_rgba(0, Channel::User0, (extent.0, 0)).is_none());
}
