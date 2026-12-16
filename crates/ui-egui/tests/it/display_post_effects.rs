//! Display Settings > Post effects: a switch and the glow, vignette, sharpen and film grain amounts, with a reset on the header.

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use texturecraft_engine::core::project::DisplaySettings;
use texturecraft_ui_egui::TextureCraftApp;

const SECTION: &str = "Post effects";
const SWITCH: &str = "Post effects (viewport and Rendering mode)";
const SLIDERS: [&str; 4] = ["Glow", "Vignette", "Sharpen", "Film grain"];
const SETTLE_FRAMES: usize = 3;

/// The four amounts in the order of [`SLIDERS`]
fn amounts(d: &DisplaySettings) -> [f32; 4] {
    [d.bloom, d.vignette, d.sharpen, d.grain]
}

fn display(harness: &Harness<'_, TextureCraftApp>) -> DisplaySettings {
    harness.state().session.doc.project.display.clone()
}

/// The app with Display Settings open from the rail and the Post effects section unfolded
fn app() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1400.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(4);
    harness
        .get_all_by_role(Role::Button)
        .find(|b| b.accesskit_node().label().is_some_and(|l| l == "Display Settings" || l.starts_with("Display Settings (")))
        .unwrap()
        .click();
    harness.run_steps(SETTLE_FRAMES);
    assert!(harness.query_by_label(SWITCH).is_none(), "the section starts folded");

    // The section's header, not the page's Post effects tab (a small icon) above it, scrolled into the page first
    let widest = |a: &egui_kittest::Node<'_>, b: &egui_kittest::Node<'_>| a.rect().width().total_cmp(&b.rect().width());
    harness.get_all_by_label(SECTION).max_by(widest).unwrap().scroll_to_me();
    harness.run_steps(SETTLE_FRAMES);
    harness.get_all_by_label(SECTION).max_by(widest).unwrap().click();
    harness.run_steps(SETTLE_FRAMES * 3);
    harness.hover_at(egui::pos2(5.0, 5.0));
    harness.run_steps(SETTLE_FRAMES);
    harness
}

fn reset_icon<'t>(harness: &'t Harness<'_, TextureCraftApp>) -> egui_kittest::Node<'t> {
    harness.get_by_role_and_label(Role::Button, "Post effects: Reset to defaults")
}

fn set_switch(harness: &mut Harness<'_, TextureCraftApp>, on: bool) {
    if display(harness).post_effects != on {
        harness.get_by_label(SWITCH).scroll_to_me();
        harness.run_steps(SETTLE_FRAMES);
        harness.get_by_label(SWITCH).click();
        harness.run_steps(SETTLE_FRAMES);
    }
    assert_eq!(display(harness).post_effects, on);
}

/// Drags the slider labelled `label` from its left end to `x` pixels in
fn drag(harness: &mut Harness<'_, TextureCraftApp>, label: &str, x: f32) {
    harness.get_by_label(label).scroll_to_me();
    harness.run_steps(SETTLE_FRAMES);
    let l = harness.get_by_label(label).rect();
    let y = l.bottom() + 10.0;
    harness.drag_at(egui::pos2(l.left() + 6.0, y));
    harness.run_steps(2);
    harness.hover_at(egui::pos2(l.left() + x, y));
    harness.run_steps(2);
    harness.drop_at(egui::pos2(l.left() + x, y));
    harness.run_steps(SETTLE_FRAMES);
}

#[test]
fn rendering_edits_the_shared_amounts_without_resetting_viewport_effects() {
    let mut h = app();
    h.state_mut()
        .run("display.set", json!({"postEffects":true, "glow":{"enabled":false,"threshold":2}, "colorCorrection":{"enabled":true,"tint":0.25}}))
        .unwrap();
    h.run_steps(SETTLE_FRAMES);
    let before = display(&h);
    assert!(h.query_by_label("Enable glow").is_some());
    assert!(h.query_by_label("Reset color correction").is_some());

    h.state_mut().ui.render.max_samples = 1;
    h.state_mut().ui.mode = texturecraft_ui_egui::state::Mode::Rendering;
    h.run_steps(SETTLE_FRAMES);
    for label in ["Enable glow", "Reset glow", "Glow threshold", "Glow falloff", "Color correction", "Reset color correction"] {
        assert!(h.query_by_label(label).is_none(), "{label} is viewport only");
    }
    assert!(h.query_by_label("The glow switch, threshold, falloff and color correction apply only to the 3D material view.").is_some());
    set_switch(&mut h, false);
    set_switch(&mut h, true);
    drag(&mut h, "Glow", 120.0);
    assert!(display(&h).bloom > before.bloom, "traced glow is independent of the viewport switch");

    reset_icon(&h).scroll_to_me();
    h.run_steps(SETTLE_FRAMES);
    reset_icon(&h).focus();
    h.run_steps(SETTLE_FRAMES);
    h.key_press(egui::Key::Enter);
    h.run_steps(SETTLE_FRAMES);
    let after = display(&h);
    assert_eq!(amounts(&after), amounts(&DisplaySettings::default()));
    assert!(!after.post_effects);
    assert_eq!((after.glow, after.color_correction), (before.glow, before.color_correction));
    assert!(reset_icon(&h).accesskit_node().is_disabled());
}

#[test]
fn each_slider_sets_only_its_own_amount() {
    for (i, label) in SLIDERS.into_iter().enumerate() {
        let mut harness = app();
        set_switch(&mut harness, true);
        drag(&mut harness, label, 120.0);
        let got = amounts(&display(&harness));
        assert!(got[i] > 0.05 && got[i] < 1.0, "{label} follows the drag: {got:?}");
        for (j, v) in got.into_iter().enumerate() {
            if j != i {
                assert_eq!(v, 0.0, "{label} leaves {} alone", SLIDERS[j]);
            }
        }
    }
}

#[test]
fn sliders_do_nothing_while_the_switch_is_off_and_switching_off_keeps_the_amounts() {
    let mut harness = app();
    drag(&mut harness, "Glow", 120.0);
    assert_eq!(display(&harness).bloom, 0.0, "the amounts are locked while the effects are off");

    set_switch(&mut harness, true);
    drag(&mut harness, "Glow", 120.0);
    let glow = display(&harness).bloom;
    assert!(glow > 0.05);

    set_switch(&mut harness, false);
    let d = display(&harness);
    assert!(!d.post_effects, "the renderer reads this switch, so every effect is off");
    assert_eq!(d.bloom, glow, "the amount is kept for the next time");
    drag(&mut harness, "Film grain", 120.0);
    assert_eq!(display(&harness).grain, 0.0);
}

#[test]
fn the_values_agree_with_the_view_command_and_survive_save_and_open() {
    let mut harness = app();
    set_switch(&mut harness, true);
    for label in SLIDERS {
        drag(&mut harness, label, 120.0);
    }
    let shown = display(&harness);
    assert!(amounts(&shown).iter().all(|v| *v > 0.05));

    // The command reports the same document values the panel changed
    let session = &mut harness.state_mut().session;
    let reported = texturecraft_engine::execute(session, "display.set", &json!({})).unwrap();
    assert_eq!(reported["post_effects"], json!(true));
    for (key, want) in [("bloom", shown.bloom), ("vignette", shown.vignette), ("sharpen", shown.sharpen), ("grain", shown.grain)] {
        assert_eq!(reported[key].as_f64().unwrap() as f32, want, "{key}");
    }

    let dir = std::env::temp_dir().join(format!("texturecraft-display-post-effects-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.tcraft").display().to_string();
    texturecraft_engine::execute(session, "file.saveAs", &json!({"path": path})).unwrap();

    // Wipe the values, then open the saved file
    texturecraft_engine::execute(session, "display.set", &json!({"postEffects": false, "bloom": 0, "vignette": 0, "sharpen": 0, "grain": 0})).unwrap();
    texturecraft_engine::execute(session, "file.open", &json!({"path": path})).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    harness.run_steps(SETTLE_FRAMES);
    let loaded = display(&harness);
    assert!(loaded.post_effects);
    assert_eq!(amounts(&loaded), amounts(&shown));
}

#[test]
fn reset_puts_back_only_the_post_effects() {
    let mut harness = app();
    harness.state_mut().session.doc.project.display =
        DisplaySettings { post_effects: true, bloom: 0.5, vignette: 0.4, sharpen: 0.3, grain: 0.2, env_opacity: 0.5, ..DisplaySettings::default() };
    harness.run_steps(SETTLE_FRAMES);
    assert!(!reset_icon(&harness).accesskit_node().is_disabled());
    reset_icon(&harness).scroll_to_me();
    harness.run_steps(SETTLE_FRAMES);
    reset_icon(&harness).focus();
    harness.run_steps(SETTLE_FRAMES);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(SETTLE_FRAMES);
    let d = display(&harness);
    assert_eq!(DisplaySettings { env_opacity: 0.5, ..DisplaySettings::default() }, d, "post effects are back to the defaults, the rest is untouched");
    assert!(reset_icon(&harness).accesskit_node().is_disabled());
}

fn begin_effect_edit(h: &mut Harness<'_, TextureCraftApp>, label: &str) {
    let column = h.get_by_role_and_label(Role::TextInput, "Glow threshold").rect().center().x;
    let glow_row = h.get_by_label("Glow").rect().center().y;
    h.get_all_by_role(Role::TextInput)
        .find(|node| {
            node.rect().x_range().contains(column)
                && if label == "Glow" {
                    (node.rect().center().y - glow_row).abs() < 5.0
                } else {
                    node.accesskit_node().label().is_some_and(|name| name == label)
                }
        })
        .unwrap()
        .focus();
    h.run_steps(SETTLE_FRAMES);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("0.75".into()));
    h.run_steps(SETTLE_FRAMES);
    assert!(h.get_all_by_role(Role::TextInput).any(|field| field.is_focused() && field.accesskit_node().value().as_deref() == Some("0.75")), "{label}");
}

#[test]
fn effect_reset_discards_pending_numeric_edits() {
    let mut h = app();
    set_switch(&mut h, true);
    for label in ["Glow", "Glow threshold", "Glow falloff", "Contrast", "Brightness", "Saturation", "Temperature", "Tint", "Gamma"] {
        h.state_mut().run("display.set", json!({"bloom":0.5, "glow":{"threshold":2}, "colorCorrection":{"enabled":true,"tint":0.25}})).unwrap();
        h.run_steps(SETTLE_FRAMES);
        let before = display(&h);
        let glow = label.starts_with("Glow");
        let reset = if glow { "Reset glow" } else { "Reset color correction" };
        h.get_by_label(reset).scroll_to_me();
        h.run_steps(SETTLE_FRAMES);
        begin_effect_edit(&mut h, label);
        assert_eq!(display(&h), before, "{label} is still a draft");

        // Press and release in the same frame so the reset and field blur coincide
        let pos = h.get_by_label(reset).rect().center();
        h.hover_at(pos);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.run_steps(SETTLE_FRAMES);
        let mut expected = before;
        if glow {
            expected.glow = Default::default();
            expected.bloom = DisplaySettings::default().bloom;
        } else {
            expected.color_correction = Default::default();
        }
        assert_eq!(display(&h), expected, "{label}");
    }
}

#[test]
fn pending_effect_text_cannot_edit_the_next_project() {
    let mut h = app();
    set_switch(&mut h, true);
    begin_effect_edit(&mut h, "Glow threshold");
    h.state_mut().run("project.sample", json!({})).unwrap();
    h.state_mut().run("display.set", json!({"postEffects":true,"glow":{"threshold":4}})).unwrap();
    h.run_steps(SETTLE_FRAMES);
    h.get_by_label("Enable glow").focus();
    h.run_steps(SETTLE_FRAMES);
    assert_eq!(display(&h).glow.threshold, 4.0);
}

#[test]
fn post_controls_switch_and_reset_independently() {
    let mut h = app();
    set_switch(&mut h, true);
    h.state_mut().run("display.set", json!({"bloom":0.5, "glow":{"threshold":2}, "colorCorrection":{"enabled":true,"tint":0.25}})).unwrap();
    h.run_steps(SETTLE_FRAMES);
    for label in ["Glow threshold", "Glow falloff", "Contrast", "Brightness", "Saturation", "Temperature", "Tint", "Gamma"] {
        // The brush settings can have a Contrast slider open alongside the display panel
        for role in [Role::Slider, Role::TextInput] {
            let column = h.get_by_role_and_label(role, "Glow threshold").rect().center().x;
            assert!(h.get_all_by_role_and_label(role, label).any(|node| node.rect().x_range().contains(column)), "{label} {role:?}");
        }
    }
    let activate = |h: &mut Harness<'_, TextureCraftApp>, label: &str| {
        h.get_by_label(label).scroll_to_me();
        h.run_steps(SETTLE_FRAMES);
        h.get_by_label(label).focus();
        h.run_steps(SETTLE_FRAMES);
        h.key_press(egui::Key::Enter);
        h.run_steps(SETTLE_FRAMES);
    };
    activate(&mut h, "Enable glow");
    assert!(!display(&h).glow.enabled);
    assert_eq!(display(&h).bloom, 0.5);
    activate(&mut h, "Color correction");
    assert!(!display(&h).color_correction.enabled);
    assert_eq!(display(&h).color_correction.tint, 0.25);
    activate(&mut h, "Reset glow");
    assert_eq!(display(&h).glow, Default::default());
    assert_eq!(display(&h).bloom, 0.0);
    assert_eq!(display(&h).color_correction.tint, 0.25);
    activate(&mut h, "Reset color correction");
    assert_eq!(display(&h).color_correction, Default::default());
    assert!(display(&h).post_effects);
}
