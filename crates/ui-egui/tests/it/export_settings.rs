//! Export textures › SETTINGS (texturecraft #671): Cancel going back to the settings the window opened with,
//! the dialog's close and Escape, an open list taking Escape first, the texture set list's menu, the
//! saved-settings rule, the two resets and the settings on a short narrow screen.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::state::ExportUi;

/// The Export textures window open on SETTINGS
fn harness() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(4);
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    h
}

fn click(h: &mut Harness<'_, TextureCraftApp>, label: &str) {
    h.get_all_by_label(label).last().unwrap_or_else(|| panic!("no {label}")).click();
    h.run_steps(4);
}

/// The list whose field shows `value`
fn list_showing<'a>(h: &'a Harness<'_, TextureCraftApp>, value: &str) -> egui_kittest::Node<'a> {
    h.get_all_by_role(egui::Role::ComboBox).find(|list| list.value().as_deref() == Some(value)).unwrap_or_else(|| panic!("no list at {value}"))
}

/// The list named `label`
fn list_named<'a>(h: &'a Harness<'_, TextureCraftApp>, label: &str) -> egui_kittest::Node<'a> {
    h.get_all_by_role(egui::Role::ComboBox).find(|list| list.accesskit_node().label().as_deref() == Some(label)).unwrap_or_else(|| panic!("no {label} list"))
}

/// Open the list whose field shows `value`
fn open_list(h: &mut Harness<'_, TextureCraftApp>, value: &str) {
    list_showing(h, value).click();
    h.run_steps(4);
}

/// How many nodes are labelled `label`
fn shown(h: &Harness<'_, TextureCraftApp>, label: &str) -> usize {
    h.query_all_by_label(label).count()
}

#[test]
fn split_export_fields_use_the_control_column_and_the_footer_ends_with_export() {
    let h = harness();
    let size = list_named(&h, "Size").rect();
    let fields = [
        (list_named(&h, "File type").rect(), list_named(&h, "Bit depth").rect()),
        (list_named(&h, "Padding").rect(), h.get_by_role_and_label(egui::Role::SpinButton, "Dilation (pixels)").rect()),
    ];
    for (primary, companion) in fields {
        assert!((primary.left() - size.left()).abs() < 3.0, "the first control starts at the shared column");
        assert!(primary.right() <= companion.left(), "the controls stay separate within the row");
        assert!(primary.right() > size.center().x, "the primary dropdown uses most of the control column");
        assert!(companion.right() <= size.right() + 3.0, "the companion fits within the column");
    }

    let [cancel, save, export] =
        ["Cancel", "Save settings", "Export"].map(|label| h.get_all_by_role_and_label(egui::Role::Button, label).next_back().unwrap().rect());
    assert!(cancel.right() <= save.left() && save.right() <= export.left(), "the primary action comes after Cancel and Save settings");
}

#[test]
fn cancel_undoes_the_changes_and_the_window_reopens_on_settings() {
    let mut h = harness();
    let before = h.state().ui.export.clone();
    let e = &mut h.state_mut().ui.export;
    e.size = 512;
    e.padding = "dilation".into();
    e.skip = vec![0];
    e.tab = 2;
    h.run_steps(3);
    click(&mut h, "Cancel");
    let app = h.state();
    assert!(!app.ui.windows.export);
    assert_eq!((app.ui.export.size, app.ui.export.padding.as_str(), app.ui.export.skip.as_slice()), (before.size, before.padding.as_str(), &[][..]));

    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    assert_eq!(h.state().ui.export.tab, 0, "the window reopens on SETTINGS");

    // Save settings keeps them
    h.state_mut().ui.export.size = 1024;
    h.run_steps(3);
    click(&mut h, "Save settings");
    assert!(!h.state().ui.windows.export);
    assert_eq!(h.state().ui.export.size, 1024);
}

#[test]
fn closing_or_escape_is_cancel() {
    for escape in [false, true] {
        let mut h = harness();
        let folder = std::path::PathBuf::from(r"\\studio\projects\textures");
        click(&mut h, "Browse output directory");
        // The folder pick is answered through the control channel, as a script does
        let ctx = h.ctx.clone();
        let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "ui.pick", &serde_json::json!({"folder": folder}));
        assert!(reply.get("error").is_none(), "{reply}");
        h.run_steps(4);
        assert_eq!(h.state().ui.export.dir, folder.to_string_lossy());

        h.state_mut().ui.export.size = 2048;
        h.run_steps(3);
        if escape {
            h.key_press(egui::Key::Escape);
        } else {
            h.get_by_role_and_label(egui::Role::Button, "Close").click();
        }
        h.run_steps(4);

        assert!(!h.state().ui.windows.export, "escape: {escape}");
        assert_eq!(h.state().ui.export.size, 0, "the opening settings are back (escape: {escape})");

        h.state_mut().ui.windows.export = true;
        h.run_steps(4);
        assert_eq!(h.state().ui.export.dir, folder.to_string_lossy(), "the chosen folder stays (escape: {escape})");
    }
}

#[test]
fn a_saved_legacy_preset_name_resolves_to_its_current_name() {
    let mut h = harness();
    h.state_mut().ui.export.preset = "Document channels + Normal + AO".into();
    h.run_steps(3);
    assert_eq!(h.state().ui.export.preset, "Document channels + Normal + AO (No Alpha)");
}

#[test]
fn the_resets_put_the_parameters_back() {
    // (button, whether it also clears the texture set ticks)
    for (button, clears_ticks) in [("Restore the default export parameters", false), ("Reset all", true)] {
        let mut h = harness();
        let e = &mut h.state_mut().ui.export;
        e.size = 4096;
        e.padding = "none".into();
        e.dilation = 4;
        e.usd_asset = true;
        e.materialx = true;
        e.shader_parameters = true;
        e.skip = vec![0];
        h.run_steps(3);
        click(&mut h, button);

        let defaults = ExportUi::default();
        let e = &h.state().ui.export;
        assert_eq!(e.size, defaults.size, "{button}: size");
        assert_eq!(e.padding, defaults.padding, "{button}: padding");
        assert_eq!(e.dilation, defaults.dilation, "{button}: dilation");
        assert!(!e.usd_asset && !e.materialx && !e.shader_parameters, "{button}: the extra files are unticked");
        if clears_ticks {
            assert!(e.skip.is_empty(), "{button}: the ticks are cleared");
            assert!(e.opened_with.is_some(), "{button}: Cancel still has the opening settings");
        } else {
            assert_eq!(e.skip, vec![0], "{button}: the texture set ticks are not parameters of the page");
        }
    }
}

#[test]
fn reset_all_sits_at_the_start_of_the_settings_footer() {
    let h = harness();
    let reset = h.get_by_role_and_label(egui::Role::Button, "Reset all").rect();
    // The window title also has an Export button. Select the one in the footer with Reset all.
    let mut exports =
        h.query_all_by_role_and_label(egui::Role::Button, "Export").map(|node| node.rect()).filter(|rect| rect.y_range().intersects(reset.y_range()));
    let export = exports.next().expect("Export in the settings footer");
    assert!(exports.next().is_none(), "one Export button in the footer");
    assert!(reset.left() < export.left(), "Reset all is at the left of the footer: {reset:?} / {export:?}");
}

#[test]
fn escape_in_an_open_list_closes_only_the_list() {
    let mut h = harness();
    let closed = shown(&h, "png");
    open_list(&mut h, "Based on output template");
    assert!(shown(&h, "png") > closed, "the file type list is open");

    h.key_press(egui::Key::Escape);
    h.run_steps(4);

    assert_eq!(shown(&h, "png"), closed, "the list closed");
    assert!(h.state().ui.windows.export, "the window stays open");
}

/// The light-edged boxes painted round `widget`, the tightest first
fn boxes(h: &Harness<'_, TextureCraftApp>, widget: egui::Rect) -> Vec<egui::epaint::RectShape> {
    fn collect(shape: &egui::Shape, widget: egui::Rect, found: &mut Vec<egui::epaint::RectShape>) {
        match shape {
            egui::Shape::Rect(rect) if rect.stroke.width > 0.0 && rect.stroke.color.a() > 0 && rect.rect.expand(1.0).contains_rect(widget) => {
                found.push(rect.clone());
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, widget, found)),
            egui::Shape::PaintChunk(shapes) => shapes.iter().for_each(|clipped| collect(&clipped.shape, widget, found)),
            _ => {}
        }
    }

    let mut found = Vec::new();
    h.output().shapes.iter().for_each(|clipped| collect(&clipped.shape, widget, &mut found));
    found.sort_by(|left, right| left.rect.area().total_cmp(&right.rect.area()));
    found
}

#[test]
fn an_open_template_list_stands_under_its_field_in_the_same_box() {
    let mut h = harness();
    let field = list_named(&h, "Output template").rect();
    list_named(&h, "Output template").click();
    h.run_steps(crate::REDRAW_FRAMES);

    let list = h.get_by_role_and_label(egui::Role::ListBox, "Output template").rect();
    let (field_box, list_box) = (boxes(&h, field).remove(0), boxes(&h, list).remove(0));
    assert_eq!(field_box.stroke.color, list_box.stroke.color, "the list has the edge of its field");
    assert_eq!(field_box.corner_radius, list_box.corner_radius, "and its corners");
    assert!((list_box.rect.top() - field_box.rect.bottom()).abs() < 1.0, "the list touches its field: {:?} / {:?}", field_box.rect, list_box.rect);
    assert!((list_box.rect.left() - field_box.rect.left()).abs() < 1.0, "and starts where it does");
    assert!((list_box.rect.right() - field_box.rect.right()).abs() < 1.0, "and ends where it does");
}

#[test]
fn the_set_list_menu_checks_unchecks_and_inverts() {
    let mut h = harness();
    let sets = h.state().session.set_count();
    assert!(sets >= 2, "the invert needs a texture set on each side");
    // The menu opens on one pass and its row is picked on a later one
    let pick = |h: &mut Harness<'_, TextureCraftApp>, row: &str| {
        h.get_by_role_and_label(egui::Role::Button, "Texture set list menu").click();
        h.run_steps(4);
        h.get_by_role_and_label(egui::Role::MenuItem, row).click();
        h.run_steps(4);
    };

    pick(&mut h, "Uncheck all");
    assert_eq!(h.state().ui.export.skip.len(), sets, "every texture set is left out");

    pick(&mut h, "Invert all");
    assert!(h.state().ui.export.skip.is_empty(), "inverting none ticked ticks every set");

    h.state_mut().ui.export.skip = vec![0];
    h.run_steps(3);
    pick(&mut h, "Invert all");
    let skip = h.state().ui.export.skip.clone();
    assert!(!skip.contains(&0) && skip.len() == sets - 1, "the invert leaves out the others: {skip:?}");

    pick(&mut h, "Check all");
    assert!(h.state().ui.export.skip.is_empty(), "every texture set is ticked");
}

#[test]
fn on_a_short_narrow_screen_the_settings_scroll_and_the_footer_stays_in_view() {
    let screen = egui::vec2(800.0, 480.0);
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(screen)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(4);
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    let room = egui::Rect::from_min_size(egui::Pos2::ZERO, screen);
    let button = |h: &Harness<'_, TextureCraftApp>, label: &str| {
        h.get_all_by_role(egui::Role::Button)
            .filter(|button| button.accesskit_node().label().as_deref() == Some(label))
            .map(|button| button.rect())
            .next_back()
            .unwrap_or_else(|| panic!("no {label} button"))
    };
    for label in ["Cancel", "Export"] {
        assert!(room.contains_rect(button(&h, label)), "{label} is in view");
    }

    // The last setting and the right end of the Size list scroll into the window, above the footer
    list_named(&h, "Color space").scroll_to_me();
    h.run_steps(4);
    let color_space = list_named(&h, "Color space").rect();
    let export = button(&h, "Export");
    assert!(room.contains_rect(export), "the footer stays in view: {export:?}");
    assert!(color_space.max.y <= export.min.y, "Color space {color_space:?} is above the footer {export:?}");

    list_showing(&h, "Based on each Texture Set's size").scroll_to_me();
    h.run_steps(4);
    let size = list_showing(&h, "Based on each Texture Set's size").rect();
    assert!(size.max.x <= room.max.x, "the Size list's right end is in the window: {size:?}");
}
