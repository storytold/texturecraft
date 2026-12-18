//! Rendering-mode cache and frame-lifecycle regressions.

use super::frame_floor::{FLOOR_FRAMES, FLOOR_RANGE_S, FrameFloor};
use super::spp_control::{MAX_SPP, SPP_GROW_PAUSE_FRAMES, SppControl, next_spp, rescale_spp};
use super::{
    LOADING_RESTART_S, MOTION_SETTLE_S, Motion, OrbitCamera, SETTLE_HOLD_MAX_S, SETTLE_HOLD_SAMPLES, gpu_scene_key, holds_previous, scene_key,
    take_in_textures, textures_loading, traced_size,
};
use texturecraft_engine::Session;
use texturecraft_engine::geom::primitives;

/// A small, fully composed sphere avoids unrelated texture-loading transitions.
fn session() -> Session {
    let mut session = Session::new_project("t", primitives::sphere(1.0, 16, 8), "builtin:sphere", None, 128).unwrap();
    session.update();

    session
}

#[test]
fn a_retained_gpu_image_remains_saveable_before_the_new_view_has_samples() {
    assert!(super::gpu_save_ready(true, false), "the held image can be saved while a new output is starting");
    assert!(!super::gpu_save_ready(false, false), "an empty view is not saveable");
    assert!(!super::gpu_save_ready(false, true), "samples without a resolved image are not saveable");
    assert!(!super::gpu_save_ready(true, true), "a save already in progress disables another save");
}

#[cfg(not(target_arch = "wasm32"))]
fn answer_save(app: &mut crate::TextureCraftApp, path: std::path::PathBuf) {
    craft::host::Files::answer_next(app.framework_host.files(), craft::host::Picked::Saved { path, file_type: None }).unwrap();
    let frame = eframe::Frame::_new_kittest();
    app.framework_files.pump(Some(&frame));
    crate::file_dialogs::run_file_dialog_answers(app);
}

fn pending_file_picks(app: &crate::TextureCraftApp) -> usize {
    app.asked_files.len()
}

/// Bump-strength edits invalidate GPU scene data even without displaced geometry.
#[test]
fn height_strength_changes_restart_the_gpu_scene_without_displacement() {
    let mut session = session();
    let before = gpu_scene_key(&session);
    assert!(!session.doc.project.display.displacement);

    texturecraft_engine::execute(&mut session, "textureSet.settings", &serde_json::json!({"heightStrength": 5.0})).unwrap();
    session.update();

    assert_ne!(gpu_scene_key(&session), before, "the GPU shader must receive the new bump strength");
}

/// A refused CPU resize releases the previous export pixels but keeps the displayed texture.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_failed_cpu_resize_cannot_save_the_previous_frame() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let harness = egui_kittest::Harness::builder()
        .with_context_setup(crate::framework::install_headless)
        .build_eframe(|context| crate::TextureCraftApp::new(context, session()));
    let context = harness.ctx.clone();
    let mut app = harness.into_state();
    app.render.shown = Some((1, 1, vec![0; 4]));
    let texture = context.load_texture("previous render", egui::ColorImage::filled([1, 1], egui::Color32::BLACK), egui::TextureOptions::LINEAR);
    let texture_id = texture.id();
    app.render.texture = Some(texture);
    let oversized = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(u32::MAX as f32));

    let mut output = context.run_ui(Default::default(), |ui| {
        super::advance_cpu(&mut app, ui.ctx(), oversized);
    });
    output.textures_delta.clear();

    assert!(app.render.cpu_error.is_some(), "the replacement render refuses a dimension that cannot fit");
    assert!(app.render.shown.is_none(), "Save cannot reuse the previous render's pixels");
    assert_eq!(app.render.texture.as_ref().map(egui::TextureHandle::id), Some(texture_id));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_paused_cpu_render_keeps_its_frame_and_defers_material_preparation() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let harness = egui_kittest::Harness::builder()
        .with_context_setup(crate::framework::install_headless)
        .build_eframe(|context| crate::TextureCraftApp::new(context, session()));
    let context = harness.ctx.clone();
    let mut app = harness.into_state();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(48.0, 32.0));
    let render_key = super::key(&app, &super::scene_key(&app.session, true), (48, 32));
    let job = super::start(&app, &context, render_key, (48, 32)).unwrap();
    let latest = job.latest.clone();
    app.render.job = Some(job);
    app.render.shown = Some((1, 1, vec![10, 20, 30, 255]));
    app.render.texture =
        Some(context.load_texture("paused render", egui::ColorImage::filled([1, 1], egui::Color32::from_rgb(10, 20, 30)), egui::TextureOptions::LINEAR));
    context.run_ui(Default::default(), |_| {}).drop_without_applying_deltas();
    super::set_paused(&mut app, &context, true);

    let revision = app.session.caches[0].revision;
    texturecraft_engine::execute(&mut app.session, "layer.add.fill", &serde_json::json!({"color": [0.9, 0.1, 0.1]})).unwrap();
    let dirty = app.session.caches[0].dirty.clone();
    assert!(!dirty.is_empty(), "the new fill is awaiting CPU material preparation");

    super::advance_cpu(&mut app, &context, rect);

    assert_eq!(app.session.caches[0].revision, revision, "a paused view does not composite changed materials");
    assert_eq!(app.session.caches[0].dirty, dirty, "the pending material edit remains untouched");
    assert!(std::sync::Arc::ptr_eq(&latest, &app.render.job.as_ref().unwrap().latest), "the CPU worker remains held");
    assert_eq!(app.render.shown.as_ref().unwrap().2.as_slice(), &[10, 20, 30, 255]);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn post_effect_edit_retries_a_failed_cpu_start() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let harness = egui_kittest::Harness::builder()
        .with_context_setup(crate::framework::install_headless)
        .build_eframe(|context| crate::TextureCraftApp::new(context, session()));
    let context = harness.ctx.clone();
    let mut app = harness.into_state();
    let oversized = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(u32::MAX as f32));
    let draw = |app: &mut crate::TextureCraftApp| {
        context
            .run_ui(Default::default(), |ui| {
                let _ = super::advance_cpu(app, ui.ctx(), oversized);
            })
            .drop_without_applying_deltas();
    };
    draw(&mut app);
    let previous_error = "previous render failure";
    app.render.cpu_error.as_mut().unwrap().1 = previous_error.into();

    draw(&mut app);
    assert_eq!(app.render.cpu_error.as_ref().unwrap().1, previous_error, "an unchanged request does not retry a failed allocation");

    texturecraft_engine::execute(&mut app.session, "display.set", &serde_json::json!({"postEffects": true, "vignette": 1.0})).unwrap();
    draw(&mut app);

    assert!(app.render.cpu_error.as_ref().unwrap().1.contains("Not enough memory"), "the changed settings try to start the render again");
}

/// Leaving Rendering mode after its first allocation fails permits another attempt.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn leaving_a_failed_first_render_clears_its_error() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let harness = egui_kittest::Harness::builder()
        .with_context_setup(crate::framework::install_headless)
        .build_eframe(|context| crate::TextureCraftApp::new(context, session()));
    let context = harness.ctx.clone();
    let mut app = harness.into_state();
    let oversized = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(u32::MAX as f32));

    app.ui.mode = crate::state::Mode::Rendering;
    context
        .run_ui(Default::default(), |ui| {
            super::advance_cpu(&mut app, ui.ctx(), oversized);
        })
        .textures_delta
        .clear();
    assert!(app.render.cpu_error.is_some());
    assert!(app.render.texture.is_none());

    app.ui.mode = crate::state::Mode::Painting;
    context.run_ui(Default::default(), |ui| crate::viewport::central(&mut app, ui, false)).textures_delta.clear();

    assert!(app.render.cpu_error.is_none(), "a new render of the same scene must be able to retry");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn replacing_a_paused_project_starts_a_fresh_render_in_the_same_mode() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let harness = egui_kittest::Harness::builder()
        .allow_missing_glyphs()
        .with_context_setup(crate::framework::install_headless)
        .build_eframe(|context| crate::TextureCraftApp::new(context, session()));
    let context = harness.ctx.clone();
    let mut app = harness.into_state();
    app.ui.mode = crate::state::Mode::Rendering;
    app.ui.render.cpu = true;
    app.ui.render.max_samples = 1;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(128.0, 96.0));
    let draw = |app: &mut crate::TextureCraftApp| {
        context
            .run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| crate::viewport::central(app, ui, true))
            .drop_without_applying_deltas();
    };
    let inspect =
        |app: &mut crate::TextureCraftApp| crate::control::handle(app, &context, "ui.inspect", &serde_json::Value::Null)["result"]["renderStatus"].clone();

    draw(&mut app);
    let previous_job = app.render.job.as_ref().unwrap().latest.clone();
    super::set_paused(&mut app, &context, true);
    let image = egui::ColorImage::filled([1, 1], egui::Color32::BLUE);
    let previous_texture = context.load_texture("old project", image, egui::TextureOptions::LINEAR);
    app.render.texture = Some(previous_texture.clone());
    app.render.shown_output = Some(super::output(&app));
    app.render.shown = Some((1, 1, vec![0, 0, 255, 255]));
    app.render.samples = 1;
    app.render.elapsed = 1.25;
    assert_eq!(inspect(&mut app), serde_json::json!({"paused": true, "samples": 1, "elapsedSeconds": 1.25, "timeLimitBlocked": false}));

    let previous_project = app.session.project_id;
    app.session = session();
    assert!(app.session.project_open && app.session.project_id != previous_project);
    assert_eq!(inspect(&mut app), serde_json::json!({"paused": false, "samples": 0, "elapsedSeconds": 0.0, "timeLimitBlocked": false}));

    draw(&mut app);
    assert_eq!(app.ui.mode, crate::state::Mode::Rendering);
    assert!(!app.render.is_paused(), "pausing the previous project must not pause the new project's render");
    assert!(!std::sync::Arc::ptr_eq(&previous_job, &app.render.job.as_ref().unwrap().latest));
    assert_ne!(app.render.texture.as_ref().map(egui::TextureHandle::id), Some(previous_texture.id()));
    assert!(app.render.shown.as_ref().is_none_or(|(width, _, _)| *width > 1), "the old frame cannot be saved from the replacement project");
}

#[test]
fn saving_a_cpu_frame_twice_preserves_its_pixels() {
    let pixels = vec![10, 20, 30, 255, 40, 50, 60, 255];
    let view = super::RenderView { shown: Some((2, 1, pixels.clone())), ..Default::default() };

    for _ in 0..2 {
        let png = view.encode_shown_png().unwrap();
        let decoded = craft::image_codecs::decode(&png).unwrap();

        assert_eq!(decoded.dimensions(), (2, 1));
        assert_eq!(decoded.to_rgba8(), pixels);
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn saving_a_paused_cpu_frame_uses_its_pixels_after_denoise_changes() {
    use egui_kittest::kittest::Queryable;

    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut harness = egui_kittest::Harness::builder()
        .allow_missing_glyphs()
        .with_size(egui::vec2(1200.0, 900.0))
        .with_context_setup(crate::framework::install_headless)
        .build_eframe(|context| crate::TextureCraftApp::new(context, session()));
    let context = harness.ctx.clone();
    let pixels = vec![10, 20, 30, 255, 40, 50, 60, 255];
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("paused.png");
    let answer = path.clone();

    let app = harness.state_mut();
    app.ui.prefs.language = "en".into();
    app.ui.mode = crate::state::Mode::Rendering;
    app.ui.render.cpu = true;
    super::set_paused(app, &context, true);
    let shown_output = super::output(app);
    app.render.shown = Some((2, 1, pixels.clone()));
    app.render.shown_output = Some(shown_output);
    app.render.samples = 1;
    app.render.texture =
        Some(context.load_texture("paused CPU frame", egui::ColorImage::from_rgba_unmultiplied([2, 1], &pixels), egui::TextureOptions::LINEAR));
    app.ui.render.denoise = !app.ui.render.denoise;
    assert_ne!(super::output(app), shown_output, "resume will request a different output");

    harness.run_steps(3);
    harness.get_by_role_and_label(egui::Role::Button, "Save render...").click();
    harness.run_steps(5);
    answer_save(harness.state_mut(), answer);

    let decoded = craft::image_codecs::decode(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(decoded.dimensions(), (2, 1));
    assert_eq!(decoded.to_rgba8(), pixels);
    assert_eq!(harness.state().render.shown_output, Some(shown_output));
    assert!(harness.state().render.job.is_none(), "saving the retained frame does not start a render");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn post_effect_edits_update_the_finished_cpu_render_and_saved_pixels() {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let harness = egui_kittest::Harness::builder()
        .with_context_setup(crate::framework::install_headless)
        .build_eframe(|context| crate::TextureCraftApp::new(context, session()));
    let context = harness.ctx.clone();
    let mut app = harness.into_state();
    app.ui.render.max_samples = 2;
    app.ui.render.denoise = true;
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(48.0, 32.0));
    let frame = |app: &mut crate::TextureCraftApp| {
        let deadline = Instant::now() + Duration::from_secs(10);
        let effects = super::output(app);
        loop {
            context
                .run_ui(Default::default(), |ui| {
                    let _ = super::advance_cpu(app, ui.ctx(), rect);
                })
                .drop_without_applying_deltas();
            assert!(app.render.cpu_error.is_none(), "{:?}", app.render.cpu_error);
            if app.render.samples == 2 && app.render.shown_output == Some(effects) {
                break;
            }

            assert!(Instant::now() < deadline, "the requested CPU frame never arrived");
            std::thread::yield_now();
        }
    };
    frame(&mut app);
    let job = app.render.job.as_ref().unwrap().latest.clone();
    let elapsed = app.render.elapsed;
    let baseline = app.render.shown.as_ref().unwrap().2.clone();
    let inject_failure = |output: super::Output| {
        *job.lock().unwrap() = Some(Err(super::FrameError::Resolve(output.1, "injected resolve allocation failure".into())));
    };
    let disabled = super::output(&app);

    // The pass that meets the failure speaks it once through the window's status node, away from the focus
    inject_failure(disabled);
    context.enable_accesskit();
    let status = context.run_ui(Default::default(), |ui| {
        let _ = super::advance_cpu(&mut app, ui.ctx(), rect);
    });
    let announcement = status.platform_output.accesskit_update.as_ref().unwrap().nodes.iter().any(|(_, node)| {
        node.label().is_some_and(|label| label.contains("injected resolve allocation failure")) && node.live() == Some(egui::accesskit::Live::Polite)
    });
    status.drop_without_applying_deltas();
    assert!(app.render.effect_error(disabled.1).is_some(), "even the default resolve can fail recoverably");
    assert!(Arc::ptr_eq(&job, &app.render.job.as_ref().unwrap().latest), "a default resolve failure must keep the finished render");
    assert!(announcement, "the CPU resolve error is announced away from focus");
    assert!(app.render.cpu_failure_news.is_none(), "it is spoken once");

    texturecraft_engine::execute(&mut app.session, "display.set", &serde_json::json!({"postEffects": true, "vignette": 1.0})).unwrap();
    frame(&mut app);

    assert!(Arc::ptr_eq(&job, &app.render.job.as_ref().unwrap().latest), "an effect edit preserves the job and its samples");
    assert_eq!(app.render.elapsed, elapsed);
    let shown = &app.render.shown.as_ref().unwrap().2;
    assert!(shown[0] < baseline[0], "the completed render's corners get darker");
    let png = app.render.encode_shown_png().unwrap();
    assert_eq!(craft::image_codecs::decode(&png).unwrap().to_rgba8(), app.render.shown.as_ref().unwrap().2);

    let failed = super::output(&app);
    inject_failure(failed);
    context
        .run_ui(Default::default(), |ui| {
            let _ = super::advance_cpu(&mut app, ui.ctx(), rect);
        })
        .drop_without_applying_deltas();
    assert!(app.render.effect_error(failed.1).is_some());
    assert!(Arc::ptr_eq(&job, &app.render.job.as_ref().unwrap().latest), "a post-processing failure must keep the finished render");

    texturecraft_engine::execute(&mut app.session, "display.set", &serde_json::json!({"postEffects": false})).unwrap();
    frame(&mut app);
    assert_eq!(app.render.shown.as_ref().unwrap().2, baseline);
    let current = super::output(&app);
    assert!(app.render.effect_error(current.1).is_none());
    assert!(app.render.effect_error(failed.1).is_some(), "a round trip to failed settings can reveal the failure even if native requests coalesce");
    assert!(Arc::ptr_eq(&job, &app.render.job.as_ref().unwrap().latest), "changing effects recovers without tracing again");

    inject_failure(failed);
    context
        .run_ui(Default::default(), |ui| {
            let _ = super::advance_cpu(&mut app, ui.ctx(), rect);
        })
        .drop_without_applying_deltas();
    assert!(app.render.effect_error(current.1).is_none(), "a late failure cannot invalidate the frame for new settings");
    assert!(app.render.effect_error(failed.1).is_some(), "a late failure remains associated with the settings that produced it");
    assert_eq!(app.render.shown.as_ref().unwrap().2, baseline);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn editing_time_in_hours_preserves_an_untouched_limit_and_allows_zero() {
    use egui_kittest::kittest::Queryable;

    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    crate::i18n::set_language("en");
    let creation = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = crate::TextureCraftApp::new(&creation, session());
    app.ui.render.max_seconds = 3600.0;
    app.render.time_unit = super::TimeUnit::Hours;
    let mut harness = egui_kittest::Harness::builder().with_context_setup(crate::framework::install_headless).build_ui_state(
        |ui, app| {
            let budget = super::budget(app);
            super::time_limit(app, ui, budget);
            let _ = ui.button("Other control");
        },
        app,
    );

    let field = harness.get_by_role_and_label(egui::Role::SpinButton, "Maximum time");
    assert!(field.value().unwrap().parse::<f64>().unwrap() > 0.0);
    field.click();
    harness.run();
    harness.get_by_role_and_label(egui::Role::Button, "Other control").click();
    harness.run();
    assert_eq!(harness.state().ui.render.max_seconds, 3600.0);

    harness.get_by_role_and_label(egui::Role::SpinButton, "Maximum time").click();
    harness.run();
    harness.event(egui::Event::Text("0".into()));
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert_eq!(harness.state().ui.render.max_seconds, 0.0);
}

#[test]
fn render_limits_stop_at_the_first_target_after_the_sample_floor() {
    let budget = super::Budget { samples: 256, seconds: 10.0 };
    assert_eq!(budget.remaining(1, 10.0), 3, "a timed render must still build a minimally sampled picture");
    assert_eq!(budget.remaining(4, 9.999), 252);
    assert_eq!(budget.remaining(4, 10.0), 0, "the clock stops the render below its sample target");
    assert_eq!(budget.remaining(256, 0.0), 0, "samples can finish the render before the clock");

    let tiny = super::Budget { samples: 1, ..budget };
    assert_eq!(tiny.remaining(1, 10.0), 0, "the floor respects a smaller sample target");
    let unlimited = super::Budget { seconds: 0.0, ..budget };
    assert_eq!(unlimited.remaining(4, 3600.0), 252);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_paused_cpu_display_edit_resolves_at_the_sample_limit_without_another_pass() {
    let harness = egui_kittest::Harness::builder()
        .with_context_setup(crate::framework::install_headless)
        .build_eframe(|context| crate::TextureCraftApp::new(context, session()));
    let app = harness.into_state();
    let mut work = super::work(&app, (16, 16)).unwrap();
    let mut request = super::request(&app);
    request.budget.samples = 1;

    let first = work.advance(request, || 0.0).unwrap().unwrap_or_else(|_| panic!("the first frame resolves"));
    assert_eq!(first.samples, 1);

    let mut edited = request;
    edited.output.0 = !edited.output.0;
    edited.paused = true;
    assert!(work.advance(edited, || 0.0).is_none(), "Pause keeps the previous image visible");

    edited.paused = false;
    let resolved = work.advance(edited, || 0.0).expect("Resume resolves changed display settings").unwrap_or_else(|_| panic!("the edited frame resolves"));
    assert_eq!(resolved.samples, 1, "resolving the existing accumulation does not trace another pass");
    assert_eq!(resolved.output, edited.output);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn cpu_render_resumes_and_only_restarts_for_traced_changes() {
    use std::cell::Cell;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let harness = egui_kittest::Harness::builder()
        .with_context_setup(crate::framework::install_headless)
        .build_eframe(|context| crate::TextureCraftApp::new(context, session()));
    let context = harness.ctx.clone();
    let mut app = harness.into_state();
    let mut timed_work = super::work(&app, (16, 16)).unwrap();
    let mut timed_request = super::request(&app);
    timed_request.budget = super::Budget { samples: 128, seconds: 10.0 };
    let tick = Cell::new(0.0);
    let clock = || {
        let now = tick.get();
        tick.set(now + 3000.0);
        now
    };
    for samples in 1..=4 {
        let timed_frame = timed_work.advance(timed_request, clock).unwrap().ok().unwrap();
        assert_eq!(timed_frame.samples, samples);
    }
    assert!(timed_work.advance(timed_request, clock).is_none(), "the CPU stops after the floor when its timing expires");

    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(48.0, 48.0));
    let draw = |app: &mut crate::TextureCraftApp| {
        context.run_ui(Default::default(), |ui| super::show_cpu(app, ui, rect)).drop_without_applying_deltas();
    };
    let finished = |app: &mut crate::TextureCraftApp, samples| {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            draw(app);
            if app.render.samples == samples && app.render.shown_output == Some(super::output(app)) {
                break;
            }

            assert!(app.render.cpu_error.is_none() && Instant::now() < deadline, "CPU render does not reach the requested output");
            std::thread::yield_now();
        }
    };
    app.ui.render.max_samples = 2;
    finished(&mut app, 2);
    let original = app.render.job.as_ref().unwrap().latest.clone();
    let before = app.render.shown.clone();

    super::set_paused(&mut app, &context, true);
    app.ui.render.max_samples = 3;
    app.ui.render.denoise = false;
    draw(&mut app);
    assert_eq!(app.render.shown, before);
    assert_eq!(app.render.samples, 2);
    assert!(app.render.job.as_ref().unwrap().requested.lock().unwrap().paused);

    super::set_paused(&mut app, &context, false);
    finished(&mut app, 3);
    assert!(Arc::ptr_eq(&original, &app.render.job.as_ref().unwrap().latest));
    let elapsed = app.render.elapsed;
    app.ui.render.denoise = true;
    finished(&mut app, 3);
    assert_eq!(app.render.elapsed, elapsed, "resolving Denoise does not sample again");
    assert!(Arc::ptr_eq(&original, &app.render.job.as_ref().unwrap().latest));

    super::set_paused(&mut app, &context, true);
    app.ui.render.bounces += 1;
    draw(&mut app);
    assert_eq!(app.render.samples, 3);
    assert!(Arc::ptr_eq(&original, &app.render.job.as_ref().unwrap().latest));

    super::set_paused(&mut app, &context, false);
    draw(&mut app);
    assert!(!Arc::ptr_eq(&original, &app.render.job.as_ref().unwrap().latest), "the changed scene starts a fresh job on resume");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_late_cpu_pass_keeps_the_paused_picture_until_resume() {
    use std::sync::{Arc, Mutex, atomic::AtomicBool, mpsc};

    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let harness = egui_kittest::Harness::builder()
        .with_context_setup(crate::framework::install_headless)
        .build_eframe(|context| crate::TextureCraftApp::new(context, session()));
    let context = harness.ctx.clone();
    let mut app = harness.into_state();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(48.0, 32.0));
    let size = super::render_size(rect);
    assert!(super::prepare_cpu_materials(&mut app.session, false));
    let render_key = super::key(&app, &super::scene_key(&app.session, true), size);
    let request = super::request(&app);
    let pixel_count = (size.0 * size.1) as usize;
    let before = [10, 20, 30, 255].repeat(pixel_count);
    let later = [40, 50, 60, 255].repeat(pixel_count);
    app.render.shown = Some((size.0, size.1, before.clone()));
    app.render.shown_output = Some(request.output);
    app.render.samples = 1;
    app.render.elapsed = 0.5;
    app.render.texture = Some(context.load_texture(
        "paused CPU render",
        egui::ColorImage::filled([size.0 as usize, size.1 as usize], egui::Color32::from_rgb(10, 20, 30)),
        egui::TextureOptions::LINEAR,
    ));
    let latest = Arc::new(Mutex::new(None));
    let (wake, _receiver) = mpsc::sync_channel(1);
    app.render.job = Some(super::Job {
        key: render_key,
        latest: latest.clone(),
        effects: request.output,
        cancel: Arc::new(AtomicBool::new(false)),
        requested: Arc::new(Mutex::new(request)),
        wake,
    });

    super::set_paused(&mut app, &context, true);
    *latest.lock().unwrap() = Some(Ok(super::Frame { width: size.0, height: size.1, rgba: later.clone(), samples: 2, output: request.output, elapsed: 1.0 }));
    let draw = |app: &mut crate::TextureCraftApp| {
        context.run_ui(Default::default(), |ui| super::show_cpu(app, ui, rect)).drop_without_applying_deltas();
    };
    draw(&mut app);
    assert_eq!(app.render.shown.as_ref().unwrap().2, before);
    assert_eq!((app.render.samples, app.render.elapsed), (1, 0.5));
    assert!(latest.lock().unwrap().is_some(), "the completed pass survives the pause");

    super::set_paused(&mut app, &context, false);
    draw(&mut app);
    assert_eq!(app.render.shown.as_ref().unwrap().2, later);
    assert_eq!((app.render.samples, app.render.elapsed), (2, 1.0));
    assert!(latest.lock().unwrap().is_none(), "the same-scene resume consumes the queued pass");
}

/// A cached environment identifies its source without retaining deleted pixels.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn environment_cache_retains_source_identity_until_replaced() {
    use std::sync::Arc;
    use texturecraft_engine::compose::ImageRes;

    // Hold the language stable during the harness's initial frame
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut app = egui_kittest::Harness::builder()
        .with_context_setup(crate::framework::install_headless)
        .build_eframe(|context| crate::TextureCraftApp::new(context, session()))
        .into_state();
    app.session.doc.project.display.environment = "resource:environment".into();
    let source = Arc::new(ImageRes::new(2, 1, vec![[1.0, 0.0, 0.0, 1.0]; 2], false));
    let original_source = Arc::downgrade(&source);
    app.session.images.insert("environment".into(), source);
    let first_key = gpu_scene_key(&app.session);
    let first = super::trace_scene(&app, false).env;
    assert!(Arc::ptr_eq(&first, &super::trace_scene(&app, false).env), "unchanged images reuse the decoded environment");

    let replacement = Arc::new(ImageRes::new(2, 1, vec![[0.0, 1.0, 0.0, 1.0]; 2], false));
    app.session.images.insert("environment".into(), replacement.clone());

    assert!(original_source.upgrade().is_none(), "replacing the resource releases its decoded pixels immediately");
    assert_ne!(first_key, gpu_scene_key(&app.session), "a new source restarts tracing under the same environment name");
    let second = super::trace_scene(&app, false).env;
    assert!(!Arc::ptr_eq(&first, &second));
    assert_ne!(first.data, second.data, "replacing the image changes the lighting");
    assert!(Arc::ptr_eq(&second, &super::trace_scene(&app, false).env));

    app.session.images.insert("renamed".into(), replacement);
    app.session.doc.project.display.environment = "resource:renamed".into();
    assert!(!Arc::ptr_eq(&second, &super::trace_scene(&app, false).env), "the environment name is also part of the key");
}

/// The display background is drawn into the render, so a new color starts it over.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_new_display_background_restarts_the_render() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut app = egui_kittest::Harness::builder()
        .with_context_setup(crate::framework::install_headless)
        .build_eframe(|context| crate::TextureCraftApp::new(context, session()))
        .into_state();
    let before = super::key(&app, "scene", (64, 64));
    assert_eq!(super::key(&app, "scene", (64, 64)), before);

    app.ui.prefs.background[0] = [0.9, 0.1, 0.1];

    assert_ne!(super::key(&app, "scene", (64, 64)), before);
}

/// Create one harness device, skipping unavailable or non-compute backends.
#[cfg(not(target_arch = "wasm32"))]
fn gpu_app() -> Option<(crate::TextureCraftApp, egui::Context)> {
    gpu_app_with_timestamps(false)
}

#[cfg(not(target_arch = "wasm32"))]
fn gpu_app_with_timestamps(timestamps: bool) -> Option<(crate::TextureCraftApp, egui::Context)> {
    use eframe::egui_wgpu::{RenderState, RendererOptions, WgpuConfiguration, WgpuSetup};
    use egui_kittest::wgpu::{WgpuTestRenderer, default_wgpu_setup};

    let mut setup = default_wgpu_setup();
    if let WgpuSetup::CreateNew(create) = &mut setup {
        let base_descriptor = create.device_descriptor.clone();
        create.device_descriptor = std::sync::Arc::new(move |adapter| {
            let mut descriptor = base_descriptor(adapter);
            let feature = texturecraft_render::wgpu::Features::TIMESTAMP_QUERY;
            descriptor.required_features.set(feature, timestamps && adapter.features().contains(feature));
            descriptor
        });
    }
    let instance = pollster::block_on(setup.new_instance());
    let configuration = WgpuConfiguration { wgpu_setup: setup, ..Default::default() };
    let render_state = match pollster::block_on(RenderState::create(&configuration, &instance, None, RendererOptions::PREDICTABLE)) {
        Ok(render_state) => render_state,
        Err(error) => {
            eprintln!("skipping: could not create the harness GPU device: {error}");
            return None;
        }
    };

    let adapter = render_state.adapter.get_info();
    if !super::GpuTracer::supported(&render_state.device) {
        eprintln!("skipping: harness adapter {} ({:?}) cannot run the GPU tracer", adapter.name, adapter.backend);
        return None;
    }

    eprintln!("GPU lifecycle test adapter: {} ({:?})", adapter.name, adapter.backend);

    // Hold the language stable during the harness's initial frame
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(800.0, 600.0))
        .renderer(WgpuTestRenderer::from_render_state(render_state))
        .with_context_setup(crate::framework::install_headless)
        .build_eframe(|context| crate::TextureCraftApp::new(context, session()));
    let context = harness.ctx.clone();
    let mut app = harness.into_state();
    app.session.update();
    for cache in &mut app.session.caches {
        cache.upload.clear();
    }

    Some((app, context))
}

/// Build a GPU rendering frame at a controlled time without executing its callback.
#[cfg(not(target_arch = "wasm32"))]
fn draw_gpu(app: &mut crate::TextureCraftApp, context: &egui::Context, time: f64) -> egui::FullOutput {
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(128.0, 96.0));
    context.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| {
        // The pass paints what it advanced, as the 3D view does: the texture, and the callback that traces
        let frame = super::advance_gpu(app, ui.ctx(), rect).expect("the GPU traces");
        let frame = match frame.callback {
            Some(callback) => super::RenderFrame::Gpu { texture: frame.texture, callback: Box::new(callback) },
            None => super::RenderFrame::Texture { texture: frame.texture },
        };
        ui.painter().extend(super::paint(&frame, rect));
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn submit_gpu_frame(render: &eframe::egui_wgpu::RenderState, context: &egui::Context, output: egui::FullOutput) {
    let (commands, encoder, target) = encode_gpu_frame(render, context, output, true);
    render.queue.submit(commands.into_iter().chain([encoder.finish()]));
    drop(target);
}

#[cfg(not(target_arch = "wasm32"))]
fn prepare_gpu_frame(
    render: &eframe::egui_wgpu::RenderState,
    context: &egui::Context,
    output: egui::FullOutput,
) -> (Vec<texturecraft_render::wgpu::CommandBuffer>, texturecraft_render::wgpu::CommandEncoder) {
    let (commands, encoder, _) = encode_gpu_frame(render, context, output, false);
    (commands, encoder)
}

#[cfg(not(target_arch = "wasm32"))]
fn encode_gpu_frame(
    render: &eframe::egui_wgpu::RenderState,
    context: &egui::Context,
    mut output: egui::FullOutput,
    paint: bool,
) -> (Vec<texturecraft_render::wgpu::CommandBuffer>, texturecraft_render::wgpu::CommandEncoder, Option<texturecraft_render::wgpu::Texture>) {
    // The prepare-only path models a surface failure after callback preparation but before a render pass.
    output.textures_delta.clear();
    let screen = super::ScreenDescriptor { size_in_pixels: [128, 96], pixels_per_point: output.pixels_per_point };
    let jobs = context.tessellate(output.shapes, output.pixels_per_point);
    let mut encoder = render.device.create_command_encoder(&Default::default());
    let target = paint.then(|| {
        render.device.create_texture(&texturecraft_render::wgpu::TextureDescriptor {
            label: Some("render-mode-test-target"),
            size: texturecraft_render::wgpu::Extent3d { width: screen.size_in_pixels[0], height: screen.size_in_pixels[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: texturecraft_render::wgpu::TextureDimension::D2,
            format: render.target_format,
            usage: texturecraft_render::wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[render.target_format],
        })
    });
    let mut renderer = render.renderer.write();
    let commands = renderer.update_buffers(&render.device, &render.queue, &mut encoder, &jobs, &screen);
    if let Some(target) = &target {
        let view = target.create_view(&Default::default());
        let mut pass = encoder
            .begin_render_pass(&texturecraft_render::wgpu::RenderPassDescriptor {
                label: Some("render-mode-test-pass"),
                color_attachments: &[Some(texturecraft_render::wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: texturecraft_render::wgpu::Operations {
                        load: texturecraft_render::wgpu::LoadOp::Clear(texturecraft_render::wgpu::Color::TRANSPARENT),
                        store: texturecraft_render::wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                ..Default::default()
            })
            .forget_lifetime();
        renderer.render(&mut pass, &jobs, &screen);
    }
    (commands, encoder, target)
}

#[cfg(not(target_arch = "wasm32"))]
fn report_gpu_error(app: &crate::TextureCraftApp, error: &str) {
    let output = super::output(app);
    app.render.gpu.as_ref().unwrap().status.lock().unwrap().error = Some((output.1, error.into()));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn post_effect_edit_keeps_the_first_samples_after_displacement_preparation() {
    let Some((mut app, context)) = gpu_app() else { return };
    app.session.doc.project.display.displacement = true;
    texturecraft_engine::execute(&mut app.session, "layer.add.fill", &serde_json::json!({"height": 0.8})).unwrap();
    let previous_revision = app.session.caches[0].revision;

    // The last height tile changes the composite revision in the frame that starts tracing
    for _ in 0..64 {
        draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();
        if app.render.gpu.is_some() {
            break;
        }
    }

    assert_ne!(app.session.caches[0].revision, previous_revision);
    let view = app.render.gpu.as_ref().unwrap();
    view.status.lock().unwrap().samples = 1;

    texturecraft_engine::execute(&mut app.session, "display.set", &serde_json::json!({"postEffects": true, "vignette": 1.0})).unwrap();
    draw_gpu(&mut app, &context, 0.01).drop_without_applying_deltas();

    assert_eq!(app.render.samples, 1, "an effect edit must retain the first sample of the prepared geometry");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn post_effect_edits_update_the_finished_gpu_render_and_readback() {
    let Some((mut app, context)) = gpu_app() else { return };
    let render = app.render_state.clone().unwrap();
    let draw = |app: &mut crate::TextureCraftApp, time| submit_gpu_frame(&render, &context, draw_gpu(app, &context, time));
    let trace_work = || {
        let renderer = render.renderer.read();
        let trace = renderer.callback_resources.get::<super::TraceState>().unwrap();
        (trace.resets, trace.sampling_passes)
    };
    app.ui.render.max_samples = 1;
    app.ui.render.denoise = true;
    draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();
    draw(&mut app, MOTION_SETTLE_S + 0.1);
    let before_edit = trace_work();
    assert_eq!(before_edit, (1, 1), "the initial callback resets and traces");
    let view = app.render.gpu.as_ref().unwrap();
    assert_eq!(view.status.lock().unwrap().samples, 1);
    let (_, _, before) = super::Readback::blocking(&render.device, &render.queue, &view.out).unwrap();
    let key = view.key.clone();
    *view.read.lock().unwrap() = super::Read::Wanted;

    texturecraft_engine::execute(&mut app.session, "display.set", &serde_json::json!({"postEffects": true, "vignette": 1.0})).unwrap();
    draw(&mut app, MOTION_SETTLE_S + 0.2);

    let view = app.render.gpu.as_ref().unwrap();
    assert_eq!(view.key, key, "effect edits keep the accumulation");
    assert_eq!(app.render.samples, 1, "there is no frame at zero samples");
    assert_eq!(trace_work(), before_edit, "the edited callback neither resets nor traces again");
    let (_, _, shown) = super::Readback::blocking(&render.device, &render.queue, &view.out).unwrap();
    assert!(shown[0] < before[0], "effect edits refresh the output texture after sampling ends");
    assert!(matches!(*view.read.lock().unwrap(), super::Read::Wanted), "the save waits for the updated resolve to be shown");
    draw(&mut app, MOTION_SETTLE_S + 0.21);
    let view = app.render.gpu.as_ref().unwrap();
    let readback = match std::mem::take(&mut *view.read.lock().unwrap()) {
        super::Read::Copied(readback) => {
            readback.map();
            readback
        }
        super::Read::Mapping(readback) => readback,
        _ => panic!("Save render copies the updated texture after its resolve is shown"),
    };
    render.device.poll(texturecraft_render::wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
    assert_eq!(readback.take().flatten().unwrap().2, shown);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn saving_a_paused_gpu_frame_keeps_its_pixels_across_resume() {
    let Some((mut app, context)) = gpu_app() else { return };
    let render = app.render_state.clone().unwrap();
    let draw = |app: &mut crate::TextureCraftApp, time| submit_gpu_frame(&render, &context, draw_gpu(app, &context, time));
    app.ui.render.max_samples = 1;
    app.ui.render.denoise = false;
    app.session.doc.project.display.env_opacity = 0.0;
    app.ui.prefs.background = [[0.0; 3]; 2];

    draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();
    let settled = MOTION_SETTLE_S + 0.1;
    draw(&mut app, settled);
    super::set_paused(&mut app, &context, true);
    draw_gpu(&mut app, &context, settled + 0.01).drop_without_applying_deltas();

    let view = app.render.gpu.as_ref().unwrap();
    assert!(view.held.is_none(), "the visible source is the regular output that resume will rewrite");
    let (width, height, original) = super::Readback::blocking(&render.device, &render.queue, view.shown_texture()).unwrap();
    view.request_save(&render);

    // Resume before another paused draw can service a queued save
    app.ui.prefs.background = [[1.0, 0.0, 0.0]; 2];
    super::set_paused(&mut app, &context, false);
    draw(&mut app, settled + 0.02);

    let view = app.render.gpu.as_ref().unwrap();
    assert_eq!(view.size, (width, height));
    let (_, _, resumed) = super::Readback::blocking(&render.device, &render.queue, &view.out).unwrap();
    assert_ne!(resumed, original, "the resumed callback rendered the changed scene into that output");

    let readback = match std::mem::take(&mut *view.read.lock().unwrap()) {
        super::Read::Copied(readback) => {
            readback.map();
            readback
        }
        super::Read::Mapping(readback) => readback,
        _ => panic!("the accepted pause save did not produce a readback"),
    };
    render.device.poll(texturecraft_render::wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
    assert_eq!(readback.take().flatten().unwrap(), (width, height, original), "Save captured the frame shown before resuming");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn saving_a_paused_gpu_frame_finishes_once_after_a_resize_on_resume() {
    let Some((mut app, context)) = gpu_app() else { return };
    let render = app.render_state.clone().unwrap();
    draw_settled_gpu_frame(&mut app, &context, &render);
    super::set_paused(&mut app, &context, true);

    let view = app.render.gpu.as_ref().unwrap();
    let (width, height, pixels) = super::Readback::blocking(&render.device, &render.queue, view.shown_texture()).unwrap();
    let draw_resized = |app: &mut crate::TextureCraftApp, time, size| {
        let resized = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let output = context.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| {
            assert!(super::show_gpu(app, ui, resized));
        });
        submit_gpu_frame(&render, &context, output);
    };
    let settled = MOTION_SETTLE_S + 0.1;
    let first_size = egui::vec2(96.0, 80.0);
    let second_size = egui::vec2(80.0, 64.0);
    draw_resized(&mut app, settled + 0.01, first_size);
    let view = app.render.gpu.as_ref().unwrap();
    assert_eq!(view.size, (width, height), "the size change stays deferred during Pause");
    view.request_save(&render);
    assert!(matches!(*view.read.lock().unwrap(), super::Read::Copied(_)));

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("paused.png");
    let answer = path.clone();

    super::set_paused(&mut app, &context, false);
    draw_resized(&mut app, settled + 0.02, first_size);
    let view = app.render.gpu.as_ref().unwrap();
    assert_eq!(view.size, (96, 80), "Resume actually replaces the output texture");
    assert!(matches!(*view.read.lock().unwrap(), super::Read::Mapping(_)));
    render.device.poll(texturecraft_render::wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
    draw_resized(&mut app, settled + 0.03, second_size);
    assert_eq!(app.render.gpu.as_ref().unwrap().size, (80, 64));
    assert_eq!(pending_file_picks(&app), 1, "the old frame reaches Save after Resume");
    answer_save(&mut app, answer);

    let decoded = craft::image_codecs::decode(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(decoded.dimensions(), (width, height));
    assert_eq!(decoded.to_rgba8(), pixels);

    draw_resized(&mut app, settled + 0.04, second_size);
    assert_eq!(pending_file_picks(&app), 0, "the paused save is delivered exactly once");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn saving_while_an_active_resize_holds_the_previous_frame_uses_the_shown_pixels() {
    use texturecraft_render::wgpu::PollType;

    let Some((mut app, context)) = gpu_app() else { return };
    let render = app.render_state.clone().unwrap();
    draw_settled_gpu_frame(&mut app, &context, &render);
    let original = super::Readback::blocking(&render.device, &render.queue, app.render.gpu.as_ref().unwrap().shown_texture()).unwrap();

    let larger = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(160.0, 120.0));
    let draw_larger = |app: &mut crate::TextureCraftApp, time| {
        context.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| assert!(super::show_gpu(app, ui, larger)))
    };
    submit_gpu_frame(&render, &context, draw_larger(&mut app, MOTION_SETTLE_S + 0.2));
    let queued = draw_larger(&mut app, MOTION_SETTLE_S + 0.21);

    let view = app.render.gpu.as_ref().unwrap();
    assert_eq!(view.size, (160, 120));
    assert_eq!(app.render.samples, 1);
    assert!(view.held.is_some() && !app.render.is_paused());
    view.request_save(&render);
    let super::Read::Copied(readback) = std::mem::take(&mut *view.read.lock().unwrap()) else {
        panic!("Save must copy the displayed frame before the active callback can replace it");
    };

    submit_gpu_frame(&render, &context, queued);
    readback.map();
    render.device.poll(PollType::Wait { submission_index: None, timeout: None }).unwrap();
    assert_eq!(readback.take().flatten().unwrap(), original);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn pausing_before_a_shrunk_view_resolves_keeps_the_previous_picture_for_save() {
    let Some((mut app, context)) = gpu_app() else { return };
    let render = app.render_state.clone().unwrap();
    draw_settled_gpu_frame(&mut app, &context, &render);
    let view = app.render.gpu.as_ref().unwrap();
    let original = super::Readback::blocking(&render.device, &render.queue, view.shown_texture()).unwrap();
    let shown = view.texture;
    let prior_samples = view.status.lock().unwrap().samples;
    assert!(prior_samples > 0, "the held picture must come from a completed trace");

    let smaller = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(96.0, 80.0));
    let output = context.run_ui(egui::RawInput { time: Some(MOTION_SETTLE_S + 0.2), ..Default::default() }, |ui| {
        assert!(super::show_gpu(&mut app, ui, smaller));
    });
    super::set_paused(&mut app, &context, true);
    submit_gpu_frame(&render, &context, output);
    draw_gpu(&mut app, &context, 1.0).drop_without_applying_deltas();

    let view = app.render.gpu.as_ref().unwrap();
    assert_eq!(view.size, (96, 80));
    assert_eq!(view.status.lock().unwrap().samples, prior_samples, "Pause skipped the callback for the new texture");
    assert_eq!(view.held, Some(shown));
    view.request_save(&render);
    draw_gpu(&mut app, &context, 1.01).drop_without_applying_deltas();

    let view = app.render.gpu.as_ref().unwrap();
    let read = view.read.lock().unwrap();
    let super::Read::Mapping(readback) = &*read else { panic!("the paused view must map the retained image") };
    render.device.poll(texturecraft_render::wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
    assert_eq!(readback.take().flatten().unwrap(), original);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn pausing_captures_an_active_save_before_the_queued_callback() {
    let Some((mut app, context)) = gpu_app() else { return };
    let render = app.render_state.clone().unwrap();
    let trace_work = || {
        let renderer = render.renderer.read();
        let trace = renderer.callback_resources.get::<super::TraceState>().unwrap();
        (trace.resets, trace.sampling_passes)
    };
    app.ui.render.max_samples = 1;
    app.ui.render.denoise = false;
    app.session.doc.project.display.env_opacity = 0.0;
    app.ui.prefs.background = [[0.0; 3]; 2];
    draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();
    let settled = MOTION_SETTLE_S + 0.1;
    submit_gpu_frame(&render, &context, draw_gpu(&mut app, &context, settled));

    let view = app.render.gpu.as_ref().unwrap();
    assert!(view.held.is_none());
    let (width, height, original) = super::Readback::blocking(&render.device, &render.queue, view.shown_texture()).unwrap();
    let before_pause = trace_work();
    app.ui.render.max_samples = 2;
    let queued = draw_gpu(&mut app, &context, settled + 0.01);
    let view = app.render.gpu.as_ref().unwrap();
    view.request_save(&render);
    assert!(matches!(*view.read.lock().unwrap(), super::Read::Wanted));

    super::set_paused(&mut app, &context, true);
    submit_gpu_frame(&render, &context, queued);
    assert_eq!(trace_work(), before_pause, "the queued callback does not reset or sample after Pause");

    // Resume with a same-size scene edit before any paused frame can service the save
    app.ui.prefs.background = [[1.0, 0.0, 0.0]; 2];
    super::set_paused(&mut app, &context, false);
    submit_gpu_frame(&render, &context, draw_gpu(&mut app, &context, settled + 0.02));
    let view = app.render.gpu.as_ref().unwrap();
    assert_eq!(view.size, (width, height));
    let (_, _, resumed) = super::Readback::blocking(&render.device, &render.queue, &view.out).unwrap();
    assert_ne!(resumed, original, "the resumed callback rewrites the same output");

    let read = view.read.lock().unwrap();
    let super::Read::Mapping(readback) = &*read else {
        panic!("the resumed draw did not start mapping the copy submitted at Pause");
    };
    render.device.poll(texturecraft_render::wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
    assert_eq!(readback.take().flatten().unwrap(), (width, height, original), "the accepted save kept the pre-pause frame");
    drop(read);

    let dialogs = pending_file_picks(&app);
    submit_gpu_frame(&render, &context, draw_gpu(&mut app, &context, settled + 0.03));
    assert_eq!(pending_file_picks(&app), dialogs + 1, "the completed save queues one dialog");
    submit_gpu_frame(&render, &context, draw_gpu(&mut app, &context, settled + 0.04));
    assert_eq!(pending_file_picks(&app), dialogs + 1);
    assert!(matches!(*app.render.gpu.as_ref().unwrap().read.lock().unwrap(), super::Read::Idle));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_submitted_gpu_save_finishes_once_after_render_retirement() {
    use crate::state::Mode;

    for mode in [Mode::Rendering, Mode::Painting] {
        let Some((mut app, context)) = gpu_app() else { return };
        let render = app.render_state.clone().unwrap();
        draw_settled_gpu_frame(&mut app, &context, &render);
        let view = app.render.gpu.as_ref().unwrap();
        let original = super::Readback::blocking(&render.device, &render.queue, view.shown_texture()).unwrap();
        let queued = queue_gpu_save(&mut app, &context);
        submit_gpu_frame(&render, &context, queued);

        // Leaving Rendering exercises an already-mapping save, while selecting CPU exercises a submitted copy
        if mode == Mode::Painting {
            draw_gpu(&mut app, &context, MOTION_SETTLE_S + 0.3).drop_without_applying_deltas();
        }
        app.ui.mode = mode;
        app.ui.render.cpu = mode == Mode::Rendering;
        draw_viewport(&mut app, &context);
        assert!(app.render.gpu.is_none(), "retirement releases the GPU view before readback finishes");
        let awaiting = app.render.retired_save.as_ref().unwrap().clone();
        if mode == Mode::Rendering {
            assert!(matches!(*awaiting.lock().unwrap(), super::Read::Copied(_)));
            draw_viewport(&mut app, &context);
        }

        let read = awaiting.lock().unwrap();
        let super::Read::Mapping(readback) = &*read else { panic!("the same-project viewport must map the accepted copy") };
        render.device.poll(texturecraft_render::wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
        assert_eq!(readback.take().flatten().unwrap(), original);
        drop(read);
        drop(awaiting);

        let dialogs = pending_file_picks(&app);
        draw_viewport(&mut app, &context);
        assert_eq!(pending_file_picks(&app), dialogs + 1, "the retired view's result is handed to Save");
        assert!(app.render.retired_save.is_none());
        draw_viewport(&mut app, &context);
        assert_eq!(pending_file_picks(&app), dialogs + 1, "later viewport updates cannot complete the same save again");
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_gpu_save_awaiting_a_frame_finishes_from_the_last_shown_image_on_retirement() {
    let Some((mut app, context)) = gpu_app() else { return };
    let render = app.render_state.clone().unwrap();
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    draw_settled_gpu_frame(&mut app, &context, &render);
    let original = super::Readback::blocking(&render.device, &render.queue, app.render.gpu.as_ref().unwrap().shown_texture()).unwrap();
    let queued = queue_gpu_save(&mut app, &context);

    app.ui.mode = crate::state::Mode::Rendering;
    app.ui.render.cpu = true;
    let dialogs = pending_file_picks(&app);
    draw_viewport(&mut app, &context);
    queued.drop_without_applying_deltas();

    assert!(app.render.gpu.is_none());
    let awaiting = app.render.retired_save.as_ref().unwrap().clone();
    assert!(
        matches!(*awaiting.lock().unwrap(), super::Read::Copied(_)),
        "retirement submits a separate copy instead of retaining an unsubmitted callback copy"
    );
    draw_viewport(&mut app, &context);
    let read = awaiting.lock().unwrap();
    let super::Read::Mapping(readback) = &*read else { panic!("the standalone copy should be mapped") };
    render.device.poll(texturecraft_render::wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
    assert_eq!(readback.take().flatten().unwrap(), original, "the dropped frame still saves the last image that was shown");
    drop(read);
    drop(awaiting);

    draw_viewport(&mut app, &context);
    assert_eq!(pending_file_picks(&app), dialogs + 1);
    assert!(app.render.retired_save.is_none());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_retired_gpu_save_cannot_complete_for_a_replacement_project() {
    let Some((mut app, context)) = gpu_app() else { return };
    let render = app.render_state.clone().unwrap();
    draw_settled_gpu_frame(&mut app, &context, &render);
    let queued = queue_gpu_save(&mut app, &context);
    submit_gpu_frame(&render, &context, queued);
    app.ui.mode = crate::state::Mode::Painting;
    draw_viewport(&mut app, &context);
    draw_viewport(&mut app, &context);

    // The readback may already have finished during either viewport draw. Take the baseline only after those
    // opportunities to finish, then verify that waiting on any remaining retired readback does not offer it to
    // the replacement project.
    let dialogs = pending_file_picks(&app);
    let project = app.session.project_id;
    app.session = session();
    assert_ne!(app.session.project_id, project);
    render.device.poll(texturecraft_render::wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
    draw_viewport(&mut app, &context);

    assert!(app.render.retired_save.is_none());
    assert_eq!(pending_file_picks(&app), dialogs, "the replacement project never receives the earlier readback");
}

#[cfg(not(target_arch = "wasm32"))]
fn draw_settled_gpu_frame(app: &mut crate::TextureCraftApp, context: &egui::Context, render: &eframe::egui_wgpu::RenderState) {
    app.ui.mode = crate::state::Mode::Rendering;
    app.ui.render.max_samples = 1;
    app.ui.render.denoise = false;
    draw_gpu(app, context, 0.0).drop_without_applying_deltas();
    submit_gpu_frame(render, context, draw_gpu(app, context, MOTION_SETTLE_S + 0.1));
}

#[cfg(not(target_arch = "wasm32"))]
fn queue_gpu_save(app: &mut crate::TextureCraftApp, context: &egui::Context) -> egui::FullOutput {
    let queued = draw_gpu(app, context, MOTION_SETTLE_S + 0.2);
    let view = app.render.gpu.as_ref().unwrap();
    view.request_save(app.render_state.as_ref().unwrap());
    assert!(matches!(*view.read.lock().unwrap(), super::Read::Wanted));
    queued
}

#[cfg(not(target_arch = "wasm32"))]
fn draw_viewport(app: &mut crate::TextureCraftApp, context: &egui::Context) {
    // The direct viewport harness must supply the same frame commands as the app hook.
    app.before_input(context);
    super::poll_retired_save(app, context);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(128.0, 96.0));
    context
        .run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| crate::viewport::central(app, ui, true))
        .drop_without_applying_deltas();
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_queued_gpu_scene_change_does_not_reset_after_pause() {
    let Some((mut app, context)) = gpu_app() else { return };
    let render = app.render_state.clone().unwrap();
    let trace_work = || {
        let renderer = render.renderer.read();
        let trace = renderer.callback_resources.get::<super::TraceState>().unwrap();
        (trace.resets, trace.sampling_passes)
    };
    app.ui.mode = crate::state::Mode::Rendering;
    app.ui.render.max_samples = 1;
    super::poll_retired_save(&mut app, &context);
    draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();
    submit_gpu_frame(&render, &context, draw_gpu(&mut app, &context, MOTION_SETTLE_S + 0.1));
    let before = trace_work();

    app.ui.render.bounces += 1;
    let queued = draw_gpu(&mut app, &context, MOTION_SETTLE_S + 0.11);
    super::set_paused(&mut app, &context, true);
    submit_gpu_frame(&render, &context, queued);
    assert_eq!(trace_work(), before, "a queued callback cannot sync or reset its changed scene after Pause");

    super::set_paused(&mut app, &context, false);
    submit_gpu_frame(&render, &context, draw_gpu(&mut app, &context, MOTION_SETTLE_S + 0.12));
    let after_resume = trace_work();
    assert_eq!(after_resume.0, before.0 + 1, "the changed scene resets once after Resume");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn gpu_limits_and_pause_control_the_callbacks_without_losing_the_picture() {
    let Some((mut app, context)) = gpu_app() else { return };
    let render = app.render_state.clone().unwrap();
    let draw = |app: &mut crate::TextureCraftApp, time| submit_gpu_frame(&render, &context, draw_gpu(app, &context, time));
    let traced = || {
        let renderer = render.renderer.read();
        let trace = renderer.callback_resources.get::<super::TraceState>().unwrap();
        (trace.resets, trace.sampling_passes, trace.resolved.unwrap())
    };

    app.ui.mode = crate::state::Mode::Rendering;
    super::poll_retired_save(&mut app, &context);
    app.ui.render.max_samples = 1;
    draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();
    draw(&mut app, 0.3);
    let (resets, passes, (samples, _)) = traced();
    assert_eq!(samples, 1);

    app.ui.render.max_samples = 2;
    draw(&mut app, 0.31);
    let (raised_resets, raised_passes, (samples, _)) = traced();
    assert_eq!((raised_resets, raised_passes, samples), (resets, passes + 1, 2));

    app.ui.render.denoise = false;
    draw(&mut app, 0.32);
    assert_eq!(traced(), (resets, raised_passes, (2, super::output(&app))));

    let stopped = traced();
    let (stopped_resets, stopped_passes, (stopped_samples, _)) = stopped;
    app.ui.render.max_samples = 128;
    let queued = draw_gpu(&mut app, &context, 0.33);
    app.ui.render.max_seconds = 10.0;
    super::refresh_gpu_budget(&app);
    submit_gpu_frame(&render, &context, queued);
    draw(&mut app, 10.34);
    let status = crate::control::handle(&mut app, &context, "ui.inspect", &serde_json::Value::Null);
    assert_eq!(status["result"]["renderStatus"]["timeLimitBlocked"], true);
    assert!(!app.ui.render.cpu && app.render.job.is_none(), "the limit must preserve the selected GPU");
    assert_eq!(traced(), stopped, "an unavailable limit holds even an already queued GPU pass");
    texturecraft_engine::execute(&mut app.session, "display.set", &serde_json::json!({"postEffects": true, "vignette": 1.0})).unwrap();
    draw(&mut app, 10.345);
    let view = app.render.gpu.as_ref().unwrap();
    let resolved_output = view.status.lock().unwrap().resolved_output.map(|(_, resolved)| resolved).unwrap();
    assert_ne!(resolved_output, super::output(&app), "the exhausted time budget leaves the previous output shown");
    assert!(super::gpu_time_blocked(&app));
    let view = app.render.gpu.as_ref().unwrap();
    let saved = super::Readback::blocking(&render.device, &render.queue, view.shown_texture()).unwrap();
    view.request_save(&render);
    assert!(matches!(*view.read.lock().unwrap(), super::Read::Wanted));
    draw(&mut app, 10.35);
    let view = app.render.gpu.as_ref().unwrap();
    let readback = match std::mem::take(&mut *view.read.lock().unwrap()) {
        super::Read::Copied(readback) => {
            readback.map();
            readback
        }
        super::Read::Mapping(readback) => readback,
        _ => panic!("the next submitted callback must copy the shown frame"),
    };
    render.device.poll(texturecraft_render::wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
    assert_eq!(readback.take().flatten().unwrap(), saved);

    app.ui.render.max_seconds = 0.0;
    app.ui.render.max_samples = stopped_samples + 1;
    let queued = draw_gpu(&mut app, &context, 10.36);
    super::set_paused(&mut app, &context, true);
    submit_gpu_frame(&render, &context, queued);
    assert_eq!(traced(), stopped, "a queued callback honors pause before encoding any sampling commands");

    let key = app.render.gpu.as_ref().unwrap().key.clone();
    let mut paused = context.run_ui(egui::RawInput { time: Some(12.0), ..Default::default() }, |ui| crate::viewport::central(&mut app, ui, true));
    paused.textures_delta.clear();
    let jobs = context.tessellate(paused.shapes, paused.pixels_per_point);
    assert!(
        !jobs.iter().any(|job| matches!(job.primitive, egui::epaint::Primitive::Callback(_))),
        "the paused viewport submits neither path tracing nor the hidden raster view"
    );
    assert_eq!(app.render.gpu.as_ref().unwrap().key, key);
    assert_eq!(app.render.samples, stopped_samples);

    super::set_paused(&mut app, &context, false);
    draw(&mut app, 12.01);
    assert_eq!(traced(), (stopped_resets, stopped_passes + 1, (stopped_samples + 1, super::output(&app))));

    super::set_paused(&mut app, &context, true);
    app.ui.render.bounces += 1;
    let retained = traced();
    draw(&mut app, 13.0);
    assert_eq!(traced(), retained);
    assert_eq!(app.render.gpu.as_ref().unwrap().key, key, "the paused scene edit leaves the current accumulation alone");

    super::set_paused(&mut app, &context, false);
    draw(&mut app, 13.01);
    assert_eq!(traced().0, stopped_resets + 1, "the changed bounces cause one reset on resume");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn selecting_an_untimed_gpu_keeps_the_cpu_job_and_displayed_image() {
    let Some((mut app, context)) = gpu_app() else { return };
    app.ui.mode = crate::state::Mode::Rendering;
    app.ui.render.cpu = true;
    app.ui.render.max_seconds = 10.0;
    super::poll_retired_save(&mut app, &context);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(128.0, 96.0));
    let draw = |app: &mut crate::TextureCraftApp| {
        context.run_ui(egui::RawInput::default(), |ui| super::show(app, ui, rect)).drop_without_applying_deltas();
    };
    draw(&mut app);
    let job = app.render.job.as_ref().unwrap().latest.clone();
    let texture = context.load_texture("retained CPU frame", egui::ColorImage::filled([1, 1], egui::Color32::BLUE), egui::TextureOptions::LINEAR);
    let texture_id = texture.id();
    app.render.texture = Some(texture);
    let pixels = (1, 1, vec![0, 0, 255, 255]);
    app.render.shown = Some(pixels.clone());

    super::set_paused(&mut app, &context, true);
    app.ui.render.cpu = false;
    draw(&mut app);
    super::set_paused(&mut app, &context, false);
    draw(&mut app);

    let retained = app.render.job.as_ref().unwrap();
    assert!(std::sync::Arc::ptr_eq(&job, &retained.latest));
    assert!(retained.requested.lock().unwrap().paused, "the CPU worker must remain idle until selected again");
    assert_eq!(app.render.texture.as_ref().unwrap().id(), texture_id);
    assert_eq!(app.render.shown.as_ref(), Some(&pixels));
    assert!(app.render.gpu.is_none());
    assert_eq!(app.render.status(&app)["timeLimitBlocked"], true);

    app.ui.render.cpu = true;
    draw(&mut app);
    let resumed = app.render.job.as_ref().unwrap();
    assert!(std::sync::Arc::ptr_eq(&job, &resumed.latest));
    assert!(!resumed.requested.lock().unwrap().paused);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn gpu_timestamp_readback_drains_once_while_the_picture_is_paused() {
    use texturecraft_render::wgpu::PollType;

    let Some((mut app, context)) = gpu_app_with_timestamps(true) else { return };
    let render = app.render_state.clone().unwrap();
    if !super::GpuTime::supported(&render.device, &render.queue) {
        let info = render.adapter.get_info();
        eprintln!("skipping: no timestamp queries for {} ({:?})", info.name, info.backend);
        return;
    }

    app.ui.render.max_samples = 1;
    app.ui.render.max_seconds = 10.0;
    draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();
    submit_gpu_frame(&render, &context, draw_gpu(&mut app, &context, 0.3));
    let status = app.render.gpu.as_ref().unwrap().status.clone();
    assert!(status.lock().unwrap().time.pending(), "the trace and resolve submit a timestamp copy");

    let resolved = {
        let renderer = render.renderer.read();
        renderer.callback_resources.get::<super::TraceState>().unwrap().resolved
    };
    app.ui.render.denoise = !app.ui.render.denoise;
    submit_gpu_frame(&render, &context, draw_gpu(&mut app, &context, 0.31));
    assert!(status.lock().unwrap().time.pending(), "a display edit cannot replace the unread query");
    {
        let renderer = render.renderer.read();
        assert_eq!(renderer.callback_resources.get::<super::TraceState>().unwrap().resolved, resolved);
    }

    super::set_paused(&mut app, &context, true);
    render.device.poll(PollType::Wait { submission_index: None, timeout: None }).unwrap();
    draw_gpu(&mut app, &context, 1000.0).drop_without_applying_deltas();
    let elapsed = app.render.elapsed;
    assert!(status.lock().unwrap().time.can_measure(), "the supported timestamp copy maps successfully");
    assert!(!status.lock().unwrap().time.pending(), "the paused view drains its submitted query");
    assert_eq!(app.render.samples, 1);
    assert!((0.0..1000.0).contains(&elapsed), "the synthetic idle time must never enter the GPU budget");

    draw_gpu(&mut app, &context, 2000.0).drop_without_applying_deltas();
    assert_eq!(app.render.elapsed, elapsed, "the paused readback contributes only once");

    super::set_paused(&mut app, &context, false);
    let draw = |app: &mut crate::TextureCraftApp, time| submit_gpu_frame(&render, &context, draw_gpu(app, &context, time));
    draw(&mut app, 2000.01);
    {
        let status = status.lock().unwrap();
        assert_eq!(status.samples, 1);
        assert!(status.time.pending(), "a display-only resolve submits a timestamp copy");
    }

    app.ui.render.max_samples = 4;
    for frame in 2..=6 {
        render.device.poll(PollType::Wait { submission_index: None, timeout: None }).unwrap();
        draw(&mut app, 2000.0 + f64::from(frame) * 0.01);
    }
    assert_eq!(status.lock().unwrap().samples, 4);
    status.lock().unwrap().time.record_test_ticks(&[0, 2]);
    app.ui.render.max_samples = 8;
    let queued = draw_gpu(&mut app, &context, 2000.07);
    app.ui.render.max_seconds = 1.0;
    super::refresh_gpu_budget(&app);
    submit_gpu_frame(&render, &context, queued);
    assert_eq!(status.lock().unwrap().samples, 4, "lowering the limit takes effect before the queued pass samples");

    status.lock().unwrap().time.record_test_ticks(&[(1 << 36) - 1, 1]);
    draw(&mut app, 2000.08);
    assert!(super::gpu_time_blocked(&app), "the unknown duration holds this accumulation");
    assert_eq!(app.render.elapsed, status.lock().unwrap().time.elapsed(), "elapsed GPU time is published after polling even when the sample limit is reached");
    app.ui.render.bounces += 1;
    draw(&mut app, 2000.09);
    let status = status.lock().unwrap();
    assert!(status.time.can_measure() && status.time.pending(), "a scene reset restores timing on the same device");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn independent_viewports_can_render_while_both_are_open() {
    let Some((first, _first_context)) = gpu_app() else { return };
    let (second, _second_context) = gpu_app().expect("the second viewport can use the same adapter");

    assert!(first.gpu.is_some(), "the first viewport has a renderer");
    assert!(second.gpu.is_some(), "the second viewport has a renderer");
}

/// A frame that runs a second pass steers the samples per frame once, as a frame of one pass does: the second pass
/// has the same frame time, and counting it again would grow the samples twice as fast.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_second_pass_does_not_steer_the_samples_per_frame_again() {
    let Some((mut once, one_pass)) = gpu_app() else { return };
    let (mut twice, two_passes) = gpu_app().expect("the second app can use the same adapter");
    // The samples per frame follow the framework's pass clock (`pass_elapsed`), which its pass hooks keep
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(128.0, 96.0));

    for frame in 0..8 {
        let input = || egui::RawInput { time: Some(f64::from(frame) / 60.0), ..Default::default() };
        one_pass
            .run_ui(input(), |ui| {
                assert!(super::advance_gpu(&mut once, ui.ctx(), rect).is_some());
            })
            .drop_without_applying_deltas();
        let mut passes = 0;
        two_passes
            .run_ui(input(), |ui| {
                passes += 1;
                if ui.ctx().current_pass_index() == 0 {
                    ui.ctx().request_discard("a second pass of the same frame");
                }
                assert!(super::advance_gpu(&mut twice, ui.ctx(), rect).is_some());
            })
            .drop_without_applying_deltas();
        assert_eq!(passes, 2, "the frame reran its pass");
    }

    let (spp_once, spp_twice) = (once.render.gpu.as_ref().unwrap().spp, twice.render.gpu.as_ref().unwrap().spp);
    assert!(spp_once > 1, "quick frames grow the samples per frame");
    assert_eq!(spp_twice, spp_once, "the second passes did not steer them again");
}

/// A first resolved callback must survive a slow frame's switch to full resolution.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn settling_after_the_first_gpu_frame_keeps_its_image() {
    let Some((mut app, context)) = gpu_app() else { return };
    draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();
    let view = app.render.gpu.as_ref().unwrap();
    let previous_texture = view.texture;

    // Model the callback's successful resolve before a slow frame returns to the UI
    view.status.lock().unwrap().samples = 1;
    view.status.lock().unwrap().has_image = true;
    assert!(!view.has_image);

    draw_gpu(&mut app, &context, MOTION_SETTLE_S + 0.1).drop_without_applying_deltas();

    let view = app.render.gpu.as_ref().unwrap();
    assert_eq!(view.size, (128, 96));
    assert!(view.has_image, "resizing must read the completed callback before replacing its status");
    assert_eq!(view.held, Some(previous_texture));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_prepared_but_unpainted_gpu_resolve_is_not_a_displayed_image() {
    let Some((mut app, context)) = gpu_app() else { return };
    let render = app.render_state.clone().unwrap();
    draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();

    let (_commands, _encoder) = prepare_gpu_frame(&render, &context, draw_gpu(&mut app, &context, MOTION_SETTLE_S + 0.1));
    let view = app.render.gpu.as_ref().unwrap();
    let status = view.status.lock().unwrap();
    assert!(status.prepared_resolved.is_some(), "the callback prepared a resolve");
    assert!(status.resolved_output.is_none() && !status.has_image, "no render pass has submitted that resolve yet");
    drop(status);

    let resized = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(64.0, 48.0));
    context
        .run_ui(egui::RawInput { time: Some(MOTION_SETTLE_S + 0.11), ..Default::default() }, |ui| {
            assert!(super::advance_gpu(&mut app, ui.ctx(), resized).is_some());
        })
        .drop_without_applying_deltas();
    let view = app.render.gpu.as_ref().unwrap();
    assert!(!view.has_image && view.held.is_none(), "resize does not preserve the blank replacement output");
    let status = view.status.lock().unwrap();
    assert!(status.retry_trace, "the next callback will reset and retrace work from the dropped encoder");
    assert!(!status.time.pending(), "the abandoned encoder's timestamp readback cannot block the retry");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_dropped_timestamped_prepare_abandons_its_unsubmitted_readback_before_retrying() {
    let Some((mut app, context)) = gpu_app_with_timestamps(true) else { return };
    let render = app.render_state.clone().unwrap();
    if !super::GpuTime::supported(&render.device, &render.queue) {
        let info = render.adapter.get_info();
        eprintln!("skipping: no timestamp queries for {} ({:?})", info.name, info.backend);
        return;
    }

    let (commands, encoder) = prepare_gpu_frame(&render, &context, draw_gpu(&mut app, &context, 0.0));
    {
        let view = app.render.gpu.as_ref().unwrap();
        let status = view.status.lock().unwrap();
        assert!(status.frame_prepared, "the callback prepared trace work");
        assert!(status.time.pending(), "the callback queued a timestamp readback on this encoder");
        assert_eq!(status.samples, 0, "prepared samples are not committed before paint");
    }

    // Model a surface acquisition failure after the callback encoded, but before the encoder was submitted.
    drop(commands);
    drop(encoder);
    let retry = draw_gpu(&mut app, &context, 0.01);
    {
        let view = app.render.gpu.as_ref().unwrap();
        let status = view.status.lock().unwrap();
        assert!(!status.frame_prepared, "the next UI pass retires the unsubmitted frame");
        assert!(!status.time.pending(), "its unsubmitted timestamp readback cannot block new work");
        assert!(status.retry_trace, "the callback retries work dropped with the encoder");
    }

    submit_gpu_frame(&render, &context, retry);
    let view = app.render.gpu.as_ref().unwrap();
    let status = view.status.lock().unwrap();
    assert!(!status.frame_prepared, "paint commits the retried callback");
    assert!(!status.retry_trace, "the retry flag is consumed by the callback");
    assert!(status.samples > 0, "sampling resumes after the dropped frame");
    assert!(status.time.pending(), "the new timestamp query belongs to submitted retry work");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_dropped_noop_prepare_keeps_an_earlier_submitted_timestamp_query() {
    let Some((mut app, context)) = gpu_app_with_timestamps(true) else { return };
    let render = app.render_state.clone().unwrap();
    if !super::GpuTime::supported(&render.device, &render.queue) {
        let info = render.adapter.get_info();
        eprintln!("skipping: no timestamp queries for {} ({:?})", info.name, info.backend);
        return;
    }
    draw_settled_gpu_frame(&mut app, &context, &render);

    // Finish the settled frame's query before installing a distinct submitted query for the
    // callback that will be blocked below.
    render.device.poll(texturecraft_render::wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
    {
        let view = app.render.gpu.as_ref().unwrap();
        let mut status = view.status.lock().unwrap();
        status.time.poll(&render.device);
        assert!(!status.time.pending());
    }

    let queued = draw_gpu(&mut app, &context, MOTION_SETTLE_S + 0.2);
    let view = app.render.gpu.as_ref().unwrap();
    let samples = view.status.lock().unwrap().samples;
    let mut encoder = render.device.create_command_encoder(&Default::default());
    {
        let mut status = view.status.lock().unwrap();
        status.time.submit(&mut encoder, false);
        assert!(status.time.pending());
    }
    render.queue.submit([encoder.finish()]);

    // The callback sees the already-submitted map as pending and encodes no new trace work.
    // A surface miss now drops only this no-op frame.
    let (commands, encoder) = prepare_gpu_frame(&render, &context, queued);
    drop(commands);
    drop(encoder);
    let view = app.render.gpu.as_ref().unwrap();
    let status = view.status.lock().unwrap();
    assert!(!status.frame_prepared, "a no-op callback is not unsubmitted tracer work");
    assert!(!status.retry_trace, "the previous accumulation does not need a reset");
    assert!(status.time.pending(), "the earlier submitted query remains available to poll");
    assert_eq!(status.samples, samples, "a no-op prepare keeps the settled sample count");
    drop(status);

    render.device.poll(texturecraft_render::wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
    {
        let mut status = app.render.gpu.as_ref().unwrap().status.lock().unwrap();
        status.time.poll(&render.device);
        assert!(!status.time.pending(), "the submitted query drains after the dropped no-op encoder");
    }

    app.ui.render.max_samples = samples + 1;
    submit_gpu_frame(&render, &context, draw_gpu(&mut app, &context, MOTION_SETTLE_S + 0.21));
    assert_eq!(app.render.gpu.as_ref().unwrap().status.lock().unwrap().samples, samples + 1, "sampling resumes after the earlier query drains");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn pausing_after_a_resolve_keeps_the_last_painted_image_visible_and_saveable() {
    let Some((mut app, context)) = gpu_app() else { return };
    let render = app.render_state.clone().unwrap();
    draw_settled_gpu_frame(&mut app, &context, &render);

    let texture = {
        let view = app.render.gpu.as_ref().unwrap();
        assert!(view.status.lock().unwrap().has_image, "the callback's paint pass confirmed the resolve");
        assert!(!view.has_image, "the next ordinary advance has not synchronized the view yet");
        view.texture
    };
    super::set_paused(&mut app, &context, true);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(128.0, 96.0));
    let _ = context.run_ui(egui::RawInput { time: Some(MOTION_SETTLE_S + 0.2), ..Default::default() }, |ui| {
        let frame = super::advance_gpu(&mut app, ui.ctx(), rect).expect("the paused GPU view remains active");
        assert_eq!(frame.texture, Some(texture), "Pause keeps the last resolved image on screen");
    });

    let view = app.render.gpu.as_ref().unwrap();
    assert!(view.has_image);
    assert!(super::gpu_save_ready(view.has_image, false), "the paused image remains available to Save render");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn samples_without_a_resolved_image_do_not_hold_a_blank_output_across_resize() {
    let Some((mut app, context)) = gpu_app() else { return };
    draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();
    let view = app.render.gpu.as_ref().unwrap();
    view.status.lock().unwrap().samples = 1;
    assert!(!view.status.lock().unwrap().has_image);

    draw_gpu(&mut app, &context, MOTION_SETTLE_S + 0.1).drop_without_applying_deltas();

    let view = app.render.gpu.as_ref().unwrap();
    assert!(!view.has_image, "sample accounting does not prove that a resolve reached the output texture");
    assert!(view.held.is_none(), "a blank output is not retained as the previous image");
}

/// An error the GPU reports while tracing is shown and the scene stays off the CPU tracer, until it changes.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_gpu_trace_error_is_shown_without_a_cpu_render() {
    let Some((mut app, context)) = gpu_app() else { return };
    draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();
    let error = "The GPU reported an error in GPU path tracing: a test";
    report_gpu_error(&app, error);

    for frame in 1..=2 {
        draw_gpu(&mut app, &context, f64::from(frame) * 0.01).drop_without_applying_deltas();
        assert!(app.render.job.is_none(), "frame {frame}: no CPU render");
        assert_eq!(app.render.gpu_failure.as_ref().map(|(_, shown)| shown.as_str()), Some(error));
    }
    let raised = app.notices.shown().iter().filter(|notice| notice.error && notice.text.contains(error)).count();
    assert_eq!(raised, 1, "the error is told once, not on every frame");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn post_effect_edit_retries_a_failed_gpu_render() {
    let Some((mut app, context)) = gpu_app() else { return };
    draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();
    let error = "The GPU reported an error in GPU path tracing: a test";
    report_gpu_error(&app, error);
    draw_gpu(&mut app, &context, 0.01).drop_without_applying_deltas();
    assert!(app.render.gpu_failure.is_some());

    texturecraft_engine::execute(&mut app.session, "display.set", &serde_json::json!({"postEffects": true, "vignette": 1.0})).unwrap();
    let mut output = draw_gpu(&mut app, &context, 0.02);
    output.textures_delta.clear();
    let jobs = context.tessellate(output.shapes, output.pixels_per_point);

    assert!(app.render.gpu_failure.is_none(), "the changed settings can render after a failure");
    assert!(jobs.iter().any(|job| matches!(job.primitive, egui::epaint::Primitive::Callback(_))), "the failed render gets a new tracing callback");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_paused_denoise_edit_resolves_the_new_output_after_resume_at_the_sample_limit() {
    let Some((mut app, context)) = gpu_app() else { return };
    let render = app.render_state.clone().unwrap();
    app.ui.render.max_samples = 1;
    app.ui.render.denoise = false;
    draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();
    submit_gpu_frame(&render, &context, draw_gpu(&mut app, &context, MOTION_SETTLE_S + 0.1));
    let before = render.renderer.read().callback_resources.get::<super::TraceState>().unwrap().resolved;
    assert_eq!(before, Some((1, super::output(&app))));

    super::set_paused(&mut app, &context, true);
    app.ui.render.denoise = true;
    draw_gpu(&mut app, &context, MOTION_SETTLE_S + 0.2).drop_without_applying_deltas();
    assert_eq!(render.renderer.read().callback_resources.get::<super::TraceState>().unwrap().resolved, before, "Pause preserves the last resolved output");

    super::set_paused(&mut app, &context, false);
    submit_gpu_frame(&render, &context, draw_gpu(&mut app, &context, MOTION_SETTLE_S + 0.3));
    assert_eq!(
        render.renderer.read().callback_resources.get::<super::TraceState>().unwrap().resolved,
        Some((1, super::output(&app))),
        "Resume resolves the changed display settings without another sample"
    );
}

/// After a GPU error the retained image can still be saved: the save reads it back although
/// no more samples are traced
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_failed_gpu_render_still_reads_its_image_back_for_saving() {
    let Some((mut app, context)) = gpu_app() else { return };
    draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();
    let error = "The GPU reported an error in GPU path tracing: a test";
    report_gpu_error(&app, error);
    draw_gpu(&mut app, &context, 0.01).drop_without_applying_deltas();
    assert!(app.render.gpu_failure.is_some());

    // "Save render..." asks for the copy
    *app.render.gpu.as_ref().unwrap().read.lock().unwrap() = super::Read::Wanted;
    draw_gpu(&mut app, &context, 0.02).drop_without_applying_deltas();
    assert!(!matches!(*app.render.gpu.as_ref().unwrap().read.lock().unwrap(), super::Read::Wanted), "the failed render copies its image for the save");
}

/// A save while the failure view shows the retained smaller image copies that image, not the
/// new full-size texture the failed trace never resolved
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_failed_render_saves_the_image_it_shows() {
    let Some((mut app, context)) = gpu_app() else { return };
    let render = app.render_state.clone().unwrap();
    submit_gpu_frame(&render, &context, draw_gpu(&mut app, &context, 0.0));
    let view = app.render.gpu.as_ref().unwrap();
    let retained = (view.out.width(), view.out.height());
    view.status.lock().unwrap().samples = 1;

    // The camera settles: the view grows to full size and keeps the smaller image up
    draw_gpu(&mut app, &context, MOTION_SETTLE_S + 0.1).drop_without_applying_deltas();
    let view = app.render.gpu.as_ref().unwrap();
    assert!(view.held.is_some() && (view.out.width(), view.out.height()) != retained);
    let error = "The GPU reported an error in GPU path tracing: a test";
    report_gpu_error(&app, error);
    draw_gpu(&mut app, &context, MOTION_SETTLE_S + 0.11).drop_without_applying_deltas();
    assert!(app.render.gpu_failure.is_some());

    // "Save render..." asks for the copy: it holds the retained image
    *app.render.gpu.as_ref().unwrap().read.lock().unwrap() = super::Read::Wanted;
    draw_gpu(&mut app, &context, MOTION_SETTLE_S + 0.12).drop_without_applying_deltas();
    let view = app.render.gpu.as_ref().unwrap();
    let read = view.read.lock().unwrap();
    let readback = match &*read {
        super::Read::Copied(readback) => {
            readback.map();
            readback
        }
        super::Read::Mapping(readback) => readback,
        _ => panic!("the failed render copies its image for the save"),
    };
    let device = &app.render_state.as_ref().unwrap().device;
    device.poll(texturecraft_render::wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
    let (width, height, _) = readback.take().flatten().expect("the copy maps");
    assert_eq!((width, height), retained, "the save copies the image on screen");
}

/// An error of the scene traced before a change is not held against the changed scene,
/// which renders on the GPU
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_gpu_trace_error_of_a_previous_scene_is_discarded() {
    let Some((mut app, context)) = gpu_app() else { return };
    draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();
    let error = "The GPU reported an error in GPU path tracing: a test";
    report_gpu_error(&app, error);

    // The scene changes before the next frame reads the error
    texturecraft_engine::execute(&mut app.session, "textureSet.settings", &serde_json::json!({"heightStrength": 5.0})).unwrap();
    app.session.update();
    draw_gpu(&mut app, &context, 0.01).drop_without_applying_deltas();
    assert!(app.render.gpu_failure.is_none() && app.render.gpu_error.is_none(), "the changed scene is not refused");
    assert!(app.render.job.is_none(), "no CPU render");
    assert_eq!(app.render.gpu.as_ref().unwrap().scene_key, gpu_scene_key(&app.session), "the changed scene is traced");
}

/// A finished low-sample render must wake again to release its retained preview.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_low_sample_limit_schedules_the_held_image_timeout() {
    let Some((mut app, context)) = gpu_app() else { return };

    app.ui.render.max_samples = 1;
    draw_gpu(&mut app, &context, 0.0).drop_without_applying_deltas();
    let view = app.render.gpu.as_mut().unwrap();
    view.has_image = true;
    view.status.lock().unwrap().samples = 1;
    let settled_at = MOTION_SETTLE_S + 0.1;
    draw_gpu(&mut app, &context, settled_at).drop_without_applying_deltas();
    app.render.gpu.as_ref().unwrap().status.lock().unwrap().samples = 1;

    for frame in 1..=5 {
        let output = draw_gpu(&mut app, &context, settled_at + f64::from(frame) * 0.01);
        let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        output.drop_without_applying_deltas();
        assert!(delay.as_secs_f64() <= SETTLE_HOLD_MAX_S, "a finished render must wake to release its held image: {delay:?}");
    }

    draw_gpu(&mut app, &context, settled_at + SETTLE_HOLD_MAX_S + 0.01).drop_without_applying_deltas();
    assert!(app.render.gpu.as_ref().unwrap().held.is_none());
}

/// Every composited chunk bumps a revision. The CPU render restarts on it (it reads the
/// composites); the GPU render does not (it copies the display textures when they change,
/// throttled while loading) unless the heights displace its geometry.
#[test]
fn composited_chunks_restart_the_gpu_render_only_when_displaced() {
    let mut session = session();
    let (cpu, gpu) = (scene_key(&session, true), gpu_scene_key(&session));
    session.caches[0].revision += 1;

    assert_ne!(scene_key(&session, true), cpu);
    assert_eq!(gpu_scene_key(&session), gpu, "the GPU scene is kept while textures load");

    session.doc.project.display.displacement = true;
    let displaced = gpu_scene_key(&session);
    session.caches[0].revision += 1;

    assert_ne!(gpu_scene_key(&session), displaced, "displaced geometry follows the heights");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn gpu_owned_edits_reach_the_cpu_tracer_and_displaced_geometry() {
    use serde_json::json;
    use std::sync::Arc;
    use texturecraft_engine::core::Channel;

    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut app = egui_kittest::Harness::builder()
        .with_context_setup(crate::framework::install_headless)
        .build_eframe(|context| crate::TextureCraftApp::new(context, session()))
        .into_state();
    let cpu_revision = app.session.caches[0].revision;
    let flat = super::trace_scene(&app, false);
    assert!(Arc::ptr_eq(&flat.mesh, &app.session.mesh));

    app.session.doc.project.display.displacement = true;
    let cpu_key = scene_key(&app.session, true);
    let displaced_key = gpu_scene_key(&app.session);
    let neutral = super::trace_scene(&app, false);
    texturecraft_engine::execute(&mut app.session, "layer.add.fill", &json!({"color": [0.95, 0.05, 0.05], "height": 0.8})).unwrap();

    assert_eq!(app.session.caches[0].revision, cpu_revision);
    assert_ne!(scene_key(&app.session, true), cpu_key);
    assert_ne!(gpu_scene_key(&app.session), displaced_key);
    assert!((0..64).any(|_| super::prepare_cpu_materials(&mut app.session, true)), "material preparation finishes across frame slices");
    let cpu = super::trace_scene(&app, true);
    let set = &cpu.sets[0].composite;
    let i = app.session.caches[0].gbuf.tri.iter().position(|&tri| tri != texturecraft_engine::geom::NO_TRI).unwrap() as u32;
    let color = set.value(Channel::BaseColor, i % set.resolution, i / set.resolution);
    assert!(color[0] > 0.9 && color[1] < 0.1, "{color:?}");

    let displaced = super::trace_scene(&app, false);
    assert!(Arc::ptr_eq(&cpu.mesh, &displaced.mesh));
    assert_ne!(displaced.mesh.positions, neutral.mesh.positions);
    assert!(super::prepare_cpu_materials(&mut app.session, false));
    let updated = super::trace_scene(&app, false);
    assert_eq!(displaced.mesh.positions, updated.mesh.positions);
}

/// Loading lasts until the composited tiles are uploaded too (the GPU render reads them).
#[test]
fn textures_load_until_their_tiles_are_uploaded() {
    let mut session = session();
    session.caches[0].upload.clear();
    assert!(!textures_loading(&session));

    session.caches[0].upload.insert((0, 0));
    assert!(textures_loading(&session), "a tile waits to be uploaded");

    session.caches[0].upload.clear();
    session.caches[0].invalidate_all();
    assert!(textures_loading(&session), "tiles wait to be composited");
}

/// Motion traces fewer pixels in the view's shape, without shrinking views already at the floor.
#[test]
fn a_moving_camera_traces_smaller_and_a_still_one_at_full_size() {
    for full in [(1600, 900), (1001, 601), (20, 400), (16, 16), (8, 12)] {
        assert_eq!(traced_size(full, false), full, "a still camera traces the whole view");

        let moving = traced_size(full, true);
        assert!(moving.0 <= full.0 && moving.1 <= full.1, "a moving camera never traces more: {full:?} -> {moving:?}");
    }

    for full in [(1600, 900), (1001, 601)] {
        let moving = traced_size(full, true);
        assert!(moving.0 < full.0 && moving.1 < full.1, "a large moving view is traced smaller: {full:?} -> {moving:?}");

        // The traced image is stretched over the view: its shape stays within a pixel of the view's
        let (width_share, height_share) = (f64::from(moving.0) / f64::from(full.0), f64::from(moving.1) / f64::from(full.1));
        assert!((width_share - height_share).abs() * f64::from(full.0.max(full.1)) <= 1.0, "{full:?} -> {moving:?}");
    }

    for tiny in [(16, 16), (8, 12)] {
        assert_eq!(traced_size(tiny, true), tiny, "a view at or under the floor is not shrunk");
    }
    let narrow = traced_size((20, 400), true);
    assert!(narrow.0 >= traced_size((16, 16), true).0, "the narrow side stays at the floor: {narrow:?}");
}

/// Camera changes and unfinished uploads keep the preview small until activity settles.
#[test]
fn motion_starts_on_a_camera_change_and_settles_after_a_moment() {
    let mut motion = Motion::default();
    let mut camera = OrbitCamera::default();
    assert!(motion.moving(&camera, 0.0, false), "a render that just started opens at the smaller size");
    assert!(!motion.moving(&camera, 1.0, false));

    camera.yaw += 0.1;
    assert!(motion.moving(&camera, 2.0, false));
    assert!(motion.moving(&camera, 2.0 + MOTION_SETTLE_S * 0.5, false));
    assert!(!motion.moving(&camera, 2.0 + MOTION_SETTLE_S * 1.5, false));

    assert!(motion.moving(&camera, 5.0, true), "textures still loading count as motion");
    assert!(motion.moving(&camera, 5.0 + MOTION_SETTLE_S * 0.5, false), "and settle a moment after they finish");
    assert!(!motion.moving(&camera, 5.0 + MOTION_SETTLE_S * 1.5, false));
}

/// Either sufficient samples or the deadline replaces the retained preview.
#[test]
fn the_soft_image_stays_until_the_full_size_render_has_samples_or_time_runs_out() {
    assert!(holds_previous(0, 0.0));
    assert!(holds_previous(SETTLE_HOLD_SAMPLES - 1, SETTLE_HOLD_MAX_S * 0.5));
    assert!(!holds_previous(SETTLE_HOLD_SAMPLES, 0.0), "enough samples: show the new render");
    assert!(!holds_previous(0, SETTLE_HOLD_MAX_S), "a slow GPU: don't hold it forever");
}

/// Sampling grows gradually, holds through jitter and cuts promptly on overload.
#[test]
fn samples_per_frame_grow_slowly_hold_in_between_and_drop_fast() {
    let (floor, free) = (1.0 / 144.0, SPP_GROW_PAUSE_FRAMES);

    assert_eq!(next_spp(4, floor, floor, free), 5, "frames at the refresh rate: one more");
    assert_eq!(next_spp(MAX_SPP, floor, floor, free), MAX_SPP);
    assert_eq!(next_spp(4, floor, floor, 0), 4, "just after a cut: no growth yet");
    assert_eq!(next_spp(6, floor * 1.4, floor, free), 6, "between the limits: steady");
    assert_eq!(next_spp(8, floor * 2.5, floor, free), 5, "slow frame: cut by the overshoot (8 * 1.75/2.5), more than a quarter");
    assert_eq!(next_spp(8, floor * 1.7, floor, free), 8, "a little slow: steady, not a cut (cuts are for real overload)");
    assert_eq!(next_spp(8, floor * 1.8, floor, free), 6, "slightly over the limit: a quarter fewer");
    assert_eq!(next_spp(8, floor * 20.0, floor, free), 1, "very slow frame: by the overshoot, at least one");
    assert_eq!(next_spp(1, floor * 20.0, floor, free), 1);
}

/// With vsync on a 60 Hz display every frame takes ~16.7 ms however light: that is the
/// refresh, not a slow GPU, so the samples grow; a missed refresh (two intervals) cuts them.
#[test]
fn samples_per_frame_grow_at_60_hz_and_drop_on_a_missed_refresh() {
    let refresh_seconds = 1.0 / 60.0;
    let mut control = SppControl::default();
    let mut spp = 2;

    for _ in 0..10 {
        spp = control.next(spp, refresh_seconds);
    }

    assert_eq!(spp, 12, "one more per frame at the refresh rate");

    let cut = control.next(spp, 2.0 * refresh_seconds);
    assert!(cut < spp && cut >= spp / 2, "a missed refresh cuts: {spp} -> {cut}");

    // No climb straight back to the frame that missed: steady for a while, then growth again
    let mut after = cut;
    for _ in 0..SPP_GROW_PAUSE_FRAMES - 1 {
        after = control.next(after, refresh_seconds);
    }

    assert_eq!(after, cut, "steady after the cut");

    for _ in 0..3 {
        after = control.next(after, refresh_seconds);
    }

    assert!(after > cut, "then it grows again");
}

/// Frames that are not paced by the display (or take almost no work) can be a few ms; a frame
/// that then does real work must not read as slow and cut the samples to one (the render was
/// left grainy for seconds).
#[test]
fn a_few_very_quick_frames_do_not_collapse_the_samples_per_frame() {
    let mut control = SppControl::default();
    for _ in 0..5 {
        control.next(4, 0.003);
    }

    let working_seconds = 0.012;
    let mut spp = 4;

    for _ in 0..10 {
        spp = control.next(spp, working_seconds);
    }

    assert!(spp >= 4, "12 ms frames after 3 ms ones are fine: {spp}");
}

/// Invalid timings are ignored and old timings expire within the bounded window.
#[test]
fn the_frame_floor_is_the_quickest_recent_frame_within_range() {
    let mut floor = FrameFloor::default();

    assert_eq!(floor.push(1.0 / 60.0), 1.0 / 60.0);
    assert_eq!(floor.push(0.05), 1.0 / 60.0, "a slow frame does not raise it");
    assert_eq!(floor.push(f64::NAN), 1.0 / 60.0, "a broken time is ignored");
    assert_eq!(floor.push(0.0001), FLOOR_RANGE_S.0, "never below the quick end of the range");

    for _ in 0..FLOOR_FRAMES {
        floor.push(0.2);
    }

    assert_eq!(floor.push(0.2), FLOOR_RANGE_S.1, "only recent frames count, and at most 1/30 s");
}

/// Resolution changes preserve approximate tracing work within the sample limits.
#[test]
fn samples_per_frame_follow_the_pixel_count_when_the_size_changes() {
    assert_eq!(rescale_spp(12, (500, 400), (1000, 800)), 3, "four times the pixels: a quarter of the samples");
    assert_eq!(rescale_spp(3, (1000, 800), (500, 400)), 12);
    assert_eq!(rescale_spp(1, (500, 400), (1000, 800)), 1, "never below one");
    assert_eq!(rescale_spp(16, (100, 100), (10, 10)), MAX_SPP, "never above the cap");
}

/// Loading throttles texture synchronization without delaying the first or settled update.
#[test]
fn loading_textures_are_taken_in_at_a_limited_rate() {
    assert!(take_in_textures(false, 1.0, 1.0), "not loading: every frame");
    assert!(!take_in_textures(true, 1.0 + LOADING_RESTART_S * 0.5, 1.0));
    assert!(take_in_textures(true, 1.0 + LOADING_RESTART_S, 1.0));
    assert!(take_in_textures(true, 0.0, f64::MIN), "the first frame always");
}
