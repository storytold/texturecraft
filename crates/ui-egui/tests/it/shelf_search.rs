//! The Assets panel's query: "No results" with Reset query, several types at once, and search words

use egui::{Event, Modifiers, PointerButton};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_engine::materials::MATERIALS;
use texturecraft_engine::smart_masks::SMART_MASKS;
use texturecraft_ui_egui::TextureCraftApp;

/// The types' positions in the shelf's type row (its table is crate-private)
const MATERIALS_TYPE: usize = 0;
const TEXTURES_TYPE: usize = 6;
/// A window wide enough for the full type row, and one whose Assets panel folds it into one button
const WIDE_WINDOW: egui::Vec2 = egui::vec2(1920.0, 1032.0);
const NARROW_WINDOW: egui::Vec2 = egui::vec2(1100.0, 1032.0);

fn shelf() -> Harness<'static, TextureCraftApp> {
    shelf_sized(egui::vec2(1600.0, 960.0))
}

fn shelf_sized(size: egui::Vec2) -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(size)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.run_steps(4);
    harness
}

/// Clicks the empty list's Reset query button: the one right under "No results" (the bottom bar has an icon button of that name too)
fn click_empty_list_reset(harness: &mut Harness<'_, TextureCraftApp>) {
    let message = harness.get_by_label("No results").rect();
    harness
        .query_all_by_role_and_label(egui::Role::Button, "Reset query")
        .filter(|node| node.rect().top() >= message.bottom())
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("a Reset query button under No results")
        .click();
    harness.run_steps(3);
}

/// A part of the query that can leave nothing listed: its name, and how it is set
type Narrowing = (&'static str, fn(&mut TextureCraftApp));

#[test]
fn no_results_shows_reset_and_reset_clears_every_part() {
    let narrowings: [Narrowing; 3] = [
        ("search", |app| app.ui.shelf_filter = "zzqx no such asset".into()),
        ("folder", |app| app.ui.shelf_path = vec!["starter".into(), "Brushes".into()]),
        ("favorites", |app| app.ui.shelf_favorites_only = true),
    ];
    for (part, narrow) in narrowings {
        let mut harness = shelf();
        assert!(harness.query_by_label("No results").is_none(), "{part}: the whole shelf lists assets");

        let app = harness.state_mut();
        narrow(app);
        app.ui.shelf_tab = TEXTURES_TYPE;
        harness.run_steps(3);

        assert!(harness.query_by_label("No results").is_some(), "{part}: an empty list says so");

        click_empty_list_reset(&mut harness);

        let ui = &harness.state().ui;
        assert!(
            ui.shelf_filter.is_empty() && ui.shelf_path.is_empty() && !ui.shelf_favorites_only,
            "{part}: Reset query clears the search, folder and Favorites"
        );
        assert_ne!(ui.shelf_tab, TEXTURES_TYPE, "{part}: Reset query shows every type again");
        assert!(harness.query_by_label("No results").is_none(), "{part}: the assets are listed again");
    }
}

/// The plain material and the smart mask that sort first by name, so both stay at the list's top
fn material_and_mask() -> (&'static str, &'static str) {
    let first = |labels: &mut dyn Iterator<Item = &'static str>| labels.min_by_key(|label| label.to_lowercase()).expect("a label");
    (first(&mut MATERIALS.iter().filter(|material| !material.smart).map(|material| material.label)), first(&mut SMART_MASKS.iter().map(|mask| mask.label)))
}

/// Clicks the node labelled `label` added last (a popup's entry is newer than a tile of that name) with `modifiers` held
fn click_with(harness: &mut Harness<'_, TextureCraftApp>, label: &str, modifiers: Modifiers) {
    let at = harness.get_all_by_label(label).last().unwrap_or_else(|| panic!("no {label}")).rect().center();
    harness.event(Event::PointerMoved(at));
    harness.event(Event::ModifiersChanged(modifiers));
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers });
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers });
    harness.run_steps(2);
    harness.event(Event::ModifiersChanged(Modifiers::NONE));
    harness.run_steps(2);
}

#[test]
fn ctrl_click_two_types() {
    let (material, mask) = material_and_mask();
    let mut harness = shelf_sized(WIDE_WINDOW);
    harness.state_mut().ui.shelf_tab = MATERIALS_TYPE;
    harness.run_steps(3);
    assert!(harness.query_by_label(mask).is_none(), "the Materials type alone hides smart masks");

    click_with(&mut harness, "Smart masks", Modifiers::COMMAND);
    assert!(harness.query_by_label(material).is_some() && harness.query_by_label(mask).is_some(), "Ctrl+click adds smart masks to materials");

    click_with(&mut harness, "Smart masks", Modifiers::NONE);
    assert!(harness.query_by_label(material).is_none() && harness.query_by_label(mask).is_some(), "a plain click shows that type alone");
}

#[test]
fn narrow_tick_list() {
    let (material, mask) = material_and_mask();
    let mut harness = shelf_sized(NARROW_WINDOW);
    harness.state_mut().ui.shelf_tab = MATERIALS_TYPE;
    harness.run_steps(3);
    click_with(&mut harness, "Filter by type", Modifiers::NONE);

    click_with(&mut harness, "Smart masks", Modifiers::NONE);
    assert!(harness.query_by_label("Show all").is_some(), "ticking keeps the list open");
    assert!(harness.query_by_label(material).is_some() && harness.query_by_label(mask).is_some(), "both ticked types show");

    click_with(&mut harness, "Materials", Modifiers::NONE);
    assert!(harness.query_by_label(material).is_none() && harness.query_by_label(mask).is_some(), "unticking Materials hides them");
    assert!(!harness.get_all_by_label("Show all").last().expect("Show all").accesskit_node().is_disabled(), "a ticked type can be shown with all");
}

/// Whether the Assets list shows a tile named `label` (tiles are buttons; the sample's "Steel" layer is a list item of that name)
fn tile_listed(harness: &Harness<'_, TextureCraftApp>, label: &str) -> bool {
    harness.query_all_by_role_and_label(egui::Role::Button, label).next().is_some()
}

#[test]
fn search_words_match_in_any_order_across_name_and_category_and_a_minus_word_leaves_out() {
    let material = MATERIALS
        .iter()
        .find(|material| !material.smart && !material.category.is_empty() && !material.label.to_lowercase().contains(&material.category.to_lowercase()))
        .expect("a material whose name does not hold its category");
    let category_word = material.category.split_whitespace().next().unwrap_or_default();
    let name_word = material.label.split_whitespace().last().unwrap_or_default();
    let mut harness = shelf_sized(WIDE_WINDOW);
    harness.state_mut().ui.shelf_tab = MATERIALS_TYPE;

    harness.state_mut().ui.shelf_filter = format!("{name_word} {category_word}");
    harness.run_steps(3);
    assert!(tile_listed(&harness, material.label), "a name word and a category word, in that order");

    harness.state_mut().ui.shelf_filter = format!("{category_word} {name_word}");
    harness.run_steps(3);
    assert!(tile_listed(&harness, material.label), "the same words the other way round");

    harness.state_mut().ui.shelf_filter = format!("{category_word} -{name_word}");
    harness.run_steps(3);
    assert!(!tile_listed(&harness, material.label), "-word leaves out what holds it");
}
