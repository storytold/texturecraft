//! Composite Clone on a new layer, whose channels add, multiply and reorient by default.
use super::*;
use texturecraft_engine::compose::DisplayKind;
use texturecraft_engine::core::Channel;
use texturecraft_render::readback::Readback;

const EDGE: u32 = 256;
const CHANNELS: [Channel; 4] = [Channel::BaseColor, Channel::Normal, Channel::Height, Channel::AmbientOcclusion];

/// A tilted, raised and darkened background with a new paint layer on top, painted at u = 0.25
/// and ready to be cloned from there
fn session() -> Session {
    let mut session = Session::new_project("Clone", primitives::plane(1.0, 1), "builtin:plane", None, EDGE).unwrap();
    execute(&mut session, "textureSet.channel.add", &json!({"channel": "ambientOcclusion"})).unwrap();
    execute(&mut session, "layer.add.fill", &json!({"color": [0.8, 0.6, 0.4], "height": 0.2})).unwrap();
    execute(&mut session, "layer.fill.set", &json!({"channel": "ambientOcclusion", "value": 0.8})).unwrap();
    execute(&mut session, "layer.fill.set", &json!({"channel": "normal", "value": [0.8, 0.5, 0.9]})).unwrap();
    execute(&mut session, "layer.add.paint", &json!({})).unwrap();
    session.tool.enabled = CHANNELS.into_iter().collect();
    for (channel, value) in
        [(Channel::BaseColor, [0.1, 0.3, 0.9]), (Channel::Normal, [0.5, 0.6, 0.95]), (Channel::Height, [0.25; 3]), (Channel::AmbientOcclusion, [0.5; 3])]
    {
        session.tool.values.insert(channel, value);
    }
    execute(&mut session, "tool.brush", &json!({"size": 20, "hardness": 100})).unwrap();
    execute(&mut session, "tool.strokeUv", &json!({"points": [[0.25, 0.5]]})).unwrap();
    execute(&mut session, "tool.clone", &json!({})).unwrap();
    execute(&mut session, "tool.brush", &json!({"size": 8})).unwrap();
    execute(&mut session, "tool.cloneSource", &json!({"uv": [0.25, 0.5]})).unwrap();
    session.update();
    session
}

/// The stroke paints on the GPU brush from start to release, the display does not change when it
/// is released, the result matches the sampled spot, and undo restores the layer
#[test]
fn composite_clone_onto_a_new_layer_uses_the_gpu_brush() {
    let Some(gpu) = Headless::for_required_tests() else { return };
    let brush = Arc::new(HeadlessBrush(Mutex::new(gpu)));
    let mut session = session();
    let layer = session.selected_layer().unwrap();
    let mut link = link();
    link.gpu_composite_enabled = true;
    link.real_gpu = true;
    link.brush_device = Some(brush.clone());
    let show = |link: &mut GpuLink, session: &mut Session| {
        let scene = link.sync(session, None, None, 0, 0.0);
        let gpu = &mut *brush.0.lock().unwrap();
        let (recreated, errors, waiting) = scene.apply_display(&mut gpu.renderer, &gpu.device, &gpu.queue);
        assert!(errors.is_empty() && !waiting, "{errors:?}");
        record_recreated_uploads(&mut link.recreated.lock().unwrap(), &recreated, &scene);
        [DisplayKind::BaseColor, DisplayKind::Orm].map(|kind| {
            let texture = gpu.renderer.display_textures()[0][kind as usize];
            Readback::blocking_level(&gpu.device, &gpu.queue, texture, 0).unwrap().2
        })
    };
    let read = |session: &Session, x| CHANNELS.map(|channel| session.caches[0].composite.value(channel, x, EDGE / 2));
    let untouched = show(&mut link, &mut session);
    let (sample, background) = (read(&session, EDGE / 4), read(&session, EDGE * 3 / 4));
    assert!(sample.iter().zip(&background).all(|(a, b)| a != b), "every channel differs at the source");
    let before = CHANNELS.map(|channel| session.doc.pixels.layer(layer, channel).unwrap().clone());

    session.brush_device = link.brush_device(&session);
    session.begin_stroke_uv(Vec2::new(0.75, 0.5), 1.0).unwrap();
    session.continue_stroke_uv(Vec2::new(0.76, 0.5), 1.0);
    assert!(session.device_stroke().is_some(), "{:?}", session.log.entries().iter().map(|entry| entry.message.clone()).collect::<Vec<_>>());
    let live = show(&mut link, &mut session);
    assert!(live.iter().zip(&untouched).all(|(live, untouched)| live != untouched), "the preview shows color and occlusion");
    session.end_stroke().unwrap();
    let released = show(&mut link, &mut session);

    let worst = live.iter().flatten().zip(released.iter().flatten()).map(|(a, b)| a.abs_diff(*b)).max();
    assert!(worst <= Some(1), "the release changes the display by {worst:?}");
    session.update();
    for (channel, (cloned, sample)) in CHANNELS.into_iter().zip(read(&session, EDGE * 3 / 4).into_iter().zip(sample)) {
        assert!(cloned.iter().zip(sample).all(|(a, b)| (a - b).abs() < 0.002), "{channel:?}: {cloned:?} vs {sample:?}");
    }

    execute(&mut session, "edit.undo", &json!({})).unwrap();
    assert_eq!(CHANNELS.map(|channel| session.doc.pixels.layer(layer, channel).unwrap().clone()), before);

    // A mask on the destination still needs the CPU's replay
    execute(&mut session, "effect.add.fill", &json!({"target": "mask", "value": 0.5})).unwrap();
    execute(&mut session, "layer.select", &json!({"layer": layer.0})).unwrap();
    show(&mut link, &mut session);
    session.brush_device = link.brush_device(&session);
    session.begin_stroke_uv(Vec2::new(0.75, 0.5), 1.0).unwrap();
    assert!(session.device_stroke().is_none());
}
