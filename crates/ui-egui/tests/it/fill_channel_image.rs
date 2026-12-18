//! A fill channel's source picker offers only the image resources that decoded

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use texturecraft_engine::core::{Channel, LayerId, LayerKind, Source};
use texturecraft_ui_egui::TextureCraftApp;

use crate::fill_support::click_node;

/// Opens the Roughness slot's source picker from the Material jump tab and types `search` into its search field, which has the focus
fn open_roughness_source_menu(harness: &mut Harness<'_, TextureCraftApp>, search: &str) {
    click_node(harness, egui::Role::Tab, "Material");
    harness.run_steps(3);
    click_node(harness, egui::Role::ComboBox, "Roughness");
    harness.run_steps(2);
    harness.event(egui::Event::Text(search.into()));
    harness.run_steps(2);
}

/// A resource that did not decode is not offered, since the commands that take an image refuse it.
#[test]
fn the_source_picker_offers_only_images_that_were_decoded() {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut png_bytes = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([90, 90, 90, 255])).write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png).unwrap();
    let name = session.import_resource_bytes("rough.png", png_bytes).unwrap();

    // Bytes that are not an image never reach the decoded images
    session.doc.resources.insert("broken.png".into(), std::sync::Arc::new(vec![1, 2, 3]));
    texturecraft_engine::execute(&mut session, "layer.add.fill", &json!({"roughness": 0.6})).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1400.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));

    // Use English so first-run locale does not change queried labels
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(4);

    // Both names match the search, so only the decoded one may show
    open_roughness_source_menu(&mut harness, "png");

    assert!(harness.query_by_label(&name).is_some(), "a decoded image is offered");
    assert!(harness.query_by_label("broken.png").is_none(), "an image that did not decode is not");
}

#[test]
fn two_picture_cards_expose_independent_size_attributes() {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([90, 90, 90, 255])).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
    let name = session.import_resource_bytes("shared.png", bytes).unwrap();
    let layer = texturecraft_engine::execute(&mut session, "layer.add.fill", &json!({})).unwrap()["layer"].as_u64().unwrap();
    for channel in ["baseColor", "roughness"] {
        texturecraft_engine::execute(&mut session, "layer.fill.set", &json!({"layer": layer, "channel": channel, "image": name})).unwrap();
    }
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1800.0, 2400.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(4);
    click_node(&mut harness, egui::Role::Tab, "Material");
    harness.run_steps(4);
    let first =
        harness.get_all_by_role_and_label(egui::Role::Button, "Attributes").map(|node| node.rect().center()).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    crate::filter_support::click_at(&mut harness, first);
    harness.run_steps(4);
    let second = harness
        .get_all_by_role_and_label(egui::Role::Button, "Attributes")
        .map(|node| node.rect().center())
        .filter(|point| point.y > first.y)
        .min_by(|a, b| a.y.total_cmp(&b.y))
        .unwrap();
    crate::filter_support::click_at(&mut harness, second);
    harness.run_steps(4);
    let sizes: Vec<_> = harness
        .query_all_by(|node| node.role() == egui::Role::Group && node.value().as_deref() == Some("4 \u{00d7} 4"))
        .map(|node| node.rect().center())
        .collect();
    assert_eq!(sizes.len(), 2, "both picture cards expose their size");
    assert_ne!(sizes[0], sizes[1], "each attribute has its own reachable node");
}

#[test]
fn tiled_picture_cards_keep_independent_tile_selections() {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut names = Vec::new();
    for side in [4, 8] {
        let mut bytes = Vec::new();
        image::RgbaImage::from_pixel(side, side, image::Rgba([90, 90, 90, 255]))
            .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        names.push(session.import_resource_bytes(&format!("tile-{side}.png"), bytes).unwrap());
    }
    let layer = texturecraft_engine::execute(&mut session, "layer.add.fill", &json!({})).unwrap()["layer"].as_u64().unwrap();
    let LayerKind::Fill(fill) = &mut session.doc.project.layer_mut(LayerId(layer)).unwrap().kind else { panic!("a fill layer") };
    let tiles = [(1001, names[0].clone()), (1002, names[1].clone())].into();
    let source = Source::ImageTiles { tiles, normal_format: Default::default() };
    fill.sources.insert(Channel::BaseColor, source.clone());
    fill.sources.insert(Channel::Roughness, source);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1800.0, 2400.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(4);
    click_node(&mut harness, egui::Role::Tab, "Material");
    let upper =
        harness.get_all_by_role_and_label(egui::Role::Button, "Attributes").map(|node| node.rect().center()).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    crate::filter_support::click_at(&mut harness, upper);
    harness.run_steps(4);
    let lower = harness
        .get_all_by_role_and_label(egui::Role::Button, "Attributes")
        .map(|node| node.rect().center())
        .filter(|point| point.y > upper.y)
        .min_by(|a, b| a.y.total_cmp(&b.y))
        .unwrap();
    crate::filter_support::click_at(&mut harness, lower);
    harness.run_steps(4);
    let first = harness.get_all_by_value("1001").map(|node| node.rect().center()).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    crate::filter_support::click_at(&mut harness, first);
    harness.run_steps(4);
    click_node(&mut harness, egui::Role::ListBoxOption, "1002");
    harness.run_steps(4);
    assert_eq!(harness.query_all_by(|node| node.role() == egui::Role::Group && node.value().as_deref() == Some("8 \u{00d7} 8")).count(), 1);
    assert_eq!(harness.query_all_by(|node| node.role() == egui::Role::Group && node.value().as_deref() == Some("4 \u{00d7} 4")).count(), 1);
}
