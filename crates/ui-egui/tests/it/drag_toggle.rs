use egui::{Event, Modifiers, PointerButton, Pos2, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_engine::core::TextureSet;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::docking::Panel;
use texturecraft_ui_egui::state::Mode;

fn bake_sets() -> Harness<'static, TextureCraftApp> {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    session.doc.project.texture_sets.push(TextureSet::new("Third set", 2, 64));
    for (index, set) in session.doc.project.texture_sets.iter_mut().enumerate() {
        set.visible = index != 1;
        set.bake.common.is_enabled = index != 1;
        set.uv_tiles.clear();
    }

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1500.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|context| TextureCraftApp::new(context, session));
    harness.state_mut().ui.mode = Mode::Baking;
    harness.run_steps(4);
    harness.state_mut().ui.dock.focus(Panel::TextureSetList);
    harness.run_steps(3);
    harness
}

fn eyes(harness: &Harness<'_, TextureCraftApp>) -> [Pos2; 3] {
    let mut positions: Vec<_> = harness.get_all_by_label("Show or hide the texture set").map(|node| node.rect().center()).collect();
    positions.sort_by(|first, second| first.y.total_cmp(&second.y));
    positions.try_into().expect("one eye per texture set")
}

fn bake_checks(harness: &Harness<'_, TextureCraftApp>) -> [Pos2; 3] {
    eyes(harness).map(|eye| {
        harness
            .get_all_by_role(Role::CheckBox)
            .map(|node| node.rect())
            .filter(|check| check.y_range().contains(eye.y) && check.left() > eye.x)
            .min_by(|first, second| first.left().total_cmp(&second.left()))
            .expect("an Include in Bake checkbox just right of the eye")
            .center()
    })
}

fn start(harness: &mut Harness<'_, TextureCraftApp>, at: Pos2) {
    harness.hover_at(at);
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    harness.run_steps(1);
}

fn release(harness: &mut Harness<'_, TextureCraftApp>, at: Pos2) {
    harness.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.run_steps(2);
}

fn visibility(harness: &Harness<'_, TextureCraftApp>) -> Vec<bool> {
    harness.state().session.doc.project.texture_sets.iter().map(|set| set.visible).collect()
}

fn included(harness: &Harness<'_, TextureCraftApp>) -> Vec<bool> {
    harness.state().session.doc.project.texture_sets.iter().map(|set| set.bake.common.is_enabled).collect()
}

#[test]
fn dragging_bake_eyes_hides_and_shows_crossed_sets_without_changing_bake_inclusion() {
    let mut harness = bake_sets();
    let [first, middle, last] = eyes(&harness);

    start(&mut harness, first);
    harness.hover_at(middle);
    harness.run_steps(1);
    harness.hover_at(last);
    harness.run_steps(1);
    harness.hover_at(first);
    release(&mut harness, first);
    assert_eq!(visibility(&harness), [false, false, false]);

    start(&mut harness, last);
    harness.hover_at(first);
    release(&mut harness, first);

    assert_eq!(visibility(&harness), [true, true, true]);
    assert_eq!(included(&harness), [true, false, true]);
    assert_eq!(harness.state().session.ts(), 0, "editing visibility does not select a different set");
}

#[test]
fn dragging_bake_inclusion_crosses_rows_on_the_release_frame() {
    let mut harness = bake_sets();
    let [first, _, last] = bake_checks(&harness);

    start(&mut harness, last);
    harness.hover_at(first);
    release(&mut harness, first);

    assert_eq!(included(&harness), [false, false, false]);
    assert_eq!(visibility(&harness), [true, false, true]);
}

#[test]
fn a_bake_inclusion_click_still_changes_only_its_set() {
    let mut harness = bake_sets();
    let [_, middle, _] = bake_checks(&harness);

    start(&mut harness, middle);
    release(&mut harness, middle);

    assert_eq!(included(&harness), [true, true, true]);
    assert_eq!(visibility(&harness), [true, false, true]);
}

#[test]
fn hover_after_release_does_not_extend_an_eye_drag() {
    let mut harness = bake_sets();
    let [first, middle, last] = eyes(&harness);
    harness.state_mut().session.doc.project.texture_sets[1].visible = true;

    start(&mut harness, first);
    harness.hover_at(middle);
    harness.event(Event::PointerButton { pos: middle, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.hover_at(last);
    harness.run_steps(2);

    assert_eq!(visibility(&harness), [false, false, true]);
}

#[test]
fn a_press_in_the_same_frame_as_release_uses_the_completed_eye_state() {
    let mut harness = bake_sets();
    let [first, middle, last] = eyes(&harness);
    harness.state_mut().session.doc.project.texture_sets[1].visible = true;

    start(&mut harness, first);
    harness.hover_at(middle);
    harness.event(Event::PointerButton { pos: middle, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.event(Event::PointerButton { pos: middle, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    harness.run_steps(1);
    assert_eq!(visibility(&harness), [false, false, true], "the first sweep reached the new gesture's source");

    harness.hover_at(last);
    release(&mut harness, last);

    assert_eq!(visibility(&harness), [false, true, true]);
}
