//! The look of the menus: neutral highlights instead of the accent, rows taller than the panels' controls, no fade on closing

use egui::accesskit::Role;
use egui::{Color32, Rect, Shape};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::docking::{Dock, Panel};
use texturecraft_ui_egui::theme::{Accent, Brightness};

use crate::{BAKE_RESOLUTION, FRAME_SECONDS, SETTLE_FRAMES, STARTUP_FRAMES, TEXTURE_RESOLUTION, click_widget};

/// Room for the menu bar, an open menu and the docked panels
const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 1000.0);

/// How far a highlight's edges may lie from the row it fills, in points
const HIGHLIGHT_INSET: f32 = 6.0;

/// The least contrast of text on the surface under it (WCAG 2.2 AA)
const LEAST_TEXT_CONTRAST: f64 = 4.5;

/// The app in `accent` with the File menu open and the pointer on its Save row
fn file_menu_on_save(accent: Accent) -> Harness<'static, TextureCraftApp> {
    let mut harness = app();
    harness.state_mut().ui.prefs.accent = accent;
    harness.run_steps(SETTLE_FRAMES);

    click_widget(&mut harness, Role::MenuItem, "File");
    let save = menu_item(&harness, "Save");
    harness.hover_at(save.center());
    harness.run_steps(SETTLE_FRAMES);
    harness
}

fn menu_item(harness: &Harness<'_, TextureCraftApp>, label: &str) -> Rect {
    harness.get_by_role_and_label(Role::MenuItem, label).rect()
}

/// The colours painted over the whole of `widget` and no further than its edges
fn fills(harness: &Harness<'_, TextureCraftApp>, widget: Rect) -> Vec<Color32> {
    fn collect(shape: &Shape, widget: Rect, found: &mut Vec<Color32>) {
        match shape {
            Shape::Rect(rect) if rect.fill.a() > 0 => {
                let covers = rect.rect.expand(HIGHLIGHT_INSET).contains_rect(widget);
                if covers && widget.expand(HIGHLIGHT_INSET).contains_rect(rect.rect) {
                    found.push(rect.fill);
                }
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, widget, found)),
            Shape::PaintChunk(shapes) => shapes.iter().for_each(|clipped| collect(&clipped.shape, widget, found)),
            _ => {}
        }
    }

    let mut found = Vec::new();
    harness.output().shapes.iter().for_each(|clipped| collect(&clipped.shape, widget, &mut found));
    found
}

/// The texts the app paints, each with whether it is set in italics
fn painted_texts(harness: &Harness<'_, TextureCraftApp>) -> Vec<(String, bool)> {
    fn collect(shape: &Shape, found: &mut Vec<(String, bool)>) {
        match shape {
            Shape::Text(text) => {
                let italic = text.galley.job.sections.iter().any(|section| section.format.italics);
                found.push((text.galley.text().to_owned(), italic));
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, found)),
            Shape::PaintChunk(shapes) => shapes.iter().for_each(|clipped| collect(&clipped.shape, found)),
            _ => {}
        }
    }

    let mut found = Vec::new();
    harness.output().shapes.iter().for_each(|clipped| collect(&clipped.shape, &mut found));
    found
}

/// The painted text reading `text`, and whether it is in italics
pub(crate) fn painted(harness: &Harness<'_, TextureCraftApp>, text: &str) -> Option<bool> {
    painted_texts(harness).into_iter().find(|(shown, _)| shown == text).map(|(_, italic)| italic)
}

/// Frames for a menu to take the key that closes it and be gone, too few for a fade
const CLOSED_FRAMES: usize = 2;

/// Frames for an opening menu's fade to end
const OPENED_FRAMES: usize = 30;

/// Turns the interface's animations on, which the test harness leaves off, and opens the Add effect menu
fn open_animated(harness: &mut Harness<'_, TextureCraftApp>) {
    harness.ctx.all_styles_mut(|style| style.animation_time = egui::Style::default().animation_time);
    click_widget(harness, Role::Button, "Add effect");
    harness.run_steps(OPENED_FRAMES);
    assert!(painted(harness, "Anchor point").is_some(), "the menu is open");
}

/// The app at rest, in English
fn app() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_step_dt(FRAME_SECONDS)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    harness
}

/// Opens the view mode list of the first view
fn open_view_modes(harness: &mut Harness<'_, TextureCraftApp>) {
    let at = harness.get_all_by_role_and_label(Role::ComboBox, "View mode").next().expect("a view has a mode").rect().center();
    crate::click_at(harness, at);
}

#[test]
fn menu_headings_read_in_capitals_and_keep_their_name() {
    let mut harness = app();
    click_widget(&mut harness, Role::Button, "Add effect");

    assert!(painted(&harness, "ADD EFFECT").is_some(), "the menu's heading is painted in capitals");
    assert!(painted(&harness, "Add effect").is_none(), "and not as written");
    assert_eq!(harness.query_all_by_role_and_label(Role::Heading, "Add effect").count(), 1, "its accessible name stays as written");
}

#[test]
fn the_view_modes_group_titles_read_in_italics() {
    let mut harness = app();
    open_view_modes(&mut harness);

    assert_eq!(painted(&harness, "Lighting"), Some(true), "a group's title is in italics");
    assert_eq!(painted(&harness, "Base Color").or(painted(&harness, "Base color")), Some(false), "an option is upright");
}

#[test]
fn the_row_under_the_pointer_keeps_the_accent_out_and_the_open_title_stays_plain() {
    let copper = file_menu_on_save(Accent::Copper);
    let blue = file_menu_on_save(Accent::Blue);
    let shown = fills(&copper, menu_item(&copper, "Save"));

    assert!(!shown.is_empty(), "the row under the pointer is highlighted");
    assert_eq!(shown, fills(&blue, menu_item(&blue, "Save")), "its highlight is the same in every accent");
    for label in ["Save As", "File"] {
        assert!(fills(&copper, menu_item(&copper, label)).is_empty(), "{label} is not highlighted");
    }
}

#[test]
fn menu_rows_stand_taller_than_a_panels_buttons() {
    let harness = file_menu_on_save(Accent::default());

    let button = harness.get_by_role_and_label(Role::Button, "Remove layer").rect();
    let row = menu_item(&harness, "Save");
    assert!(row.height() > button.height(), "a menu row {row:?} is taller than a panel's button {button:?}");
}

#[test]
fn only_the_small_menus_keep_a_panels_row_height() {
    let file = menu_item(&file_menu_on_save(Accent::default()), "Save").height();

    let mut harness = app();
    click_widget(&mut harness, Role::Button, "Add effect");
    let effect = harness.get_all_by_role(Role::MenuItem).map(|row| row.rect()).next_back().expect("an effect to add").height();
    assert!(effect < file, "a panel button's menu has lower rows ({effect}) than the menu bar's ({file})");

    let mut harness = app();
    open_view_modes(&mut harness);
    let mode = harness.get_all_by_role(Role::ListBoxOption).map(|row| row.rect()).next().expect("a view mode").height();
    assert!((mode - file).abs() < 1.0, "the view mode's rows ({mode}) are as high as the menu bar's ({file})");
}

#[test]
fn the_current_row_of_a_list_follows_the_accent() {
    let current = |accent: Accent| {
        let mut harness = app();
        harness.state_mut().ui.prefs.accent = accent;
        harness.run_steps(SETTLE_FRAMES);
        open_view_modes(&mut harness);
        let row = harness
            .get_all_by_role(Role::ListBoxOption)
            .find(|row| row.accesskit_node().is_selected() == Some(true))
            .expect("the current view mode is marked")
            .rect();
        fills(&harness, row)
    };

    let copper = current(Accent::Copper);
    assert!(!copper.is_empty(), "the current row is filled");
    assert_ne!(copper, current(Accent::Blue), "with a tint of the accent");
}

#[test]
fn the_current_row_of_a_list_reads_in_every_brightness_and_accent() {
    use craft::theme::{Rgba, contrast_ratio};

    let mut harness = app();
    open_view_modes(&mut harness);
    for brightness in Brightness::ALL {
        for accent in Accent::ALL {
            harness.state_mut().ui.prefs.brightness = brightness;
            harness.state_mut().ui.prefs.accent = accent;
            harness.run_steps(SETTLE_FRAMES);

            let row = harness
                .get_all_by_role(Role::ListBoxOption)
                .find(|row| row.accesskit_node().is_selected() == Some(true))
                .expect("the list stays open on its current row")
                .rect();
            let fill = *fills(&harness, row).last().expect("the current row is filled");
            let ink = crate::output_templates::ink_in(&harness, row).expect("the current row shows its name");
            assert_eq!((fill.a(), ink.a()), (u8::MAX, u8::MAX), "{brightness:?} {accent:?}: both colours are opaque");
            let contrast = contrast_ratio(Rgba(ink.to_array()), Rgba(fill.to_array()));
            assert!(contrast >= LEAST_TEXT_CONTRAST, "{brightness:?} {accent:?}: {ink:?} on {fill:?} is {contrast:.2}:1");
        }
    }
}

#[test]
fn the_file_menus_exports_end_without_dots() {
    let harness = file_menu_on_save(Accent::default());

    for label in ["Export Textures", "Export Mesh"] {
        assert!(painted(&harness, label).is_some(), "{label} ends without dots");
        assert_eq!(harness.query_all_by_role_and_label(Role::MenuItem, label).count(), 1, "{label} is named as it reads");
    }
}

#[test]
fn a_closed_menu_leaves_nothing_painted() {
    let mut harness = app();
    open_animated(&mut harness);

    harness.key_press(egui::Key::Escape);
    harness.run_steps(CLOSED_FRAMES);
    assert!(painted(&harness, "Anchor point").is_none(), "nothing of the menu is left two frames after Escape");
}

/// Heights of the rows of the open menu that are in view: a menu taller than the window scrolls
fn menu_row_heights(harness: &Harness<'_, TextureCraftApp>) -> Vec<f32> {
    let bar = harness.get_by_role_and_label(Role::MenuItem, "File").rect();
    harness
        .get_all_by_role(Role::MenuItem)
        .map(|row| row.rect())
        .filter(|row| row.top() > bar.bottom())
        .map(|row| row.height())
        .filter(|height| *height > 0.0)
        .collect()
}

#[test]
fn a_rows_own_menu_is_large_in_layers_and_small_in_texture_sets() {
    let file = menu_item(&file_menu_on_save(Accent::default()), "Save").height();

    let mut layers = app();
    let selected = layers.state().session.selected_layer().expect("the sample selects a layer");
    let layer = layers.state().session.doc.project.layers[&selected].name.clone();
    crate::layer_row(&layers, &layer).click_secondary();
    layers.run_steps(SETTLE_FRAMES);
    let rows = menu_row_heights(&layers);
    assert!(!rows.is_empty() && rows.iter().all(|height| (height - file).abs() < 1.0), "a layer's menu has the menu bar's rows ({file}): {rows:?}");

    let mut sets = app();
    let set = sets.state().session.doc.project.texture_sets[0].name.clone();
    sets.get_by_role_and_label(Role::TreeItem, &set).click_secondary();
    sets.run_steps(SETTLE_FRAMES);
    let rows = menu_row_heights(&sets);
    assert!(!rows.is_empty() && rows.iter().all(|height| *height < file), "a texture set's menu has lower rows than the menu bar's ({file}): {rows:?}");
}

/// Layers in a window of its own over the view
fn with_floated_layers() -> Harness<'static, TextureCraftApp> {
    let mut harness = app();

    // Renderer Settings has no docked place, so it opens floating; Layers takes its window
    harness.state_mut().ui.dock.focus(Panel::Renderer);
    let saved = serde_json::to_string(&harness.state().ui.dock).unwrap();
    let swapped = saved.replace("\"Layers\"", "\"Swap\"").replace("\"Renderer\"", "\"Layers\"").replace("\"Swap\"", "\"Renderer\"");
    harness.state_mut().ui.dock = Dock::from_value(serde_json::from_str(&swapped).unwrap());
    harness.run_steps(STARTUP_FRAMES);
    assert!(harness.state().ui.dock.workspace().layout().floating.iter().any(|window| window.contains(&Panel::Layers)), "Layers floats");
    harness
}

#[test]
fn a_floated_panels_menu_looks_and_closes_as_a_docked_ones() {
    let mut docked = app();
    let mut floated = with_floated_layers();
    for harness in [&mut docked, &mut floated] {
        open_animated(harness);
    }
    assert_eq!(menu_row_heights(&floated), menu_row_heights(&docked), "the same rows in both places");

    floated.key_press(egui::Key::Escape);
    floated.run_steps(CLOSED_FRAMES);
    assert!(painted(&floated, "Anchor point").is_none(), "nothing of the menu is left two frames after Escape");
}
