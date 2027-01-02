//! The Assets panel: the type row, breadcrumb, side panes and saved searches

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, HarnessBuilder};
use texturecraft_engine::brush_preset_cmds::UserBrush;
use texturecraft_engine::materials::{MATERIALS, SmartMaterial};
use texturecraft_engine::smart_masks::SMART_MASKS;
use texturecraft_ui_egui::TextureCraftApp;

use crate::tooltip_support::{paints, rest_until_tooltip, with_fades};

/// The reference's capture window
const REFERENCE_WINDOW: egui::Vec2 = egui::vec2(1920.0, 1032.0);
/// The types' positions in the shelf's type row (its table is crate-private)
const MATERIALS_TYPE: usize = 0;
const SMART_MASKS_TYPE: usize = 2;
const BRUSHES_TYPE: usize = 4;
/// The type row with no type picked: every type shows
const EVERY_TYPE: usize = 8;

/// The sample project with the shelf on the Materials type
fn shelf(size: egui::Vec2) -> Harness<'static, TextureCraftApp> {
    shelf_from(Harness::builder().with_size(size))
}

fn shelf_from(builder: HarnessBuilder<TextureCraftApp>) -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = builder.with_context_setup(texturecraft_ui_egui::framework::install_headless).build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = MATERIALS_TYPE;
    harness.run_steps(4);
    harness
}

/// The plain materials in the grid's order (by name)
fn plain_materials() -> Vec<&'static SmartMaterial> {
    let mut plain: Vec<_> = MATERIALS.iter().filter(|material| !material.smart).collect();
    plain.sort_by_key(|material| material.label.to_lowercase());
    plain
}

/// A clickable node labelled `label` (its tooltip, once shown, has the same label)
fn button<'a>(harness: &'a Harness<'_, TextureCraftApp>, label: &'a str) -> egui_kittest::Node<'a> {
    harness.get_all_by_label(label).next().unwrap_or_else(|| panic!("no {label}"))
}

#[test]
fn the_search_narrows_the_picked_type_and_greys_types_without_matches() {
    let mut harness = shelf(REFERENCE_WINDOW);
    let material = plain_materials().into_iter().find(|material| material.label.to_lowercase().contains("rust")).unwrap();
    let mask = SMART_MASKS.iter().find(|mask| mask.label.to_lowercase().contains("rust")).unwrap();
    harness.state_mut().ui.shelf_filter = "rust".into();
    harness.state_mut().ui.shelf_tab = SMART_MASKS_TYPE;
    harness.run_steps(3);

    assert!(harness.query_by_label(mask.label).is_some(), "the matching mask shows");
    assert!(harness.query_by_label(material.label).is_none(), "a matching material of another type does not");
    assert!(button(&harness, "Environments").accesskit_node().is_disabled(), "no environment matches");
    assert!(!button(&harness, "Materials").accesskit_node().is_disabled());

    button(&harness, "Materials").click();
    harness.run_steps(3);
    assert_eq!(harness.state().ui.shelf_filter, "rust", "picking a type keeps the search");
    assert!(harness.query_by_label(material.label).is_some());
}

#[test]
fn escape_clears_the_shelf_search_and_the_clear_button_remains_available() {
    let mut harness = shelf(REFERENCE_WINDOW);
    harness.state_mut().ui.shelf_filter = "rust".into();
    harness.run_steps(3);

    assert!(harness.query_by_role_and_label(egui::Role::Button, "Clear search").is_some(), "the explicit clear button remains available");
    harness.get_by_role_and_label(egui::Role::TextInput, "Search").click();
    harness.run_steps(2);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);

    assert!(harness.state().ui.shelf_filter.is_empty(), "Escape clears the typed search");

    harness.state_mut().ui.shelf_filter = "rust".into();
    harness.run_steps(3);
    harness.get_by_role_and_label(egui::Role::Button, "Clear search").click();
    harness.run_steps(3);
    assert!(harness.state().ui.shelf_filter.is_empty(), "the external clear button still clears the search");
}

#[test]
fn unavailable_project_images_do_not_make_textures_match() {
    let mut harness = shelf(REFERENCE_WINDOW);
    harness.state_mut().session.doc.resources.insert("unavailable-preview.png".into(), vec![0].into());
    harness.state_mut().ui.shelf_filter = "unavailable-preview.png".into();
    harness.run_steps(3);

    assert!(button(&harness, "Textures").accesskit_node().is_disabled());
    assert!(harness.query_by_label("unavailable-preview.png").is_none());
}

fn assert_asset_icons_are_painted(harness: &Harness<'_, TextureCraftApp>, labels: &[&str]) {
    let buttons: Vec<_> = labels.iter().map(|label| button(harness, label).rect()).collect();
    let output = harness.output();
    // Craft's catalog icons snap to whole pixels before painting
    let center_tolerance_points = 1.0 / output.pixels_per_point;
    let mut paint: Vec<_> = output.shapes.iter().map(|shape| (&shape.shape, shape.clip_rect, shape.transform_after_tessellation)).collect();
    let mut drawn = vec![None; labels.len()];

    while let Some((shape, clip, transform)) = paint.pop() {
        match shape {
            egui::Shape::Vec(children) => paint.extend(children.iter().map(|shape| (shape, clip, transform))),
            egui::Shape::PaintChunk(children) => paint.extend(
                children.iter().map(|child| (&child.shape, clip.intersect(transform * child.clip_rect), transform * child.transform_after_tessellation)),
            ),
            // The icon atlas draws an inked quad. The segment face, edge and text do not use this texture.
            egui::Shape::Mesh(mesh)
                if mesh.texture_id != egui::TextureId::default()
                    && mesh.vertices.len() == 4
                    && mesh.indices.len() == 6
                    && mesh.vertices.iter().any(|vertex| vertex.color.a() > 0) =>
            {
                let bounds = transform * shape.visual_bounding_rect();
                if !bounds.is_positive() || !clip.contains_rect(bounds) {
                    continue;
                }

                for (button, icon) in buttons.iter().zip(&mut drawn) {
                    let center_offset = (bounds.center() - button.center()).abs().max_elem();
                    if button.contains_rect(bounds)
                        && bounds.width() < button.width()
                        && bounds.height() < button.height()
                        && center_offset <= center_tolerance_points
                    {
                        let mut uv = egui::Rect::NOTHING;
                        for vertex in &mesh.vertices {
                            uv.extend_with(vertex.uv);
                        }
                        *icon = Some((mesh.texture_id, uv));
                    }
                }
            }
            _ => {}
        }
    }

    for (index, label) in labels.iter().enumerate() {
        let icon = drawn[index].unwrap_or_else(|| panic!("the {label} control must paint a visible icon"));
        assert!(!drawn[..index].contains(&Some(icon)), "the {label} icon must not reuse another control's atlas region");
    }
}

#[test]
fn narrow_assets_panel_keeps_type_filters_and_footer_actions_visible() {
    let types = ["Materials", "Smart materials", "Smart masks", "Filters", "Brushes", "Alphas", "Textures", "Environments"];
    let mut reference = shelf(REFERENCE_WINDOW);
    reference.state_mut().ui.shelf_tab = EVERY_TYPE;
    reference.run_steps(3);
    assert_asset_icons_are_painted(&reference, &["Smart materials", "Smart masks", "Alphas", "Import resources..."]);
    let view = button(&reference, "Thumbnail size").rect();
    let panel = reference.get_by_role_and_label(egui::Role::TabPanel, "Assets").rect();
    for (index, kind) in types.into_iter().enumerate() {
        let toggle = reference.get_by_role_and_label(egui::Role::RadioButton, kind);
        let filter = toggle.rect();
        assert!(filter.is_positive() && panel.contains_rect(filter), "{kind} stays within the Assets panel");
        assert!(filter.right() <= view.left(), "the size control follows the {kind} filter");
        assert!(filter.top() < view.bottom() && view.top() < filter.bottom(), "{kind} shares the size control's row at the reference width");
        assert!(!toggle.accesskit_node().is_disabled(), "the {kind} fixture has available assets");
        toggle.click();
        reference.run_steps(3);
        assert_eq!(reference.state().ui.shelf_tab, index, "the visible {kind} filter selects its type");
    }
    assert!(reference.query_by_label("Fonts").is_none(), "only the supported types appear in the filter strip");
    let actions = ["Saved searches", "Filter by path", "Refresh", "Reset query", "New Assets panel", "Import resources..."];
    for pair in actions.windows(2) {
        let first = button(&reference, pair[0]).rect();
        let second = button(&reference, pair[1]).rect();
        assert!(first.right() <= second.left(), "{} appears before {} in the reference footer", pair[0], pair[1]);
    }
    for action in actions {
        let bounds = button(&reference, action).rect();
        assert!(bounds.is_positive() && panel.contains_rect(bounds), "{action} stays within the reference Assets footer");
    }
    assert!(button(&reference, "Filter by path").rect().left() < panel.center().x);
    assert!(button(&reference, "Refresh").rect().right() > panel.center().x);

    let mut harness = shelf(egui::vec2(1000.0, 700.0));
    assert_asset_icons_are_painted(&harness, &["Filter by type", "Thumbnail size", "Import resources..."]);
    let panel = harness.get_by_role_and_label(egui::Role::TabPanel, "Assets").rect();
    let picker = harness.get_by_role_and_label(egui::Role::Button, "Filter by type");
    let filter_bounds = picker.rect();
    let size_bounds = button(&harness, "Thumbnail size").rect();
    assert!(panel.contains_rect(filter_bounds) && panel.contains_rect(size_bounds), "both controls stay within the narrow Assets panel");
    assert!(filter_bounds.right() <= size_bounds.left(), "thumbnail size follows the narrow picker");
    assert!(filter_bounds.top() < size_bounds.bottom() && size_bounds.top() < filter_bounds.bottom(), "filter and size share one row");
    assert!(harness.query_by_role_and_label(egui::Role::RadioButton, "Smart masks").is_none(), "filters are in the picker at the narrow width");

    harness.state_mut().ui.shelf_tab = EVERY_TYPE;
    harness.run_steps(3);
    for (index, kind) in types.into_iter().enumerate() {
        harness.get_by_role_and_label(egui::Role::Button, "Filter by type").click();
        harness.run_steps(3);
        let option = harness.get_by_role_and_label(egui::Role::MenuItemRadio, kind);
        assert!(!option.accesskit_node().is_disabled(), "the {kind} filter is reachable in the picker");
        let bounds = option.rect();
        assert!(bounds.is_positive() && harness.ctx.content_rect().contains_rect(bounds), "{kind} stays visible in the picker");
        assert!(harness.query_by_role_and_label(egui::Role::MenuItemRadio, "Fonts").is_none(), "the picker lists only the supported types");
        option.click();
        harness.run_steps(3);
        assert_eq!(harness.state().ui.shelf_tab, index, "the narrow {kind} option selects its type");
    }

    harness.get_by_role_and_label(egui::Role::Button, "Filter by type").click();
    harness.run_steps(3);
    harness.get_by_role_and_label(egui::Role::MenuItemRadio, "Show all").click();
    harness.run_steps(3);
    assert_eq!(harness.state().ui.shelf_tab, EVERY_TYPE, "Show all clears the type filter");

    for action in ["Saved searches", "Filter by path", "Import resources...", "New Assets panel", "Reset query", "Refresh"] {
        let footer_action = button(&harness, action);
        assert!(footer_action.rect().width() > 0.0, "the {action} footer action is visible");
        assert!(panel.contains_rect(footer_action.rect()), "the {action} footer action remains within the Assets panel");
    }
}

#[test]
fn assets_footer_survives_a_window_too_narrow_for_all_actions_on_one_row() {
    let harness = shelf(egui::vec2(380.0, 600.0));
    assert!(harness.query_by_role_and_label(egui::Role::TabPanel, "Assets").is_some());
}

#[test]
fn the_breadcrumb_level_menus_pick_a_library_then_a_folder() {
    let mut harness = shelf(REFERENCE_WINDOW);
    let material = plain_materials()[0].label;

    // Level 0 lists the libraries: the level button after the last crumb browses inside it
    button(&harness, "Browse inside All libraries").click();
    harness.run_steps(2);
    for library in ["Project", "Starter assets", "Your assets"] {
        assert!(harness.query_by_label(library).is_some(), "the level-0 menu offers {library}");
    }
    harness.get_all_by_label("Starter assets").last().unwrap().click();
    harness.run_steps(3);
    assert_eq!(harness.state().ui.shelf_path, ["starter"]);

    // Level 1 lists the folders inside the library
    button(&harness, "Browse inside Starter assets").click();
    harness.run_steps(2);
    harness.get_all_by_label("Brushes").last().unwrap().click();
    harness.run_steps(3);

    assert_eq!(harness.state().ui.shelf_path, ["starter", "Brushes"]);
    assert!(harness.query_by_label(material).is_none(), "the Brushes folder holds no material");
}

#[test]
fn the_thumbnail_size_menu_switches_to_the_list() {
    let mut harness = shelf(REFERENCE_WINDOW);
    let material = plain_materials()[0].label;
    let tile = harness.get_by_label(material).rect();

    button(&harness, "Thumbnail size").click();
    harness.run_steps(2);
    for label in ["Small", "Medium", "Large", "List"] {
        let choice = harness.get_by_role_and_label(egui::Role::MenuItemRadio, label);
        let selected = if label == "Medium" { egui::accesskit::Toggled::True } else { egui::accesskit::Toggled::False };
        assert_eq!(choice.accesskit_node().toggled(), Some(selected), "{label} reports whether it is the current size");
    }
    harness.get_by_role_and_label(egui::Role::MenuItemRadio, "List").click();
    harness.run_steps(3);

    assert_eq!(harness.state().ui.shelf_view, texturecraft_ui_egui::shelf_view::ShelfView::List);
    let row = harness.get_by_label(material).rect();
    assert!(row.width() > tile.width(), "a list row spans the grid, wider than the tile it replaces");
}

#[test]
fn asset_grid_elides_long_names_on_one_visible_line() {
    const TITLE: &str = "Aluminium Brushed";
    let harness = shelf(REFERENCE_WINDOW);
    let tile = crate::shelf_tile(&harness, TITLE).rect();

    let mut shapes: Vec<_> = harness.output().shapes.iter().map(|clipped| (clipped.clip_rect, &clipped.shape)).collect();
    let galley = loop {
        let (clip, shape) = shapes.pop().expect("the full accessible title has visible caption paint inside its tile");
        match shape {
            egui::Shape::Vec(children) => shapes.extend(children.iter().map(|shape| (clip, shape))),
            egui::Shape::Text(text) => {
                // Craft can shorten the layout job before handing it to egui.
                let painted = text.galley.text();
                let is_title = painted == TITLE || painted.strip_suffix('\u{2026}').is_some_and(|prefix| !prefix.is_empty() && TITLE.starts_with(prefix));
                let bounds = text.visual_bounding_rect();
                if is_title && bounds.is_positive() && tile.expand(1.0).contains_rect(bounds) && clip.contains_rect(bounds) {
                    break &text.galley;
                }
            }
            _ => {}
        }
    };

    assert_eq!(galley.rows.len(), 1, "the grid caption paints on one row");
    let visible = galley.rows[0].row.text();
    let prefix = visible.strip_suffix('\u{2026}').expect("the visible row ends with an ellipsis");
    assert!(!prefix.is_empty() && prefix != TITLE && TITLE.starts_with(prefix), "the ellipsis follows a shortened part of the accessible title");
}

#[test]
fn the_thumbnail_size_tooltip_goes_in_the_frame_the_pointer_leaves_or_presses() {
    const LABEL: &str = "Thumbnail size";

    // Frames shorter than a fade, so one that fades out still paints in the next
    let mut harness = shelf_from(Harness::builder().with_size(REFERENCE_WINDOW).with_step_dt(1.0 / 60.0));
    with_fades(&mut harness);
    let at = button(&harness, LABEL).rect().center();
    let elsewhere = harness.ctx.content_rect().center();

    rest_until_tooltip(&mut harness, at, LABEL);
    harness.hover_at(elsewhere);
    harness.step();
    assert!(!paints(&harness, LABEL), "the pointer left");

    rest_until_tooltip(&mut harness, at, LABEL);
    harness.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    harness.step();
    assert!(!paints(&harness, LABEL), "the press opens the menu in its place");
}

#[test]
fn a_saved_search_restores_its_query() {
    let mut harness = shelf(REFERENCE_WINDOW);
    button(&harness, "Saved searches").click();
    harness.state_mut().ui.shelf_filter = "rust".into();
    harness.run_steps(3);

    button(&harness, "Save the current search").click();
    harness.run_steps(2);
    assert_eq!(harness.state().ui.shelf_saved_searches.len(), 1);
    harness.state_mut().ui.shelf_filter.clear();
    harness.run_steps(2);

    harness.get_by_label("rust").click();
    harness.run_steps(2);
    assert_eq!(harness.state().ui.shelf_filter, "rust");

    harness.get_by_label("rust").click_secondary();
    harness.run_steps(2);
    // The context menu opens last, so its Delete is the newest node with that label
    harness.get_all_by_label("Delete").last().unwrap().click();
    harness.run_steps(2);
    assert!(harness.state().ui.shelf_saved_searches.is_empty());
}

#[test]
fn brush_management_follows_the_shelf_type_folder_and_search() {
    let mut harness = shelf(REFERENCE_WINDOW);
    harness.state_mut().session.brush_presets.list.push(UserBrush { name: "Session brush".into(), brush: Default::default(), channels: None, file: None });
    harness.state_mut().ui.shelf_tab = BRUSHES_TYPE;
    harness.run_steps(3);

    assert!(harness.query_by_label("Save current brush").is_some());
    assert!(harness.query_by_role_and_label(egui::Role::List, "My brushes").is_some());

    harness.state_mut().ui.shelf_filter = "no matching brush".into();
    harness.run_steps(2);
    assert!(harness.query_by_label("Save current brush").is_none());

    harness.state_mut().ui.shelf_filter.clear();
    harness.state_mut().ui.shelf_path = vec!["starter".into(), "Brushes".into()];
    harness.run_steps(2);
    assert!(harness.query_by_label("Save current brush").is_none());

    harness.state_mut().ui.shelf_path = vec!["user".into(), "Brushes".into()];
    harness.run_steps(2);
    assert!(harness.query_by_label("Save current brush").is_some());

    harness.state_mut().ui.shelf_tab = MATERIALS_TYPE;
    harness.run_steps(2);
    assert!(harness.query_by_label("Save current brush").is_none());
}

/// The saved brush the My brushes list shows in the right-click test
const SAVED_BRUSH: &str = "Half size brush";

/// The My brushes row of `SAVED_BRUSH`
fn saved_brush_row<'a>(harness: &'a Harness<'_, TextureCraftApp>) -> egui_kittest::Node<'a> {
    let list = harness.get_by_role_and_label(egui::Role::List, "My brushes");
    list.get_all_by_label(SAVED_BRUSH).next().unwrap_or_else(|| panic!("no {SAVED_BRUSH} row"))
}

/// A right-click on a My brushes row opens the brush's menu and leaves the current brush as it was: only a primary
/// click loads a saved brush, as in production
#[test]
fn a_right_click_on_a_saved_brush_opens_its_menu_without_loading_it() {
    let mut harness = shelf(REFERENCE_WINDOW);
    let current = harness.state().session.tool.brush.clone();
    let mut saved = current.clone();
    saved.size = current.size * 0.5;
    harness.state_mut().session.brush_presets.list.push(UserBrush { name: SAVED_BRUSH.into(), brush: saved, channels: None, file: None });
    harness.state_mut().ui.shelf_tab = BRUSHES_TYPE;
    harness.run_steps(3);

    saved_brush_row(&harness).click_secondary();
    harness.run_steps(3);
    assert!(harness.query_by_label("Replace with the current brush").is_some(), "the right-click opens the brush's menu");
    assert_eq!(harness.state().session.tool.brush, current, "the right-click loads no brush");

    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    saved_brush_row(&harness).click();
    harness.run_steps(3);
    assert_ne!(harness.state().session.tool.brush, current, "a primary click loads the brush");
}

#[test]
fn saved_smart_materials_keep_their_type_pickable_in_your_assets() {
    let mut harness = shelf(REFERENCE_WINDOW);
    harness.state_mut().library = Some(vec![std::path::PathBuf::from("Mine.tcmat")]);
    harness.state_mut().ui.shelf_path = vec!["user".into()];
    harness.state_mut().ui.shelf_tab = BRUSHES_TYPE;
    harness.run_steps(3);

    assert!(!button(&harness, "Smart materials").accesskit_node().is_disabled(), "a saved smart material is in Your assets");
    assert!(button(&harness, "Materials").accesskit_node().is_disabled(), "no plain material is");
}

#[test]
fn the_favorites_search_shows_only_favorites_until_all_is_picked() {
    let plain = plain_materials();
    let (favorite, other) = (plain[1].label, plain[0].label);
    let mut harness = shelf(REFERENCE_WINDOW);
    // A saved brush, so the My brushes list has a row: a list with none shows nothing
    harness.state_mut().session.brush_presets.list.push(UserBrush { name: "Session brush".into(), brush: Default::default(), channels: None, file: None });
    harness.state_mut().ui.shelf_panes.saved_searches = true;
    harness.run_steps(3);
    crate::shelf_tile(&harness, favorite).click_secondary();
    harness.run_steps(3);
    button(&harness, "Add to favorites").click();
    harness.run_steps(3);

    button(&harness, "Favorites").click();
    harness.run_steps(3);

    assert!(crate::query_shelf_tile(&harness, favorite).is_some(), "the favorite shows");
    assert!(crate::query_shelf_tile(&harness, other).is_none(), "an asset that is no favorite is hidden");
    assert!(harness.query_by_role_and_label(egui::Role::List, "My brushes").is_none(), "the saved brushes list is no favorite either");

    button(&harness, "All").click();
    harness.run_steps(3);

    assert!(crate::query_shelf_tile(&harness, other).is_some(), "All shows every asset again");

    // The saved brushes list is under every type's tiles, in the grid's scroll: content out of view does not run, so the
    // user scrolls down to it
    let at = crate::shelf_tile(&harness, other).rect().center();
    harness.hover_at(at);
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -100_000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(12);
    assert!(harness.query_by_role_and_label(egui::Role::List, "My brushes").is_some(), "All shows the saved brushes list again");
}

/// The shelf on the Materials type with the first plain material made a favorite through its menu
fn shelf_with_a_favorite(session: texturecraft_engine::Session) -> Harness<'static, TextureCraftApp> {
    let favorite = plain_materials()[0].label;
    let mut harness = Harness::builder()
        .with_size(REFERENCE_WINDOW)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = MATERIALS_TYPE;
    harness.run_steps(4);
    button(&harness, favorite).click_secondary();
    harness.run_steps(3);
    button(&harness, "Add to favorites").click();
    harness.run_steps(3);
    harness
}

#[test]
fn a_search_saved_under_favorites_shows_only_favorites_again() {
    let mut harness = shelf_with_a_favorite(texturecraft_engine::sample_session(256, 64).unwrap());
    harness.state_mut().ui.shelf_panes.saved_searches = true;
    harness.run_steps(3);
    button(&harness, "Favorites").click();
    harness.run_steps(3);
    button(&harness, "Save the current search").click();
    harness.run_steps(2);
    button(&harness, "All").click();
    harness.run_steps(3);

    // The saved search lists below the fixed Favorites row, under the same name
    harness.get_all_by_label("Favorites").last().unwrap().click();
    harness.run_steps(3);

    assert_eq!(harness.state().ui.shelf_saved_searches.len(), 1);
    assert!(harness.state().ui.shelf_favorites_only, "the saved search shows only favorites, as when it was saved");
}

#[test]
fn hiding_non_applicable_folders_under_favorites_hides_the_folders_of_other_assets() {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let png = texturecraft_engine::formats::gray16_png(1, 1, [0.5].into_iter()).unwrap();
    session.import_resource_bytes("photo.png", png).unwrap();
    let mut harness = shelf_with_a_favorite(session);
    harness.state_mut().ui.shelf_tab = EVERY_TYPE;
    harness.state_mut().ui.shelf_favorites_only = true;
    harness.state_mut().ui.shelf_panes.filter_by_path = true;
    harness.state_mut().ui.shelf_panes.hide_non_applicable = true;
    harness.run_steps(4);

    assert!(harness.query_by_label("Starter assets").is_some(), "the favorite's library shows");
    assert!(harness.query_by_label("Project").is_none(), "the project image is no favorite, so its library hides");
}

#[test]
fn the_search_clear_and_library_chevron_buttons_paint_visible_icons() {
    let mut harness = shelf(REFERENCE_WINDOW);
    harness.state_mut().ui.prefs.language = "en".into();
    harness.state_mut().ui.shelf_filter = "rust".into();
    harness.run_steps(4);

    let labels = ["Clear search", "Browse inside All libraries"];
    let buttons = labels.map(|label| harness.get_by_role_and_label(egui::Role::Button, label).rect());
    let mut paint: Vec<_> = harness.output().shapes.iter().map(|s| (&s.shape, s.clip_rect, s.transform_after_tessellation)).collect();
    let mut drawn = [false; 2];
    while let Some((shape, clip, transform)) = paint.pop() {
        match shape {
            egui::Shape::Vec(children) => paint.extend(children.iter().map(|shape| (shape, clip, transform))),
            egui::Shape::PaintChunk(children) => {
                paint.extend(children.iter().map(|s| (&s.shape, clip.intersect(transform * s.clip_rect), transform * s.transform_after_tessellation)))
            }
            egui::Shape::Mesh(mesh)
                if mesh.texture_id != egui::TextureId::default() && mesh.vertices.len() == 4 && mesh.vertices.iter().any(|vertex| vertex.color.a() > 0) =>
            {
                let bounds = transform * shape.visual_bounding_rect();
                for (slot, button) in drawn.iter_mut().zip(buttons) {
                    *slot |= bounds.is_positive() && clip.contains_rect(bounds) && button.contains_rect(bounds);
                }
            }
            _ => {}
        }
    }
    for (label, present) in labels.into_iter().zip(drawn) {
        assert!(present, "{label} is accessible and must also paint its icon");
    }
}
