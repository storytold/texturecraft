//! The Texture Sets list menu and the channel manager, from pointer clicks to the resulting fields and project channels.

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use texturecraft_engine::Session;
use texturecraft_engine::core::Channel;
use texturecraft_engine::geom::primitives;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::menus;

use crate::{SETTLE_FRAMES, click_at, click_widget};

fn tiled_project() -> Harness<'static, TextureCraftApp> {
    let mesh = primitives::builtin("udim_plane").unwrap();
    let session = Session::new_project("Texture sets", mesh, "builtin:udim_plane", None, 128).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 2400.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|context| TextureCraftApp::new(context, session));
    harness.run_steps(SETTLE_FRAMES);
    harness
}

#[test]
fn the_size_column_menu_hides_and_restores_the_set_and_tile_fields() {
    let mut harness = tiled_project();
    let set = &harness.state().session.doc.project.texture_sets[0];
    let set_size = format!("Size of {}", set.name);
    let tile = format!("UV tile {}", set.uv_tiles[0]);
    let tile_size = format!("{tile} resolution");

    let check_fields = |h: &Harness<'_, TextureCraftApp>, visible: bool| {
        h.get_by_role_and_label(Role::TreeItem, &tile);
        for label in [&set_size, &tile_size] {
            assert_eq!(h.query_by_label(label).is_some(), visible, "{label}");
        }
    };
    check_fields(&harness, true);
    for (item, visible) in [("Hide Size Column", false), ("Show Size Column", true)] {
        click_widget(&mut harness, Role::Button, "Texture set list settings");
        let at = harness.get_by_label(item).rect().center();
        click_at(&mut harness, at);
        check_fields(&harness, visible);
    }
}

#[test]
fn applying_none_in_base_removes_metallic_and_preserves_the_other_channels() {
    let mut harness = tiled_project();
    let ctx = harness.ctx.clone();
    menus::invoke(harness.state_mut(), &ctx, "ui.view.textureSetSettings");
    harness.run_steps(SETTLE_FRAMES);
    let before = &harness.state().session.doc.project.texture_sets[0];
    assert!(before.has_channel(Channel::Metallic) && before.has_channel(Channel::Height));
    let expected: Vec<_> = before.channels.iter().map(|(channel, _)| *channel).filter(|channel| *channel != Channel::Metallic).collect();

    click_widget(&mut harness, Role::Button, "Add or remove channels");
    harness.run_steps(4);
    let none = harness.get_by_role_and_label(Role::Group, "Base").get_by_role_and_label(Role::Button, "None").rect().center();
    click_at(&mut harness, none);
    click_widget(&mut harness, Role::Button, "Apply");

    let after = &harness.state().session.doc.project.texture_sets[0];
    let actual: Vec<_> = after.channels.iter().map(|(channel, _)| *channel).collect();
    assert_eq!(actual, expected);
}
