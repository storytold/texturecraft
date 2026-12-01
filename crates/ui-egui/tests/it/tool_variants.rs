//! The tool shelf's variant menus: opening them, picking a variant, and the button following the settings

use egui::accesskit::{Role, Toggled};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{By, NodeT, Queryable, by};
use serde_json::json;
use texturecraft_engine::Tool;
use texturecraft_engine::tool_variant::ToolVariant;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::state::Mode;

fn app_harness(tool: Tool) -> Harness<'static, TextureCraftApp> {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    session.tool.tool = tool;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|context| TextureCraftApp::new(context, session));
    harness.run_steps(4);
    harness
}

/// The shelf button named `name`, with or without its shortcut after it
fn shelf(name: &str) -> By<'_> {
    let named = move |label: &str| label == name || label.strip_prefix(name).is_some_and(|rest| rest.starts_with(" ("));
    by().role(Role::Button).predicate(move |node| node.label().is_some_and(|label| named(&label)))
}

fn shelf_button(harness: &Harness<'_, TextureCraftApp>, name: &str) -> Rect {
    harness.get(shelf(name)).rect()
}

/// The variant the shelf button of the tool named `tool` shows: its description for screen readers
fn shown_variant(harness: &Harness<'_, TextureCraftApp>, tool: &str) -> Option<String> {
    harness.get(shelf(tool)).accesskit_node().description()
}

fn key(harness: &mut Harness<'_, TextureCraftApp>, key: Key, modifiers: Modifiers) {
    harness.event(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
    harness.run_steps(2);
}

/// The open menu's row named `name` has the keyboard focus
fn row_focused(harness: &Harness<'_, TextureCraftApp>, name: &str) -> bool {
    harness.get(by().role(Role::RadioButton).label(name)).is_focused()
}

/// A press and release at `position`, each in its own frame, as a hand clicks
fn click_at(harness: &mut Harness<'_, TextureCraftApp>, position: Pos2) {
    harness.hover_at(position);
    harness.run_steps(1);
    for pressed in [true, false] {
        harness.event(Event::PointerButton { pos: position, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        harness.run_steps(1);
    }
    harness.run_steps(2);
}

/// A right click at `position`
fn right_click_at(harness: &mut Harness<'_, TextureCraftApp>, position: Pos2) {
    harness.hover_at(position);
    harness.run_steps(1);
    for pressed in [true, false] {
        harness.event(Event::PointerButton { pos: position, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
        harness.run_steps(1);
    }
    harness.run_steps(2);
}

const RELATIVE: &str = "Clone (relative source)";
const ABSOLUTE: &str = "Clone (absolute source)";

/// How far inside the button's lower-right corner a click lands on the arrow
const ARROW_INSET_POINTS: f32 = 3.0;

/// Opens the variant menu of the shelf button `button`: one click selects its tool if another is in hand, the next opens the menu
fn open_variants(harness: &mut Harness<'_, TextureCraftApp>, name: &str) {
    let selected = harness.get(shelf(name)).accesskit_node().toggled() == Some(Toggled::True);
    let button = shelf_button(harness, name);
    if !selected {
        click_at(harness, button.center());
    }
    click_at(harness, button.center());
}

/// The open menu's rows, by name, with whether each is the current variant
fn menu_rows(harness: &Harness<'_, TextureCraftApp>) -> Vec<(String, bool)> {
    let is_variant = |label: &str| ToolVariant::ALL.iter().any(|variant| variant.label() == label);
    harness
        .query_all(by().role(Role::RadioButton).predicate(move |node| node.label().is_some_and(|label| is_variant(&label))))
        .filter_map(|node| Some((node.accesskit_node().label()?, node.accesskit_node().toggled() == Some(Toggled::True))))
        .collect()
}

/// Whether a down caret is drawn inside `rect`
fn shows_caret_in(harness: &Harness<'_, TextureCraftApp>, rect: Rect) -> bool {
    harness.output().shapes.iter().any(|shape| {
        matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == egui_phosphor::regular::CARET_DOWN && rect.contains(text.visual_bounding_rect().center()))
    })
}

#[test]
fn picking_a_row_sets_the_tool_and_its_setting() {
    let mut harness = app_harness(Tool::Eraser);
    assert!(harness.state().session.tool.clone_aligned);

    open_variants(&mut harness, "Clone");
    assert_eq!(menu_rows(&harness), [(RELATIVE.to_owned(), true), (ABSOLUTE.to_owned(), false)], "Clone's variants");

    harness.get(by().role(Role::RadioButton).label(ABSOLUTE)).click();
    harness.run_steps(3);
    let tool = &harness.state().session.tool;
    assert_eq!(tool.tool, Tool::Clone);
    assert!(!tool.clone_aligned, "an absolute source stays where it was set");
    assert!(menu_rows(&harness).is_empty(), "picking closes the menu");

    open_variants(&mut harness, "Path");
    harness.get(by().role(Role::RadioButton).label("Filled path")).click();
    harness.run_steps(3);
    let tool = &harness.state().session.tool;
    assert_eq!(tool.tool, Tool::Path);
    assert!(tool.path.closed && tool.path.fill, "a filled path is closed and filled");
}

#[test]
fn a_click_selects_and_a_second_click_opens_the_variants() {
    let mut harness = app_harness(Tool::Eraser);

    let clone = shelf_button(&harness, "Clone");
    click_at(&mut harness, clone.right_bottom() - vec2(ARROW_INSET_POINTS, ARROW_INSET_POINTS));
    assert_eq!(harness.state().session.tool.tool, Tool::Clone, "the arrow is part of the button");
    assert!(menu_rows(&harness).is_empty(), "the first click only selects the tool");

    click_at(&mut harness, clone.center());
    assert!(!menu_rows(&harness).is_empty(), "a click on the selected tool opens its variants");
    assert_eq!(harness.state().session.tool.tool, Tool::Clone);

    click_at(&mut harness, clone.center());
    assert!(menu_rows(&harness).is_empty(), "and the next one closes them");
}

/// Whether the Views list is up: it holds a view no tab or button of the painting screen is named after
fn lists_views(harness: &Harness<'_, TextureCraftApp>) -> bool {
    harness.query_all(by().label("Baking Log")).next().is_some()
}

#[test]
fn a_right_click_on_the_shelf_lists_the_views() {
    let mut harness = app_harness(Tool::Eraser);
    let paint = shelf_button(&harness, "Paint");
    assert!(!lists_views(&harness));

    right_click_at(&mut harness, paint.center());
    assert!(lists_views(&harness), "a right click on a tool lists the views");
    assert!(menu_rows(&harness).is_empty(), "not its variants");
    assert_eq!(harness.state().session.tool.tool, Tool::Eraser, "and selects nothing");

    let was_shown = texturecraft_ui_egui::menus::checked(harness.state(), "ui.view.layers");
    // The list's row is the one under "Baking Log", at its left edge: other controls may share its name
    let left = harness.get(by().role(Role::Button).label("Baking Log")).rect().left();
    harness.query_all(by().role(Role::Button).label("Layers")).find(|node| (node.rect().left() - left).abs() < 1.0).unwrap().click();
    harness.run_steps(3);
    assert_ne!(texturecraft_ui_egui::menus::checked(harness.state(), "ui.view.layers"), was_shown, "a view is shown or hidden from the list");
    assert!(!lists_views(&harness), "picking closes the list");

    let below_the_buttons = Pos2::new(paint.center().x, harness.ctx.content_rect().bottom() - 40.0);
    right_click_at(&mut harness, below_the_buttons);
    assert!(lists_views(&harness), "the shelf's empty space lists them too");
}

#[test]
fn plain_click_keeps_the_variant() {
    let mut harness = app_harness(Tool::Eraser);
    harness.state_mut().run("tool.brush", json!({"cloneAligned": false}));
    harness.run_steps(2);

    let clone = shelf_button(&harness, "Clone");
    click_at(&mut harness, clone.center());
    assert_eq!(harness.state().session.tool.tool, Tool::Clone);
    assert!(!harness.state().session.tool.clone_aligned, "selecting the tool keeps its variant");

    key(&mut harness, Key::Num2, Modifiers::NONE);
    key(&mut harness, Key::Num7, Modifiers::NONE);
    assert_eq!(harness.state().session.tool.tool, Tool::Clone);
    assert!(!harness.state().session.tool.clone_aligned, "the tool's key keeps its variant too");
    assert_eq!(shown_variant(&harness, "Clone").as_deref(), Some(ABSOLUTE));
}

#[test]
fn number_keys_count_down_the_shelf() {
    let mut harness = app_harness(Tool::Paint);
    let digits = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];

    // Each key that selects a tool picks one lower on the shelf than the key before it
    let mut above: Option<(Key, Tool, f32)> = None;
    for digit in digits {
        key(&mut harness, digit, Modifiers::NONE);
        let tool = harness.state().session.tool.tool;
        if above.is_some_and(|(_, previous, _)| previous == tool) {
            continue;
        }

        // The shelf button is the selected one carrying the tool's name and key
        let name = format!("{} (", tool.label());
        let selected =
            by().role(Role::Button).predicate(move |node| node.label().is_some_and(|label| label.starts_with(&name)) && node.toggled() == Some(Toggled::True));
        let top = harness.get(selected).rect().top();
        if let Some((previous_key, previous, previous_top)) = above {
            assert!(top > previous_top, "{digit:?} picks {tool:?}, which sits above {previous:?} ({previous_key:?}) on the shelf");
        }
        above = Some((digit, tool, top));
    }
}

#[test]
fn shelf_tooltips_name_the_tool_without_its_key() {
    // Frames past the tooltip delay
    const TOOLTIP_FRAMES: usize = 60;
    let mut harness = app_harness(Tool::Paint);
    harness.state_mut().run("tool.brush", json!({"cloneAligned": false}));
    harness.run_steps(2);

    // A tool with variants tips its current variant, a plain tool its name; the key stays in the button's name for screen readers
    for (tool, tooltip) in [("Clone", ABSOLUTE), ("Smudge", "Smudge")] {
        let button = shelf_button(&harness, tool);
        let before = harness.query_all_by_label(tooltip).count();
        harness.hover_at(button.center());
        harness.run_steps(TOOLTIP_FRAMES);
        assert_eq!(harness.query_all_by_label(tooltip).count(), before + 1, "hovering {tool} tips {tooltip:?} with no key after it");
        assert!(harness.get(shelf(tool)).accesskit_node().label().is_some_and(|name| name.ends_with(')')), "the {tool} button's name keeps its key");
    }
}

#[test]
fn menu_follows_the_old_controls() {
    let mut harness = app_harness(Tool::Paint);

    // What Clone's Aligned tick and the path's Closed and Fill buttons do
    harness.state_mut().run("tool.brush", json!({"cloneAligned": false}));
    let session = &mut harness.state_mut().session;
    session.set_path_closed(true);
    session.set_path_fill(true);
    session.tool.tool = Tool::Paint;
    harness.run_steps(2);

    for (tool, variant) in [("Clone", ABSOLUTE), ("Path", "Filled path")] {
        assert_eq!(shown_variant(&harness, tool).as_deref(), Some(variant), "the {tool} button shows its variant");
    }
    open_variants(&mut harness, "Clone");
    assert_eq!(menu_rows(&harness), [(RELATIVE.to_owned(), false), (ABSOLUTE.to_owned(), true)], "the menu ticks the absolute source");
}

/// The top bar shows a control labelled `name`: one level with the topmost `anchor`, as Properties may repeat both lower down
fn in_top_bar(harness: &Harness<'_, TextureCraftApp>, anchor: &str, name: &str) -> bool {
    let top = harness.query_all(by().label(anchor)).map(|node| node.rect().center().y).fold(f32::INFINITY, f32::min);
    assert!(top.is_finite(), "the top bar shows {anchor}");
    harness.query_all(by().label(name)).any(|node| (node.rect().center().y - top).abs() < 1.0)
}

#[test]
fn top_bar_leaves_the_variants_to_the_shelf() {
    let mut harness = app_harness(Tool::Path);

    // Wide enough that the top bar's strip holds every control without scrolling
    harness.set_size(vec2(2600.0, 960.0));

    for closed in [false, true] {
        harness.state_mut().session.set_path_closed(closed);
        harness.run_steps(2);
        assert!(in_top_bar(&harness, "Lazy mouse", "Closed path"));
        for fill in ["Fill the path (close it first)", "Fill the closed path (lasso)"] {
            assert!(!in_top_bar(&harness, "Lazy mouse", fill), "Filled path stands for the Fill button");
        }
    }
}

#[test]
fn only_tools_with_variants_have_a_menu() {
    let mut harness = app_harness(Tool::Paint);
    assert!(shows_caret_in(&harness, shelf_button(&harness, "Clone")), "Clone shows the arrow");
    assert!(!shows_caret_in(&harness, shelf_button(&harness, "Paint")), "Paint has no variants");

    open_variants(&mut harness, "Paint");
    assert!(menu_rows(&harness).is_empty(), "so a click on it opens nothing");
}

#[test]
fn keyboard_opens_picks_and_returns_focus() {
    let mut harness = app_harness(Tool::Clone);
    harness.get(shelf("Clone")).focus();
    harness.run_steps(2);
    assert_eq!(harness.get(shelf("Clone")).accesskit_node().data().is_expanded(), Some(false), "the button says it has a closed menu");

    key(&mut harness, Key::ArrowDown, Modifiers::ALT);
    assert!(row_focused(&harness, RELATIVE), "the menu opens on the current variant");
    assert_eq!(harness.get(shelf("Clone")).accesskit_node().data().is_expanded(), Some(true));
    key(&mut harness, Key::ArrowDown, Modifiers::NONE);
    assert!(row_focused(&harness, ABSOLUTE));
    key(&mut harness, Key::ArrowDown, Modifiers::NONE);
    assert!(row_focused(&harness, ABSOLUTE), "the last row keeps the focus in the menu");
    for sideways in [Key::ArrowLeft, Key::ArrowRight] {
        key(&mut harness, sideways, Modifiers::NONE);
        assert!(row_focused(&harness, ABSOLUTE), "{sideways:?} does not take the focus out of the menu");
    }

    key(&mut harness, Key::Enter, Modifiers::NONE);
    assert!(!harness.state().session.tool.clone_aligned, "Enter picks the focused row");
    assert!(menu_rows(&harness).is_empty());
    assert!(harness.get(shelf("Clone")).is_focused(), "the focus goes back to the button");

    key(&mut harness, Key::Enter, Modifiers::NONE);
    assert!(row_focused(&harness, ABSOLUTE), "Enter on the selected tool opens its variants, like a click");
    key(&mut harness, Key::Escape, Modifiers::NONE);
    assert!(menu_rows(&harness).is_empty());
    assert!(harness.get(shelf("Clone")).is_focused(), "Escape closes the menu back to the button");

    key(&mut harness, Key::ArrowDown, Modifiers::ALT);
    assert!(row_focused(&harness, ABSOLUTE));
    key(&mut harness, Key::Tab, Modifiers::NONE);
    assert!(menu_rows(&harness).is_empty(), "Tab leaves the menu");
    assert!(harness.get(shelf("Clone")).is_focused(), "and lands on the button, so the next Tab goes on from there");
    assert_eq!(harness.state().session.tool.tool, Tool::Clone);
}

#[test]
fn alt_down_after_a_click_opens_the_variants() {
    let mut harness = app_harness(Tool::Eraser);
    let clone = shelf_button(&harness, "Clone");
    click_at(&mut harness, clone.center());
    assert_eq!(harness.state().session.tool.tool, Tool::Clone);
    assert!(harness.get(shelf("Clone")).is_focused(), "a click gives the tool the keyboard");

    key(&mut harness, Key::ArrowDown, Modifiers::ALT);
    assert!(row_focused(&harness, RELATIVE), "so Alt+Down opens its variants on the current one, before any shortcut bound to it");
    key(&mut harness, Key::ArrowDown, Modifiers::NONE);
    key(&mut harness, Key::Enter, Modifiers::NONE);
    assert!(!harness.state().session.tool.clone_aligned, "and the keyboard picks one");
    assert_eq!(harness.state().session.tool.tool, Tool::Clone);
}

#[test]
fn a_click_on_a_tool_leaves_the_other_keys_to_the_shortcuts() {
    let mut harness = app_harness(Tool::Eraser);
    let clone = shelf_button(&harness, "Clone");
    click_at(&mut harness, clone.center());
    assert_eq!(harness.state().session.tool.tool, Tool::Clone);

    key(&mut harness, Key::Num2, Modifiers::NONE);
    assert_eq!(harness.state().session.tool.tool, Tool::Eraser, "a number key still picks its tool");
}

#[test]
fn a_click_on_a_tool_leaves_ctrl_alt_down_to_its_shortcut() {
    let mut harness = app_harness(Tool::Paint);
    harness.state_mut().ui.keymap.insert("tool.eraser".into(), "Ctrl+Alt+Down".into());
    let clone = shelf_button(&harness, "Clone");
    click_at(&mut harness, clone.center());
    assert_eq!(harness.state().session.tool.tool, Tool::Clone);

    key(&mut harness, Key::ArrowDown, Modifiers::ALT | Modifiers::COMMAND);
    assert_eq!(harness.state().session.tool.tool, Tool::Eraser, "only plain Alt+Down is the tool's");
    assert!(menu_rows(&harness).is_empty());
}

#[test]
fn alt_down_after_a_click_elsewhere_opens_nothing() {
    let mut harness = app_harness(Tool::Eraser);
    let clone = shelf_button(&harness, "Clone");
    click_at(&mut harness, clone.center());
    let elsewhere = harness.ctx.content_rect().center();
    click_at(&mut harness, elsewhere);
    assert!(!harness.get(shelf("Clone")).is_focused(), "a click elsewhere takes the keyboard from the tool");

    key(&mut harness, Key::ArrowDown, Modifiers::ALT);
    assert!(menu_rows(&harness).is_empty(), "so Alt+Down is the shortcuts' again, not the selected tool's");
}

#[test]
fn a_menu_left_behind_takes_no_focus() {
    let mut harness = app_harness(Tool::Clone);
    harness.get(shelf("Clone")).focus();
    harness.run_steps(2);
    key(&mut harness, Key::ArrowDown, Modifiers::ALT);

    let elsewhere = harness.ctx.content_rect().center();
    click_at(&mut harness, elsewhere);

    assert!(menu_rows(&harness).is_empty());
    assert!(!harness.get(shelf("Clone")).is_focused(), "a click elsewhere is not pulled back to the button");

    harness.get(shelf("Clone")).focus();
    harness.run_steps(2);
    key(&mut harness, Key::ArrowDown, Modifiers::ALT);
    for mode in [Mode::Baking, Mode::Painting] {
        harness.state_mut().ui.mode = mode;
        harness.run_steps(3);
    }

    assert!(!harness.get(shelf("Clone")).is_focused(), "coming back to painting grabs no focus");
}

#[test]
fn variant_of_an_unusable_tool_is_disabled() {
    let mut harness = app_harness(Tool::Eraser);
    assert!(texturecraft_ui_egui::menus::enabled(harness.state(), "tool.variant.cloneAbsolute"));
    open_variants(&mut harness, "Clone");
    assert!(!menu_rows(&harness).is_empty());

    // A fill layer's content takes no paint
    let session = &mut harness.state_mut().session;
    let fill = texturecraft_engine::execute(session, "layer.add.fill", &json!({})).unwrap()["layer"].as_u64().unwrap();
    texturecraft_engine::execute(session, "layer.select", &json!({"layer": fill, "target": "content"})).unwrap();
    harness.run_steps(3);

    assert!(menu_rows(&harness).is_empty(), "the menu of a tool that can no longer act closes");
    assert!(!texturecraft_ui_egui::menus::enabled(harness.state(), "tool.variant.cloneAbsolute"), "its variants are greyed like the tool");
    let context = harness.ctx.clone();
    texturecraft_ui_egui::menus::invoke(harness.state_mut(), &context, "tool.variant.cloneAbsolute");
    assert!(harness.state().session.tool.clone_aligned, "so a key bound to one does nothing");
}

#[test]
fn filled_path_survives_apply() {
    let mut harness = app_harness(Tool::Path);
    open_variants(&mut harness, "Path");
    harness.get(by().role(Role::RadioButton).label("Filled path")).click();
    harness.run_steps(3);

    harness.state_mut().run("tool.path", json!({"uvPoints": [[0.3, 0.3], [0.7, 0.3], [0.7, 0.7], [0.3, 0.7]], "commit": true}));
    harness.run_steps(2);

    open_variants(&mut harness, "Path");
    assert_eq!(menu_rows(&harness), [("Paint along path".to_owned(), false), ("Filled path".to_owned(), true)], "Apply keeps the filled path");
}

/// Whether an outline is stroked just inside the menu row named `name`
fn outlined(harness: &Harness<'_, TextureCraftApp>, name: &str) -> bool {
    let row = harness.get(by().role(Role::RadioButton).label(name)).rect();
    harness.output().shapes.iter().any(|shape| {
        matches!(&shape.shape, egui::Shape::Rect(outline) if outline.stroke.width > 0.0 && outline.fill == egui::Color32::TRANSPARENT && outline.rect == row)
    })
}

#[test]
fn the_focused_row_is_outlined_even_when_it_is_current() {
    let mut harness = app_harness(Tool::Clone);
    harness.get(shelf("Clone")).focus();
    harness.run_steps(2);

    key(&mut harness, Key::ArrowDown, Modifiers::ALT);
    assert!(outlined(&harness, RELATIVE), "the current row shows it has the keyboard");
    assert!(!outlined(&harness, ABSOLUTE));

    key(&mut harness, Key::ArrowDown, Modifiers::NONE);
    assert!(outlined(&harness, ABSOLUTE), "the outline follows the focus");
    assert!(!outlined(&harness, RELATIVE));
}
