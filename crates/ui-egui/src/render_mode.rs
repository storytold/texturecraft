//! Rendering mode (F10): a progressive path-traced view of the current camera, restarted whenever
//! the scene, camera, view size or tracing settings change. Post effects reuse the samples.
//!
//! Where the device has compute shaders (desktop, WebGPU) it traces on the GPU: the tracer lives in
//! egui's callback resources next to the viewport renderer (whose texture sets it copies), a paint
//! callback adds samples each frame and resolves into a texture egui shows as it is, so nothing is
//! read back until the render is saved. Otherwise (WebGL2, the CPU setting, or a GPU limit) the CPU
//! tracer runs on a worker thread (one slice per frame on the single-threaded web).

#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc;
use std::sync::{Arc, Weak};
use std::sync::{Mutex, PoisonError};

use craft::theme::variant::Tone;
use craft::ui::buttons::Button;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, BodyCx, Props as _, Show as _, ShowContainer as _};
use craft::ui::display::{Progress, Shade, Text};
use craft::ui::form::Field;
use craft::ui::layout::Placed;
use craft::ui::layout_components::Row;
use craft::ui::primitives::{Draw, HAlign, PaintShape, TextRun};
// PLAN: assumed `pass_elapsed(ctx: &egui::Context) -> f64` (seconds since the viewport's previous pass, 0 on a frame's later passes), from controls-w4's ui-contract runtime/frame.rs
use craft::ui::runtime::frame::pass_elapsed;
// PLAN: assumed path of `SurfaceKind`
use craft::ui::sections::GroupBox;
use craft::ui::style::SurfaceKind;
use craft::ui::text::NumberField;
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor};
use egui::{Color32, ColorImage, CornerRadius, Rect, TextureHandle, TextureOptions, Ui};
use texturecraft_engine::compose::{Composite, ImageRes};
use texturecraft_engine::core::Channel;
use texturecraft_engine::geom::{Bvh, Mesh, OrbitCamera};
use texturecraft_render::displace::trace_geometry;
use texturecraft_render::gpu_trace::GpuTracer;
use texturecraft_render::ibl::EnvImage;
use texturecraft_render::readback::Readback;
use texturecraft_render::trace::{TraceDisplay, TraceEffects, TraceScene, TraceSet, TraceSettings, Tracer};
use texturecraft_render::{Renderer, wgpu};

use crate::TextureCraftApp;
use crate::i18n::{n_, tr, trf};

mod budget;
mod frame_error;
mod frame_floor;
mod gpu_time;
mod motion;
mod request;
mod spp_control;
#[cfg(test)]
mod tests;
mod time_unit;

use budget::Budget;
use frame_error::FrameError;
use gpu_time::GpuTime;
use motion::Motion;
use request::Request;
use spp_control::{SppControl, rescale_spp};
use time_unit::TimeUnit;

/// A finished pass, ready to show.
struct Frame {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    samples: u32,
    output: Output,
    elapsed: f64,
}

/// The tracer and everything it needs.
struct Work {
    scene: TraceScene,
    camera: OrbitCamera,
    settings: TraceSettings,
    display: TraceDisplay,
    elapsed: f64,
    #[cfg(target_arch = "wasm32")]
    partial: bool,
    tracer: Tracer,
}

impl Work {
    fn frame(&self) -> FrameResult {
        let rgba = self.tracer.try_rgba8(&self.display).map_err(|error| FrameError::resolving(self.display.effects, error.to_string()))?;

        Ok(Frame {
            width: self.tracer.width,
            height: self.tracer.height,
            rgba,
            samples: self.tracer.samples,
            output: (self.display.denoise, self.display.effects),
            elapsed: self.elapsed,
        })
    }

    /// Add one pass while the latest budget permits it, retaining samples at the limit.
    fn advance(&mut self, request: Request, now_ms: impl Fn() -> f64) -> Option<FrameResult> {
        let output_changed = self.display.effects != request.output.1 || self.display.denoise != request.output.0;
        if request.paused {
            return None;
        }
        self.display.effects = request.output.1;
        self.display.denoise = request.output.0;
        #[cfg(target_arch = "wasm32")]
        let partial = self.partial;
        #[cfg(not(target_arch = "wasm32"))]
        let partial = false;
        if !partial && request.budget.remaining(self.tracer.samples, self.elapsed) == 0 {
            return (output_changed && !partial).then(|| self.frame());
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let start = now_ms();
            self.tracer.pass(&self.scene, &self.camera, &self.settings);
            self.elapsed += (now_ms() - start).max(0.0) / 1000.0;
            Some(self.frame())
        }
        #[cfg(target_arch = "wasm32")]
        {
            // Yield to the browser during a pass. Finish an in-progress sample before
            // applying a time limit so partial rows never become a displayed frame.
            const SLICE_MS: f64 = 8.0;
            let start = now_ms();
            let mut rows = 4_u32;
            loop {
                let slice = now_ms();
                let finished = self.tracer.pass_rows(&self.scene, &self.camera, &self.settings, rows);
                let now = now_ms();
                self.elapsed += (now - slice).max(0.0) / 1000.0;
                self.partial = !finished;
                if finished {
                    return Some(self.frame());
                }
                if now - start >= SLICE_MS {
                    return None;
                }
                if now - slice < SLICE_MS * 0.125 {
                    rows = rows.saturating_mul(2);
                }
            }
        }
    }
}

type FrameResult = Result<Frame, FrameError>;
type Output = (bool, TraceEffects);
type Resolved = (u32, Output);

/// The running CPU render of one scene state.
struct Job {
    key: String,
    latest: Arc<Mutex<Option<FrameResult>>>,
    effects: Output,
    #[cfg(not(target_arch = "wasm32"))]
    cancel: Arc<AtomicBool>,
    #[cfg(not(target_arch = "wasm32"))]
    requested: Arc<Mutex<Request>>,
    #[cfg(not(target_arch = "wasm32"))]
    wake: mpsc::SyncSender<()>,
    #[cfg(target_arch = "wasm32")]
    work: Option<Work>,
    #[cfg(target_arch = "wasm32")]
    requested: Request,
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

/// What the GPU callback reports back to the UI.
#[derive(Default)]
struct GpuStatus {
    time: GpuTime,
    paused: bool,
    samples: u32,
    has_image: bool,
    resolved_output: Option<Resolved>,
    prepared_resolved: Option<Resolved>,
    prepared_samples: Option<u32>,
    frame_prepared: bool,
    retry_trace: bool,
    error: Option<(TraceEffects, String)>,
}

/// "Save render..." on the GPU: the copy of the shown render on its way to the CPU.
#[derive(Default)]
enum Read {
    #[default]
    Idle,
    /// The next viewport pass copies the image currently shown.
    Wanted,
    /// Copied with a standalone submitted encoder: map it.
    Copied(Readback),
    Mapping(Readback),
}

/// The GPU render shown in the view.
struct GpuView {
    size: (u32, u32),
    /// What [`GpuView::scene`] was built from (everything but the camera, size and settings).
    scene_key: String,
    scene: Arc<TraceScene>,
    /// The restart key of the samples counted in `status`.
    key: String,
    started: f64,
    out: wgpu::Texture,
    out_view: wgpu::TextureView,
    texture: egui::TextureId,
    status: Arc<Mutex<GpuStatus>>,
    budget: Arc<Mutex<Budget>>,
    /// Samples per pixel per frame: grows while frames are quick, decreases when they are slow.
    spp: u32,
    /// What steers `spp`.
    spp_control: SppControl,
    read: Arc<Mutex<Read>>,
    /// An image of this render was resolved into `texture` at least once, so a restart keeps
    /// showing it (the previous camera's frame) until the new samples replace it.
    has_image: bool,
    /// The egui texture of the last image traced at the smaller moving size, shown instead of
    /// `texture` while the full-size render is too grainy (see [`holds_previous`]).
    held: Option<egui::TextureId>,
    /// The texture behind `held` (the previous smaller `out`), which a save copies while `held` is shown.
    held_out: Option<wgpu::Texture>,
    /// When `held` started being shown (egui time, seconds): a restart while it is up (a display
    /// slider dragged) resets `started`, so the hold is timed from this instead.
    held_since: f64,
}

impl GpuView {
    /// The texture the view displays, which "Save render..." copies: the retained image while `held` is up, else `out`.
    fn shown_texture(&self) -> &wgpu::Texture {
        self.held_out.as_ref().filter(|_| self.held.is_some()).unwrap_or(&self.out)
    }

    fn image_available(&self) -> bool {
        self.has_image || self.status.lock().unwrap_or_else(PoisonError::into_inner).has_image
    }

    fn request_save(&self, render: &eframe::egui_wgpu::RenderState) {
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(*read, Read::Idle) {
            *read = Read::Wanted;
        }
        drop(read);
        if self.held.is_some() || self.status.lock().unwrap_or_else(PoisonError::into_inner).paused {
            self.copy_requested_image(render);
        }
    }

    fn copy_requested_image(&self, render: &eframe::egui_wgpu::RenderState) {
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(*read, Read::Wanted) && self.image_available() {
            let mut encoder = render.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("tc_render_save") });
            *read = Read::Copied(Readback::new(&render.device, &mut encoder, self.shown_texture()));
            render.queue.submit([encoder.finish()]);
        }
    }
}

/// While the camera moves, the GPU render is traced at this fraction of the view size per axis
/// (the image is stretched to the view). A quarter of the pixels means about four times the samples
/// per pixel in the same frame time, so an orbit shows a smooth image instead of one or two noisy
/// samples; a faster GPU affords more samples (see `GpuView::spp`) at the same size.
const MOVING_SCALE: f32 = 0.5;

/// Seconds without a camera change after which the render returns to the full view size.
const MOTION_SETTLE_S: f64 = 0.2;

/// Milliseconds between yields while tracing rows on the web.
#[cfg(target_arch = "wasm32")]
const WEB_TRACE_BUDGET_MS: f64 = 30.0;

/// While textures load, new tiles are taken into the render at most this often (seconds). Each
/// time restarts the render, so taking them in every frame leaves it forever one or two samples
/// deep (raw noise) until loading ends; this lets about a third of a second of samples build up
/// between restarts, at the price of a little delay before a new tile shows.
const LOADING_RESTART_S: f64 = 0.35;

/// Most samples per frame while textures load (see [`LOADING_RESTART_S`]). The frame time is
/// then the compositor's, not the tracer's, so the count is not steered by it: it stays where it
/// was, at most this (cheap at the smaller loading size).
const LOADING_MAX_SPP: u32 = 8;

/// Whether textures are still loading: tiles wait to be composited, or composited ones to be
/// uploaded (the GPU render copies the uploaded display textures).
fn textures_loading(session: &texturecraft_engine::Session) -> bool {
    session.pending_tiles() > 0 || session.caches.iter().any(|cache| !cache.upload.is_empty())
}

/// Whether changed textures are taken into the render now: always, except while loading, when at
/// most every [`LOADING_RESTART_S`].
fn take_in_textures(loading: bool, now: f64, last_sync: f64) -> bool {
    !loading || now - last_sync >= LOADING_RESTART_S
}

/// When the render returns to full size after the camera stops, the soft image traced while it
/// moved stays on screen until the full-size render has this many samples (it starts from none,
/// and its first few samples are grainy)...
const SETTLE_HOLD_SAMPLES: u32 = 8;

/// ...or for this many seconds at most, so a slow GPU never leaves the soft image up for long.
const SETTLE_HOLD_MAX_S: f64 = 0.5;

/// Whether the image from before the view returned to full size is still shown: the full-size
/// render has `samples` samples after `elapsed` seconds.
fn holds_previous(samples: u32, elapsed: f64) -> bool {
    samples < SETTLE_HOLD_SAMPLES && elapsed < SETTLE_HOLD_MAX_S
}

/// Trace fewer pixels while the camera is moving, keeping tiny views at their original size.
fn traced_size(full: (u32, u32), moving: bool) -> (u32, u32) {
    if !moving {
        return full;
    }

    let scale = |dimension: u32| ((dimension as f32 * MOVING_SCALE) as u32).clamp(16.min(dimension), dimension);
    (scale(full.0), scale(full.1))
}

/// The GPU tracer in egui's callback resources.
struct TraceState {
    tracer: GpuTracer,
    scene: Option<Arc<TraceScene>>,
    key: String,
    /// Samples and effect amounts in the resolved image (None: resolve again).
    resolved: Option<(u32, Output)>,
    /// When the tracer last took in changed textures (egui time, seconds).
    last_sync: f64,
    #[cfg(test)]
    resets: u32,
    #[cfg(test)]
    sampling_passes: u32,
}

/// Traced geometry and the key of what it was built from.
type Geometry = (String, Arc<Mesh>, Arc<Bvh>);

/// Rendering mode state kept by the app.
#[derive(Default)]
pub struct RenderView {
    job: Option<Job>,
    gpu: Option<GpuView>,
    /// Why the GPU tracer cannot take the scene of this key (a limit: the CPU renders it instead).
    gpu_error: Option<(String, String)>,
    /// A failed GPU request stays on the GPU so the retained image can still be saved.
    gpu_failure: Option<((String, TraceEffects), String)>,
    /// A CPU failure not yet spoken: the card's status line shows it away from the focus, so the CPU pass announces it
    /// once ([`announce_cpu_failure`]).
    cpu_failure_news: Option<String>,
    cpu_error: Option<((String, TraceEffects), String)>,
    /// The last effect resolve failure. It is visible only while those settings are selected.
    cpu_effect_error: Option<(TraceEffects, String)>,
    texture: Option<TextureHandle>,
    motion: Motion,
    shown: Option<(u32, u32, Vec<u8>)>,
    shown_output: Option<Output>,
    paused_at: Option<f64>,
    project_id: Option<u64>,
    retired_save: Option<Arc<Mutex<Read>>>,
    /// Project that requested the save now waiting in `retired_save`.
    retired_save_project: Option<u64>,
    time_unit: TimeUnit,
    samples: u32,
    elapsed: f64,
    /// The traced geometry (displaced or not) and what it was built from: changes to the display
    /// alone don't rebuild it.
    geometry: Mutex<Option<Geometry>>,
    /// The traced environment and what it was built from (see [`EnvKey`]): building one takes a
    /// while, and changes to scene settings can reuse it.
    env: Mutex<Option<(EnvKey, Arc<EnvImage>)>>,
}

/// The environment name and allocation identity of its imported image.
type EnvKey = (String, Option<Weak<ImageRes>>);

/// Viewport resolution of a CPU render (the web renders at half size: it has one thread).
fn render_size(rect: Rect) -> (u32, u32) {
    let scale = if cfg!(target_arch = "wasm32") { 0.5 } else { 1.0 };
    ((rect.width() * scale).max(16.0) as u32, (rect.height() * scale).max(16.0) as u32)
}

/// Advance only the CPU composites needed by the selected tracer. The viewport may own
/// these materials on the GPU, so its ordinary CPU update can leave them dirty indefinitely.
fn prepare_cpu_materials(session: &mut texturecraft_engine::Session, height_only: bool) -> bool {
    let needs_tiles = |session: &texturecraft_engine::Session, ts: usize| {
        let cache = &session.caches[ts];
        (!cache.dirty.is_empty() || !cache.settle.is_empty())
            && (!height_only
                || (session.doc.project.texture_sets.get(ts).is_some_and(|set| set.atlas_height_strength() != 0.0)
                    && cache.composite.channels.contains_key(&Channel::Height)))
    };
    let pending: Vec<_> = (0..session.caches.len()).filter(|&ts| needs_tiles(session, ts)).collect();
    if pending.is_empty() {
        return true;
    }

    #[cfg(not(target_arch = "wasm32"))]
    let ready = {
        let waiting = |cache: &texturecraft_engine::SetCache| cache.size.0.max(cache.size.1) > 1024 && !cache.dilation.is_ready();
        let ready: Vec<_> = pending.iter().copied().filter(|&ts| !waiting(&session.caches[ts])).collect();
        if let Some(&ts) = pending.iter().find(|&&ts| waiting(&session.caches[ts])) {
            session.caches[ts].dilation.prepare_on_worker();
        }

        ready
    };
    #[cfg(target_arch = "wasm32")]
    let ready = &pending;
    if !ready.is_empty() {
        session.update_for_view_where(2.0, crate::now_ms, Default::default(), |ts| ready.contains(&ts));
    }
    !pending.iter().any(|&ts| needs_tiles(session, ts))
}

/// Build a scene while retaining unchanged geometry and the decoded environment.
fn trace_scene(app: &TextureCraftApp, cpu_materials: bool) -> TraceScene {
    let session = &app.session;
    let display = &session.doc.project.display;
    let revisions = composite_revisions(session, display.displacement);
    let strengths: Vec<f32> = session.doc.project.texture_sets.iter().map(|set| set.atlas_height_strength()).collect();
    let key = format!("{}|{revisions:?}|{strengths:?}|{}", session.mesh_id, display.displacement);
    let mut cached = app.render.geometry.lock().unwrap_or_else(PoisonError::into_inner);
    let geometry = cached.as_ref().filter(|(cached_key, ..)| *cached_key == key);
    let need_height = display.displacement && geometry.is_none();
    let mut sets: Vec<TraceSet> = session
        .doc
        .project
        .texture_sets
        .iter()
        .enumerate()
        .filter_map(|(ts, set)| {
            let cache = session.caches.get(ts)?;
            let height_strength = set.atlas_height_strength();
            let composite = if cpu_materials || (need_height && height_strength != 0.0 && cache.composite.channels.contains_key(&Channel::Height)) {
                cache.composite.clone()
            } else {
                // The GPU tracer copies material textures from the viewport
                Composite::with_size(&[], cache.size.0, cache.size.1)
            };
            Some(TraceSet {
                material: set.material,
                composite,
                height_strength,
                height_y_factor: set.atlas_height_y_factor(),
                height_in_normal: set.height_in_normal(),
                height_to_normal: set.height_to_normal,
            })
        })
        .collect();
    let (mesh, bvh) = match geometry {
        Some((_, mesh, bvh)) => (mesh.clone(), bvh.clone()),
        _ => {
            let (mesh, bvh) = trace_geometry(&session.mesh, &session.bvh, &sets, display);
            *cached = Some((key, mesh.clone(), bvh.clone()));
            (mesh, bvh)
        }
    };
    drop(cached);
    if !cpu_materials {
        for set in &mut sets {
            set.composite.channels.clear();
        }
    }

    let env_image = display.environment_resource().and_then(|n| session.images.get(n));
    let mut env_cached = app.render.env.lock().unwrap_or_else(PoisonError::into_inner);
    let current_source = env_image.map(Arc::as_ptr);
    let env = match env_cached.as_ref() {
        Some(((name, source), environment)) if *name == display.environment && source.as_ref().map(Weak::as_ptr) == current_source => environment.clone(),
        _ => {
            let environment = Arc::new(TraceScene::display_env(display, env_image.map(|image| image.as_ref())));

            // Reserve the address used in the scene key while allowing removed pixels to drop
            let env_key = (display.environment.clone(), env_image.map(Arc::downgrade));
            *env_cached = Some((env_key, environment.clone()));
            environment
        }
    };

    TraceScene::for_display_env(mesh, bvh, sets, display, env)
}

fn settings(app: &TextureCraftApp) -> TraceSettings {
    TraceSettings { bounces: app.ui.render.bounces }
}

fn display(app: &TextureCraftApp) -> TraceDisplay {
    TraceDisplay { denoise: app.ui.render.denoise, background: app.ui.prefs.background, ..TraceDisplay::from_display(&app.session.doc.project.display) }
}

fn budget(app: &TextureCraftApp) -> Budget {
    Budget { samples: app.ui.render.max_samples.clamp(1, texturecraft_render::trace::MAX_TRACE_SAMPLES), seconds: app.ui.render.max_seconds.max(0.0) }
}

fn output(app: &TextureCraftApp) -> Output {
    (app.ui.render.denoise, display(app).effects)
}

fn request(app: &TextureCraftApp) -> Request {
    Request { budget: budget(app), output: output(app), paused: app.render.is_paused() }
}

fn gpu_time_blocked(app: &TextureCraftApp) -> bool {
    if app.ui.render.cpu || budget(app).seconds == 0.0 {
        return false;
    }
    app.render.gpu.as_ref().is_some_and(|view| {
        let status = view.status.lock().unwrap_or_else(PoisonError::into_inner);
        status.time.blocked(budget(app))
    }) || app.render_state.as_ref().is_some_and(|render| GpuTracer::supported(&render.device) && !GpuTime::supported(&render.device, &render.queue))
}

pub(crate) fn refresh_gpu_budget(app: &TextureCraftApp) {
    let Some(view) = &app.render.gpu else { return };
    if let Ok(mut shared) = view.budget.lock() {
        *shared = budget(app);
    }
    if budget(app).seconds == 0.0
        && let Ok(mut status) = view.status.lock()
    {
        status.time.reset();
    }
}

fn sync_project(app: &mut TextureCraftApp) {
    let project_id = app.session.project_open.then_some(app.session.project_id);
    if app.render.project_id.is_some() && app.render.project_id != project_id {
        let _ = retire_gpu(app);
        let retired_save = app.render.retired_save.take();
        let retired_save_project = app.render.retired_save_project.take();
        app.render = RenderView { project_id, retired_save, retired_save_project, ..RenderView::default() };
    }
    app.render.project_id = project_id;
}

pub(crate) fn set_paused(app: &mut TextureCraftApp, ctx: &egui::Context, paused: bool) {
    sync_project(app);
    if app.render.is_paused() == paused {
        return;
    }
    let now = ctx.input(|input| input.time);
    if paused {
        app.render.paused_at = Some(now);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(job) = &app.render.job {
            let mut request = request(app);
            request.paused = true;
            if let Ok(mut live) = job.requested.lock() {
                *live = request;
            }
            let _ = job.wake.try_send(());
        }
    } else if let Some(started) = app.render.paused_at.take() {
        app.render.motion.resume_after((now - started).max(0.0));
    }
    if let Some(view) = &app.render.gpu {
        if let Ok(mut status) = view.status.lock() {
            status.paused = paused;
        }
        if paused && let Some(render) = &app.render_state {
            view.copy_requested_image(render);
        }
    }
    ctx.request_repaint();
}

fn work(app: &TextureCraftApp, size: (u32, u32)) -> Result<Work, String> {
    let tracer = Tracer::try_new(size.0, size.1)?;
    Ok(Work {
        scene: trace_scene(app, true),
        camera: app.session.camera,
        settings: settings(app),
        display: display(app),
        elapsed: 0.0,
        #[cfg(target_arch = "wasm32")]
        partial: false,
        tracer,
    })
}

fn composite_revisions(session: &texturecraft_engine::Session, composites: bool) -> Vec<(u64, u64)> {
    if composites { session.caches.iter().map(|cache| (cache.revision, cache.material_revision)).collect() } else { Vec::new() }
}

/// What the traced scene depends on. CPU consumers also track material edits made while
/// compositing runs on the GPU, where the CPU cache's revision does not advance.
fn scene_key(session: &texturecraft_engine::Session, composites: bool) -> String {
    let revisions = composite_revisions(session, composites);
    let sets: Vec<_> = session
        .doc
        .project
        .texture_sets
        .iter()
        .map(|set| (set.material, set.atlas_height_strength(), set.atlas_height_y_factor(), set.height_in_normal(), set.height_to_normal))
        .collect();

    let mut display = session.doc.project.display.clone();
    let env_image = display.environment_resource().and_then(|name| session.images.get(name)).map(Arc::as_ptr);

    // The display effects can resolve the same samples again
    display.post_effects = false;
    (display.bloom, display.vignette, display.sharpen, display.grain) = (0.0, 0.0, 0.0, 0.0);

    format!("{}|{revisions:?}|{sets:?}|{env_image:?}|{display:?}", session.mesh_id)
}

/// [`scene_key`] of the GPU render. It takes texture changes in by copying the display textures
/// when their content changes (throttled while textures load, see [`take_in_textures`]), so the
/// composites only count when they displace the geometry. Restarting on every composited chunk
/// would rebuild the scene and reset the render every frame of a load.
fn gpu_scene_key(session: &texturecraft_engine::Session) -> String {
    scene_key(session, session.doc.project.display.displacement)
}

/// What the render of scene `scene_key` depends on; a change restarts it.
fn key(app: &TextureCraftApp, scene_key: &str, size: (u32, u32)) -> String {
    format!("{scene_key}|{:?}|{size:?}|{}|{}|{:?}", app.session.camera, app.ui.render.bounces, app.ui.render.cpu, app.ui.prefs.background)
}

fn start(app: &TextureCraftApp, ctx: &egui::Context, key: String, size: (u32, u32)) -> Result<Job, String> {
    let latest = Arc::new(Mutex::new(None));
    let work = work(app, size)?;
    let requested = request(app);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut work = work;
        let cancel = Arc::new(AtomicBool::new(false));
        let requested_state = Arc::new(Mutex::new(requested));
        let settings = requested_state.clone();
        let (wake, requests) = mpsc::sync_channel(1);
        let (out, stop, ctx) = (latest.clone(), cancel.clone(), ctx.clone());
        std::thread::Builder::new()
            .name("texturecraft-render".into())
            .spawn(move || {
                let started = std::time::Instant::now();
                let publish = |frame: FrameResult| {
                    if stop.load(Ordering::Acquire) {
                        return false;
                    }

                    *out.lock().unwrap_or_else(PoisonError::into_inner) = Some(frame);
                    ctx.request_repaint();
                    true
                };
                let current = || *settings.lock().unwrap_or_else(PoisonError::into_inner);
                while !stop.load(Ordering::Acquire) {
                    match work.advance(current(), || started.elapsed().as_secs_f64() * 1000.0) {
                        Some(frame) => {
                            if !publish(frame) {
                                return;
                            }
                        }
                        None => {
                            if stop.load(Ordering::Acquire) || requests.recv().is_err() {
                                return;
                            }
                        }
                    }
                }
            })
            .map_err(|error| error.to_string())?;

        Ok(Job { key, latest, effects: requested.output, cancel, requested: requested_state, wake })
    }
    #[cfg(target_arch = "wasm32")]
    {
        Ok(Job { key, latest, effects: requested.output, work: Some(work), requested })
    }
}

/// What one pass of Rendering mode shows in the 3D picture, built by [`advance`] and drawn by [`paint`].
pub(crate) enum RenderFrame {
    /// The GPU traces this pass: its resolved texture (`None` before the first samples) and the callback that adds
    /// the samples.
    Gpu {
        /// The texture to show; `None` shows the "Starting render..." placeholder.
        texture: Option<egui::TextureId>,
        /// The paint callback that traces and resolves on the GPU, boxed: it holds the whole trace's state.
        callback: Box<TraceCallback>,
    },
    /// A texture alone: the CPU render, or a GPU pass that traces nothing (a failed scene, or materials still being
    /// prepared for displacement).
    Texture {
        /// The texture to show; `None` shows the "Starting render..." placeholder.
        texture: Option<egui::TextureId>,
    },
}

/// Advances Rendering mode for the 3D view in `rect` (navigation is handled by the 3D view): picks the tracer, starts
/// or restarts its render, takes in finished samples and returns what [`paint`] draws this pass. Called once per pass
/// before the canvas is built. A second pass of a frame repeats the pass's work with the frame's own input: it
/// restarts nothing the first pass did not, takes in only a CPU frame that finished since, and does not step the GPU
/// samples per frame again.
pub(crate) fn advance(app: &mut TextureCraftApp, ctx: &egui::Context, rect: Rect) -> RenderFrame {
    sync_project(app);
    if app.render.is_paused() {
        if app.render.gpu.is_some()
            && let Some(frame) = advance_gpu(app, ctx, rect)
        {
            return RenderFrame::Texture { texture: frame.texture };
        }

        return RenderFrame::Texture { texture: advance_cpu(app, ctx, rect) };
    }
    if !app.ui.render.cpu
        && let Some(frame) = advance_gpu(app, ctx, rect)
    {
        return match frame.callback {
            Some(callback) => RenderFrame::Gpu { texture: frame.texture, callback: Box::new(callback) },
            None => RenderFrame::Texture { texture: frame.texture },
        };
    }

    retire_gpu(app);
    RenderFrame::Texture { texture: advance_cpu(app, ctx, rect) }
}

/// Speaks a CPU failure recorded since the last pass once, through the window's status announcements, as the card's
/// status line shows it.
fn announce_cpu_failure(app: &mut TextureCraftApp, ctx: &egui::Context) {
    if let Some(text) = app.render.cpu_failure_news.take() {
        craft::ui::contract::announce(ctx, text, craft::ui::contract::Politeness::Polite);
    }
}

/// The CPU failure `error` as the card's status line words it.
fn cpu_failure_text(error: &str) -> String {
    trf("CPU render failed: {error}", &[("error", &error)])
}

/// Records a CPU render failure for the render of `render_key` with the post effects it resolved: the render stops and
/// its pixels can no longer be saved, while the last texture stays on screen.
fn fail_cpu(app: &mut TextureCraftApp, render_key: (String, TraceEffects), error: String) {
    app.render.cpu_failure_news = Some(cpu_failure_text(&error));
    app.render.cpu_error = Some((render_key, error));
    app.render.job = None;
    app.render.shown = None;
}

/// Records a GPU failure on the scene of `scene_key` with the post effects it resolved, and tells the user once: the
/// scene renders no more until it or the effects change, and the CPU does not redo it.
fn fail_gpu(app: &mut TextureCraftApp, scene_key: (String, TraceEffects), error: String) {
    log::error!("GPU path tracing failed: {error}");
    app.toast(trf("The GPU couldn't render this scene: {error}", &[("error", &error)]), true);
    app.render.gpu_failure = Some((scene_key, error));
}

/// Which tracer a raised fault fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// The GPU tracer reported an error on the current scene.
    GpuTrace,
    /// The CPU tracer failed on the current render.
    CpuRender,
}

/// Fails the current render as a tracer error would, for the automation's fault hook: a GPU fault holds the current
/// scene off the GPU with its toast raised once, a CPU fault stops the current CPU render with its error shown.
pub(crate) fn raise_fault(app: &mut TextureCraftApp, kind: Fault, error: String) {
    match kind {
        Fault::GpuTrace => {
            let failed = (gpu_scene_key(&app.session), display(app).effects);
            if app.render.gpu_failure.as_ref().is_some_and(|(failed_key, _)| *failed_key == failed) {
                return;
            }

            fail_gpu(app, failed, error);
        }
        Fault::CpuRender => {
            // The running render's key; without one, the key of the shown image's size, which the next CPU pass of
            // the same view computes again
            let render_key = match app.render.job.as_ref() {
                Some(job) => job.key.clone(),
                None => {
                    let size = app.render.texture.as_ref().map_or((0, 0), |texture| {
                        let [width, height] = texture.size();
                        (width as u32, height as u32)
                    });
                    key(app, &scene_key(&app.session, true), size)
                }
            };
            let effects = display(app).effects;
            fail_cpu(app, (render_key, effects), error);
        }
    }
}

/// Advances the CPU render and returns the texture to show: the last completed image stays up during restarts, and
/// `None` is the "Starting render..." placeholder. A failure the pass records is announced once.
fn advance_cpu(app: &mut TextureCraftApp, ctx: &egui::Context, rect: Rect) -> Option<egui::TextureId> {
    let texture = step_cpu(app, ctx, rect);
    announce_cpu_failure(app, ctx);
    texture
}

/// One CPU pass of [`advance_cpu`]: starts, polls or restarts the render and uploads a new frame.
fn step_cpu(app: &mut TextureCraftApp, ctx: &egui::Context, rect: Rect) -> Option<egui::TextureId> {
    if app.render.is_paused() {
        return app.render.texture.as_ref().map(TextureHandle::id);
    }

    if !prepare_cpu_materials(&mut app.session, false) {
        app.render.job = None;
        app.render.shown = None;
        app.render.cpu_effect_error = None;
        ctx.request_repaint();
        return app.render.texture.as_ref().map(TextureHandle::id);
    }

    let size = render_size(rect);
    let effects = display(app).effects;

    // Material edits restart the CPU tracer because it reads the composites
    let render_key = key(app, &scene_key(&app.session, true), size);
    if app.render.cpu_error.as_ref().is_some_and(|((failed_key, failed_effects), _)| *failed_key == render_key && *failed_effects == effects) {
        return app.render.texture.as_ref().map(TextureHandle::id);
    }

    app.render.cpu_error = None;
    let held_by_gpu_limit = gpu_time_blocked(app);
    if !app.render.is_paused() && !held_by_gpu_limit && app.render.job.as_ref().is_none_or(|job| job.key != render_key) {
        app.render.job = None;
        app.render.shown = None;
        app.render.samples = 0;
        app.render.cpu_effect_error = None;
        match start(app, ctx, render_key.clone(), size) {
            Ok(job) => app.render.job = Some(job),
            Err(error) => {
                fail_cpu(app, (render_key, effects), error);
                return app.render.texture.as_ref().map(TextureHandle::id);
            }
        }
    }

    let mut requested = request(app);
    requested.paused |= held_by_gpu_limit;
    let paused = app.render.is_paused();
    if let Some(job) = app.render.job.as_mut() {
        let output_changed = job.effects != requested.output;
        job.effects = requested.output;
        #[cfg(not(target_arch = "wasm32"))]
        if output_changed || {
            let live = job.requested.lock().unwrap_or_else(PoisonError::into_inner);
            *live != requested
        } {
            let mut live = job.requested.lock().unwrap_or_else(PoisonError::into_inner);
            if *live != requested {
                *live = requested;
                let _ = job.wake.try_send(());
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            job.requested = requested;
        }
        #[cfg(target_arch = "wasm32")]
        if app.render.cpu_effect_error.as_ref().is_none_or(|(failed, _)| *failed != effects) {
            let mut updated = None;
            if let Some(work) = job.work.as_mut() {
                updated = work.advance(requested, || js_sys::Date::now());
                if !requested.paused && (work.partial || requested.budget.remaining(work.tracer.samples, work.elapsed) > 0) {
                    ctx.request_repaint();
                }
            }
            if let Some(frame) = updated {
                *job.latest.lock().unwrap_or_else(PoisonError::into_inner) = Some(frame);
            }
        }
        let latest = if paused { None } else { job.latest.lock().unwrap_or_else(PoisonError::into_inner).take() };
        if let Some(result) = latest {
            let frame = match result {
                Ok(frame) => frame,
                Err(FrameError::Resolve(failed, error)) => {
                    // Native requests can coalesce away a change before the worker sees it
                    app.render.cpu_failure_news = Some(cpu_failure_text(&error));
                    app.render.cpu_effect_error = Some((failed, error));
                    return app.render.texture.as_ref().map(TextureHandle::id);
                }
            };

            // The new frame supersedes the old export before allocating the upload pixels
            app.render.shown = None;
            let mut pixels = Vec::new();
            if let Err(error) = pixels.try_reserve_exact(frame.rgba.len() / 4) {
                let failed_effects = frame.output.1;
                fail_cpu(app, (render_key, failed_effects), error.to_string());
                if failed_effects != effects {
                    ctx.request_repaint();
                }
                return app.render.texture.as_ref().map(TextureHandle::id);
            }

            pixels.extend(frame.rgba.as_chunks::<4>().0.iter().map(|&[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a)));
            let image = ColorImage::new([frame.width as usize, frame.height as usize], pixels);
            match app.render.texture.as_mut() {
                Some(texture) => texture.set(image, TextureOptions::LINEAR),
                None => app.render.texture = Some(ctx.load_texture("render-view", image, TextureOptions::LINEAR)),
            }
            app.render.elapsed = frame.elapsed;
            if app.render.cpu_effect_error.as_ref().is_some_and(|(failed, _)| *failed == frame.output.1) {
                app.render.cpu_effect_error = None;
            }
            app.render.samples = frame.samples;
            app.render.shown = Some((frame.width, frame.height, frame.rgba));
            app.render.shown_output = Some(frame.output);
        }
    }

    app.render.texture.as_ref().map(TextureHandle::id)
}

/// Whether the view shows the render image rather than the "Starting render..." placeholder.
/// `has_image`: an earlier resolved frame is on screen. A restart (the camera moved) resets the
/// sample count but keeps that frame up, so orbiting doesn't flash the placeholder. The first
/// GPU output stays a placeholder until its resolve reaches a rendered callback.
fn show_image(has_image: bool) -> bool {
    has_image
}

fn gpu_save_ready(has_image: bool, saving: bool) -> bool {
    has_image && !saving
}

/// The shapes of `frame` over `rect` for the 3D canvas's picture slot: the render's texture, and on the GPU the trace
/// callback after it (it draws nothing itself and only adds samples to the texture).
pub(crate) fn paint(frame: &RenderFrame, rect: Rect) -> Vec<egui::Shape> {
    let (RenderFrame::Gpu { texture, .. } | RenderFrame::Texture { texture }) = frame;
    let mut shapes = Vec::new();
    if let Some(texture) = *texture {
        shapes.push(egui::Shape::image(texture, rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE));
    }
    if let RenderFrame::Gpu { callback, .. } = frame {
        shapes.push(egui_wgpu::Callback::new_paint_callback(rect, TraceCallback::clone(callback)).into());
    }
    shapes
}

/// Paints the "Starting render..." placeholder over `rect` while `frame` has no texture to show, and nothing
/// otherwise. The 3D body calls it through the canvas's overlay painter.
pub(crate) fn placeholder(frame: &RenderFrame, draw: &Draw<'_>, rect: Rect) {
    let (RenderFrame::Gpu { texture, .. } | RenderFrame::Texture { texture }) = frame;
    if texture.is_some() {
        return;
    }

    draw.fill(&PaintShape::Rect(rect, CornerRadius::ZERO), draw.role(|colors| colors.surface.canvas));
    draw.text(rect, &TextRun::new(tr("Starting render...")).align(HAlign::Center));
}

/// What a GPU pass shows: the texture, and the callback that traces when the pass adds samples.
struct GpuFrame {
    texture: Option<egui::TextureId>,
    callback: Option<TraceCallback>,
}

/// Traces on the GPU; `None` when it can't (no compute shaders, or the tracer refused this scene), and the CPU
/// renders instead.
fn advance_gpu(app: &mut TextureCraftApp, ctx: &egui::Context, rect: Rect) -> Option<GpuFrame> {
    let render_state = app.render_state.clone()?;
    let desired_output = output(app);
    let gpu_work_unavailable = gpu_time_blocked(app);
    if let Some(view) = &mut app.render.gpu {
        let mut status = view.status.lock().unwrap_or_else(PoisonError::into_inner);
        // The callback confirms a resolved image during paint, while its owning texture stays
        // on the view. Publish that confirmation before any paused or failure early return.
        view.has_image |= status.has_image;
        if status.frame_prepared {
            // eframe prepares callbacks before acquiring a surface. If there was no paint pass,
            // discard the uncommitted sample/query bookkeeping and trace again on the next pass.
            status.frame_prepared = false;
            status.prepared_resolved = None;
            status.prepared_samples = None;
            status.retry_trace = true;
            status.samples = 0;
            status.time.abandon_unsubmitted(&render_state.device);
        }
        let shown_output_is_current = status.resolved_output.is_some_and(|(_, resolved)| resolved == desired_output);
        let can_copy_shown_image = view.held.is_some() || status.paused || shown_output_is_current || gpu_work_unavailable;
        drop(status);
        // Submit the copy independently after the frame that requested it. A callback's encoder
        // can still be dropped by the renderer, leaving a readback that can never be mapped.
        if can_copy_shown_image {
            view.copy_requested_image(&render_state);
        } else if matches!(*view.read.lock().unwrap_or_else(PoisonError::into_inner), Read::Wanted) {
            // A live display edit resolves into the output during this frame's callback. Keep the
            // save attached to that shown image, then copy it on the following UI pass.
            ctx.request_repaint();
        }
    }
    if app.render.is_paused() {
        let view = app.render.gpu.take()?;
        let mut status = view.status.lock().unwrap_or_else(PoisonError::into_inner);
        status.paused = true;
        let pending = status.time.poll(&render_state.device);
        app.render.samples = status.samples;
        app.render.elapsed = status.time.elapsed();
        drop(status);
        if pending {
            ctx.request_repaint();
        }
        if poll_read(app, &render_state.device, &view.read, true) {
            ctx.request_repaint();
        }
        let texture = show_image(view.has_image).then_some(view.held.unwrap_or(view.texture));
        app.render.gpu = Some(view);
        return Some(GpuFrame { texture, callback: None });
    }
    if app.render.gpu.is_none() && gpu_time_blocked(app) {
        return None;
    }
    if !GpuTracer::supported(&render_state.device) || app.render.gpu_error.as_ref().is_some_and(|(failed_key, _)| *failed_key == gpu_scene_key(&app.session)) {
        return None;
    }

    let display = display(app);
    if app
        .render
        .gpu_failure
        .as_ref()
        .is_some_and(|((failed_key, failed_effects), _)| *failed_effects == display.effects && *failed_key == gpu_scene_key(&app.session))
    {
        let shown = app.render.gpu.as_ref().filter(|view| view.has_image).map(|view| view.held.unwrap_or(view.texture));

        // No more samples are traced, but "Save render..." still reads the retained image back
        if let Some(view) = app.render.gpu.take() {
            let mut read = view.read.lock().unwrap_or_else(PoisonError::into_inner);
            if matches!(*read, Read::Wanted) {
                let mut encoder = render_state.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("tc_render_save") });
                *read = Read::Copied(Readback::new(&render_state.device, &mut encoder, view.shown_texture()));
                render_state.queue.submit([encoder.finish()]);
            }
            drop(read);
            if poll_read(app, &render_state.device, &view.read, true) {
                ctx.request_repaint();
            }
            app.render.gpu = Some(view);
        }
        return Some(GpuFrame { texture: shown, callback: None });
    }

    if app.session.doc.project.display.displacement && !prepare_cpu_materials(&mut app.session, true) {
        let shown = app.render.gpu.as_ref().filter(|view| view.has_image).map(|view| view.held.unwrap_or(view.texture));
        ctx.request_repaint();
        return Some(GpuFrame { texture: shown, callback: None });
    }

    // Preparing displacement can advance the composite revision used by the scene key
    let scene_key = gpu_scene_key(&app.session);
    app.render.gpu_error = None;
    app.render.gpu_failure = None;
    if app.render.gpu.is_none() {
        app.render.job = None;
        app.render.cpu_error = None;
        app.render.cpu_effect_error = None;
        app.render.texture = None;
        app.render.shown = None;
    }

    let now = ctx.input(|i| i.time);
    let full = (rect.width().max(16.0) as u32, rect.height().max(16.0) as u32);
    let loading = app.gpu.as_ref().map_or_else(|| textures_loading(&app.session), |gpu| gpu.display_pending(&app.session));
    let moving = app.render.motion.moving(&app.session.camera, now, loading);
    if moving {
        // Come back and restore the full size once the camera has been still, even with no input
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(MOTION_SETTLE_S));
    }

    let size = traced_size(full, moving);
    let key = key(app, &scene_key, size);
    let mut previous = app.render.gpu.take();
    if let Some(view) = previous.as_mut() {
        // A sample count alone does not mean the output has been resolved into a display texture.
        view.has_image |= view.status.lock().unwrap_or_else(PoisonError::into_inner).has_image;
    }

    let mut view = match previous {
        Some(view) if view.size == size => view,
        old => {
            let out = GpuTracer::output_texture(&render_state.device, size.0, size.1);
            let out_view = out.create_view(&Default::default());

            // A resized view keeps its scene and egui texture id
            let old_has_image = old.as_ref().is_some_and(|previous| previous.has_image);
            let old_spp = old.as_ref().map_or(1, |previous| rescale_spp(previous.spp, previous.size, size));
            let mut held_since = old.as_ref().map_or(now, |previous| previous.held_since);
            let mut held = None;
            let mut held_out = None;
            let read = old.as_ref().map_or_else(Arc::default, |previous| previous.read.clone());
            let status = old.as_ref().map_or_else(
                || Arc::new(Mutex::new(GpuStatus { time: GpuTime::new(&render_state.device, &render_state.queue), ..Default::default() })),
                |previous| previous.status.clone(),
            );
            let budget_state = old.as_ref().map_or_else(|| Arc::new(Mutex::new(budget(app))), |previous| previous.budget.clone());
            let (texture, scene_key, scene, spp_control) = match old {
                // Returning to full size: the old image stays up under its own texture id
                Some(mut old) if old.has_image => {
                    let mut renderer = render_state.renderer.write();
                    let shown = old.held.take().unwrap_or(old.texture);
                    let shown_out = old.held_out.take().unwrap_or(old.out);
                    if shown != old.texture {
                        renderer.free_texture(&old.texture);
                    }

                    held = Some(shown);
                    held_out = Some(shown_out);
                    held_since = now;
                    (renderer.register_native_texture(&render_state.device, &out_view, wgpu::FilterMode::Linear), old.scene_key, old.scene, old.spp_control)
                }
                Some(mut old) => {
                    let mut renderer = render_state.renderer.write();
                    if let Some(texture) = old.held.take() {
                        renderer.free_texture(&texture);
                    }

                    renderer.update_egui_texture_from_wgpu_texture(&render_state.device, &out_view, wgpu::FilterMode::Linear, old.texture);
                    (old.texture, old.scene_key, old.scene, old.spp_control)
                }
                None => (
                    render_state.renderer.write().register_native_texture(&render_state.device, &out_view, wgpu::FilterMode::Linear),
                    scene_key.clone(),
                    Arc::new(trace_scene(app, false)),
                    SppControl::default(),
                ),
            };

            GpuView {
                size,
                scene_key,
                scene,
                key: String::new(),
                started: now,
                out,
                out_view,
                texture,
                status,
                budget: budget_state,
                spp: old_spp,
                spp_control,
                read,
                has_image: old_has_image,
                held,
                held_out,
                held_since,
            }
        }
    };

    let (samples, error) = {
        let mut status = view.status.lock().unwrap_or_else(PoisonError::into_inner);
        if view.key != key {
            status.samples = 0;
            status.time.reset();
        }

        (status.samples, status.error.take())
    };

    // An error belongs to the scene and effect settings the callback received
    if let Some((failed_effects, error)) = error.filter(|(failed_effects, _)| view.scene_key == scene_key && *failed_effects == display.effects) {
        if texturecraft_render::gpu_memory::is_device_error(&error) {
            fail_gpu(app, (scene_key, failed_effects), error);
            let shown = show_image(view.has_image).then_some(view.held.unwrap_or(view.texture));
            app.render.gpu = Some(view);
            return Some(GpuFrame { texture: shown, callback: None });
        }

        log::warn!("GPU path tracing cannot take this scene, rendering on the CPU: {error}");
        app.render.gpu_error = Some((scene_key, error));
        app.render.gpu = Some(view);
        return None;
    }

    if view.key != key {
        view.key = key.clone();
        view.started = now;
    }
    if view.scene_key != scene_key {
        view.scene = Arc::new(trace_scene(app, false));
        view.scene_key = scene_key;
    }

    let current_budget = budget(app);
    if let Ok(mut shared_budget) = view.budget.lock() {
        *shared_budget = current_budget;
    }
    let (time_pending, elapsed) = {
        let mut status = view.status.lock().unwrap_or_else(PoisonError::into_inner);
        let pending = status.time.poll(&render_state.device);
        (pending, status.time.elapsed())
    };
    app.render.elapsed = elapsed;
    if time_pending {
        ctx.request_repaint();
    }
    let max_samples = current_budget.samples;
    if samples < max_samples
        && !gpu_time_blocked(app)
        && current_budget.remaining(samples, view.status.lock().unwrap_or_else(PoisonError::into_inner).time.elapsed()) > 0
    {
        // Loading time includes compositing, so it cannot reliably steer the tracer's sample count. A later pass of a
        // frame has no elapsed time, so it steers nothing
        if loading {
            view.spp = view.spp.min(LOADING_MAX_SPP);
        } else {
            view.spp = view.spp_control.next(view.spp, pass_elapsed(ctx));
        }
        app.render.elapsed = view.status.lock().unwrap_or_else(PoisonError::into_inner).time.elapsed();
        ctx.request_repaint();
    }

    app.render.samples = samples;
    if poll_read(app, &render_state.device, &view.read, true) {
        ctx.request_repaint();
    }

    let callback = TraceCallback {
        key,
        scene: view.scene.clone(),
        camera: app.session.camera,
        settings: settings(app),
        display,
        budget: view.budget.clone(),
        spp: view.spp,
        loading,
        now,
        size,
        out_view: view.out_view.clone(),
        status: view.status.clone(),
    };
    if let Some(held) = view.held {
        let elapsed = now - view.held_since;
        if holds_previous(samples, elapsed) {
            // A render capped below the hold threshold still needs a frame to release the image
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((SETTLE_HOLD_MAX_S - elapsed).max(0.0)));
        } else {
            render_state.renderer.write().free_texture(&held);
            view.held = None;
            view.held_out = None;
        }
    }

    let shown = show_image(view.has_image).then_some(view.held.unwrap_or(view.texture));
    app.render.gpu = Some(view);
    Some(GpuFrame { texture: shown, callback: Some(callback) })
}

/// Advance "Save render..." on the GPU: map the copy once its frame was submitted, then save.
/// True while it is pending.
fn poll_read(app: &mut TextureCraftApp, device: &wgpu::Device, source: &Mutex<Read>, allow_save: bool) -> bool {
    let mut read = source.lock().unwrap_or_else(PoisonError::into_inner);
    let pixels = match std::mem::take(&mut *read) {
        Read::Copied(r) => {
            r.map();
            *read = Read::Mapping(r);
            None
        }
        Read::Mapping(r) => {
            // Native backends need polling to run map callbacks
            let _ = device.poll(wgpu::PollType::Poll);
            match r.take() {
                Some(px) => Some(px),
                None => {
                    *read = Read::Mapping(r);
                    None
                }
            }
        }
        other => {
            *read = other;
            None
        }
    };
    let pending = matches!(*read, Read::Copied(_) | Read::Mapping(_));
    drop(read);
    match pixels {
        Some(Some((width, height, pixels))) if allow_save => {
            let png = encode_png(width, height, &pixels);
            save(app, png);
        }
        Some(Some(_)) => {}
        Some(None) => app.toast(tr("Couldn't read the render back from the GPU"), true),
        None => {}
    }
    pending
}

/// Adds samples on the GPU and resolves them into the shown texture.
#[derive(Clone)]
pub(crate) struct TraceCallback {
    key: String,
    scene: Arc<TraceScene>,
    camera: OrbitCamera,
    settings: TraceSettings,
    display: TraceDisplay,
    budget: Arc<Mutex<Budget>>,
    spp: u32,
    /// Textures are still loading (see [`LOADING_RESTART_S`]) and the egui time of this frame.
    loading: bool,
    now: f64,
    size: (u32, u32),
    out_view: wgpu::TextureView,
    status: Arc<Mutex<GpuStatus>>,
}

impl TraceCallback {
    /// Synchronize scene data, add samples and resolve the frame for the UI.
    fn run(
        &self,
        state: &mut TraceState,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        renderer: &Renderer,
    ) -> Result<(Option<Resolved>, bool), String> {
        let mut status = self.status.lock().unwrap_or_else(PoisonError::into_inner);
        if status.paused || status.time.pending() {
            return Ok((None, false));
        }
        let retry_unsubmitted = std::mem::take(&mut status.retry_trace);

        let tracer = &mut state.tracer;
        if !state.scene.as_ref().is_some_and(|scene| Arc::ptr_eq(scene, &self.scene)) {
            tracer.set_scene(device, queue, &self.scene)?;
            state.scene = Some(self.scene.clone());
        }

        let sync_textures = take_in_textures(self.loading, self.now, state.last_sync);
        if sync_textures {
            state.last_sync = self.now;
        }
        let sync_materials = sync_textures && tracer.sync_materials(device, queue, encoder, renderer)?;
        let reset = retry_unsubmitted || sync_materials || state.key != self.key;
        if reset {
            tracer.reset(device, encoder, self.size.0, self.size.1)?;
            status.time.reset();
            #[cfg(test)]
            {
                state.resets += 1;
            }
            state.key.clone_from(&self.key);
            state.resolved = None;
        }

        let budget = *self.budget.lock().unwrap_or_else(PoisonError::into_inner);
        let samples = tracer.samples();
        let do_trace = status.time.remaining(budget, samples) > 0;
        if do_trace {
            let spp = self.spp.min(budget.remaining(samples, status.time.elapsed()));
            let writes = status.time.writes(0);
            tracer.pass_with_timestamps(device, queue, encoder, &self.camera, &self.settings, (spp, writes));
            #[cfg(test)]
            {
                state.sampling_passes += 1;
            }
        }

        let output = (tracer.samples(), (self.display.denoise, self.display.effects));
        let do_resolve = !status.time.blocked(budget) && (state.resolved != Some(output) || status.resolved_output != Some(output));
        if do_resolve {
            let writes = status.time.writes(if do_trace { 2 } else { 0 });
            tracer.resolve_with_timestamps(device, queue, encoder, &self.display, &self.out_view, writes);
            state.resolved = Some(output);
        }
        if do_trace || do_resolve {
            status.time.submit(encoder, do_trace && do_resolve);
        }
        let resolved = do_resolve.then_some(output).or_else(|| (status.resolved_output == Some(output)).then_some(output));
        let encoded_work = reset || do_trace || do_resolve;
        drop(status);

        Ok((resolved, encoded_work))
    }
}

impl CallbackTrait for TraceCallback {
    /// Submit tracing work and report its samples or failure to the next UI frame.
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let state = match resources.remove::<TraceState>() {
            Some(trace_state) => Ok(trace_state),
            None => GpuTracer::new(device).map(|tracer| TraceState {
                tracer,
                scene: None,
                key: String::new(),
                resolved: None,
                last_sync: f64::MIN,
                #[cfg(test)]
                resets: 0,
                #[cfg(test)]
                sampling_passes: 0,
            }),
        };
        let result = state.and_then(|mut trace_state| {
            let render_result = match resources.get_mut::<crate::gpu::GpuState>() {
                Some(gpu) => {
                    let result = match self.run(&mut trace_state, device, queue, encoder, &gpu.renderer) {
                        // Out of GPU memory: free the compositor's cached inputs and the traced scene, then try once more
                        Err(error) if texturecraft_render::gpu_memory::is_out_of_memory(&error) => {
                            log::warn!("GPU path tracing ran out of memory, freeing cached GPU inputs and retrying: {error}");
                            gpu.renderer.release_all_composite_inputs();
                            trace_state.tracer.release();
                            (trace_state.scene, trace_state.resolved) = (None, None);
                            trace_state.key.clear();
                            trace_state.last_sync = f64::MIN;
                            self.run(&mut trace_state, device, queue, encoder, &gpu.renderer)
                        }
                        result => result,
                    };
                    gpu.report_cache_usage();
                    result
                }
                None => Err("the viewport renderer is missing".into()),
            };

            let samples = trace_state.tracer.samples();
            resources.insert(trace_state);
            render_result.map(|(resolved, encoded_work)| (samples, resolved, encoded_work))
        });
        let mut status = self.status.lock().unwrap_or_else(PoisonError::into_inner);
        status.prepared_resolved = None;
        status.prepared_samples = None;
        match result {
            Ok((samples, resolved, encoded_work)) => {
                status.frame_prepared = encoded_work;
                status.prepared_samples = Some(samples);
                status.prepared_resolved = resolved;
            }
            Err(error) => {
                // An error may follow partial encoding or a tracer-state update. If this frame
                // never reaches paint, reset and retry that work on the next callback.
                status.frame_prepared = true;
                status.error = Some((self.display.effects, error));
            }
        }

        Vec::new()
    }

    fn paint(&self, _info: egui::PaintCallbackInfo, _pass: &mut wgpu::RenderPass<'static>, _resources: &CallbackResources) {
        let mut status = self.status.lock().unwrap_or_else(PoisonError::into_inner);
        status.frame_prepared = false;
        if let Some(samples) = status.prepared_samples.take() {
            status.samples = samples;
        }
        if let Some(resolved) = status.prepared_resolved.take() {
            status.resolved_output = Some(resolved);
            status.has_image = true;
        }
    }
}

fn release_gpu(app: &mut TextureCraftApp) -> Option<Arc<Mutex<Read>>> {
    let view = app.render.gpu.take()?;
    view.status.lock().unwrap_or_else(PoisonError::into_inner).paused = true;
    if let Some(render_state) = &app.render_state {
        let mut renderer = render_state.renderer.write();
        renderer.free_texture(&view.texture);
        if let Some(held) = view.held {
            renderer.free_texture(&held);
        }

        if let Some(state) = renderer.callback_resources.get_mut::<TraceState>() {
            state.tracer.release();
            (state.scene, state.resolved) = (None, None);
            state.key.clear();

            // The materials went with the release: the next render takes textures in at once
            state.last_sync = f64::MIN;
        }
    }
    Some(view.read)
}

fn retire_gpu(app: &mut TextureCraftApp) -> bool {
    let copy_wanted = app.render.gpu.as_ref().is_some_and(|view| matches!(&*view.read.lock().unwrap_or_else(PoisonError::into_inner), Read::Wanted));
    if copy_wanted && let (Some(view), Some(render)) = (&app.render.gpu, &app.render_state) {
        // A save can outlive the frame whose callback requested it. Copy the last image shown
        // with an explicitly submitted encoder before releasing the GPU view.
        view.copy_requested_image(render);
    }
    let Some(read) = release_gpu(app) else { return false };
    let state = std::mem::replace(&mut *read.lock().unwrap_or_else(PoisonError::into_inner), Read::Idle);
    match state {
        Read::Idle => false,
        Read::Wanted => {
            app.toast(tr("Couldn't read the render back from the GPU"), true);
            false
        }
        pending @ (Read::Copied(_) | Read::Mapping(_)) if app.render.retired_save.is_none() => {
            *read.lock().unwrap_or_else(PoisonError::into_inner) = pending;
            app.render.retired_save = Some(read);
            app.render.retired_save_project = app.render.project_id;
            true
        }
        Read::Copied(_) | Read::Mapping(_) => {
            app.toast(tr("Couldn't read the render back from the GPU"), true);
            false
        }
    }
}

/// What the Rendering card's controls changed in a pass, one field per control; [`apply_card`] writes it to the app
/// after the furniture is arranged, as the card reads the app without writing it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct CardEdit {
    max_samples: Option<u32>,
    max_seconds: Option<f64>,
    time_unit: Option<TimeUnit>,
    bounces: Option<u32>,
    denoise: Option<bool>,
    cpu: Option<bool>,
    paused: Option<bool>,
    save: bool,
    back: bool,
}

/// The whole number a samples or bounces field landed on, held to `1..=max`.
fn whole_count(value: Option<f64>, max: u32) -> Option<u32> {
    // The `as` cast saturates, and the clamp keeps the count inside the range the field shows
    value.filter(|value| value.is_finite()).map(|value| value.round().clamp(1.0, f64::from(max)) as u32)
}

/// A labelled whole-number field over `1..=max`; the count it landed on this pass, if it changed.
fn count_field(ui: &mut Ui, label: &'static str, value: u32, max: u32) -> Option<u32> {
    Field::new(label)
        .show(ui, |ui, _| {
            let field = NumberField::new(label, Bind::given(Some(f64::from(value)))).range(1.0..=f64::from(max)).whole_only(true).show(ui);
            field.edit.events.landed().copied().and_then(|landed| whole_count(landed, max)).filter(|&count| count != value)
        })
        .inner
        .flatten()
}

fn time_limit_edit(ui: &mut Ui, seconds: f64, mut unit: TimeUnit) -> (Option<f64>, Option<TimeUnit>) {
    let original_unit = unit;
    let seconds_per_unit = unit.seconds();
    let mut value = seconds / seconds_per_unit;
    // The container runs this body in an invisible sizing pass before it paints. Keep that raw egui row's widgets in
    // a separate ID scope so they cannot clash with the visible controls in the same frame.
    let id = if ui.is_sizing_pass() { "render-time-limit-measure" } else { "render-time-limit" };
    let changed = ui
        .push_id(id, |ui| {
            ui.horizontal_wrapped(|ui| {
                Text::new(tr("Maximum time")).show(ui);
                let edit = ui
                    .add(egui::DragValue::new(&mut value).range(0.0..=f64::from(u32::MAX) / seconds_per_unit).max_decimals(3))
                    .on_hover_text(tr("Use zero for no time limit"));
                ui.ctx().accesskit_node_builder(edit.id, |node| node.set_label(tr("Maximum time")));
                egui::ComboBox::from_label(tr("Time unit")).selected_text(unit.label()).show_ui(ui, |ui| {
                    for choice in TimeUnit::ALL {
                        ui.selectable_value(&mut unit, choice, choice.label());
                    }
                });
                edit.changed()
            })
            .inner
        })
        .inner;
    (changed.then_some(value * unit.seconds()), (unit != original_unit).then_some(unit))
}

#[cfg(test)]
fn time_limit(app: &mut TextureCraftApp, ui: &mut Ui, current: Budget) {
    let (seconds, unit) = time_limit_edit(ui, current.seconds, app.render.time_unit);
    if let Some(seconds) = seconds {
        app.ui.render.max_seconds = seconds;
    }
    if let Some(unit) = unit {
        app.render.time_unit = unit;
    }
    refresh_gpu_budget(app);
}

pub(crate) fn poll_retired_save(app: &mut TextureCraftApp, ctx: &egui::Context) {
    sync_project(app);
    let Some(read) = app.render.retired_save.take() else { return };
    let owner = app.render.retired_save_project.take();
    let allow_save = owner.is_some() && owner == app.render.project_id;
    let Some(device) = app.render_state.as_ref().map(|render| render.device.clone()) else {
        app.toast(tr("Couldn't read the render back from the GPU"), true);
        return;
    };
    if poll_read(app, &device, &read, allow_save) {
        app.render.retired_save = Some(read);
        app.render.retired_save_project = owner;
        ctx.request_repaint();
    }
}

#[cfg(test)]
fn show_cpu(app: &mut TextureCraftApp, ui: &mut Ui, rect: Rect) {
    let texture = advance_cpu(app, ui.ctx(), rect);
    if let Some(texture) = texture {
        ui.painter().image(texture, rect, Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)), Color32::WHITE);
    }
}

#[cfg(test)]
fn show_gpu(app: &mut TextureCraftApp, ui: &mut Ui, rect: Rect) -> bool {
    let Some(frame) = advance_gpu(app, ui.ctx(), rect) else { return false };
    match frame.callback {
        Some(callback) => {
            let frame = RenderFrame::Gpu { texture: frame.texture, callback: Box::new(callback) };
            for shape in paint(&frame, rect) {
                ui.painter().add(shape);
            }
        }
        None => {
            let frame = RenderFrame::Texture { texture: frame.texture };
            for shape in paint(&frame, rect) {
                ui.painter().add(shape);
            }
        }
    }
    true
}

#[cfg(test)]
fn show(app: &mut TextureCraftApp, ui: &mut Ui, rect: Rect) {
    if (app.render.is_paused() || !app.ui.render.cpu) && show_gpu(app, ui, rect) {
        return;
    }
    show_cpu(app, ui, rect);
}

/// The Rendering card at the top start of the 3D view while Rendering mode is on: the render's status and progress,
/// its settings, "Save render..." and "Back to painting". It reads the app only; what its controls change comes back
/// in `out` for [`apply_card`].
pub(crate) fn card<'c>(app: &'c TextureCraftApp, out: &'c mut Option<CardEdit>) -> Option<Placed<'c>> {
    if app.ui.mode != crate::state::Mode::Rendering {
        return None;
    }

    // After `advance`, the GPU view exists exactly when the GPU took the frame
    let on_gpu = app.render.gpu.is_some();
    let render_budget = budget(app);
    let max = render_budget.samples;
    let samples = app.render.samples;
    let paused = app.render.is_paused();
    let running = !paused && render_budget.remaining(samples, app.render.elapsed) > 0;
    let template = match (running, on_gpu) {
        (true, true) => n_("Rendering on GPU: {n} / {max} samples, {s} s"),
        (true, false) => n_("Rendering on CPU: {n} / {max} samples, {s} s"),
        (false, true) => n_("Done on GPU: {n} / {max} samples, {s} s"),
        (false, false) => n_("Done on CPU: {n} / {max} samples, {s} s"),
    };
    // A failure belongs to the post effects it resolved: other effect settings show their own render
    let effects = display(app).effects;
    let cpu_error = app
        .render
        .cpu_error
        .as_ref()
        .filter(|((_, failed_effects), _)| *failed_effects == effects)
        .map(|(_, error)| error)
        .or_else(|| app.render.effect_error(effects))
        .filter(|_| !on_gpu);
    let status = match cpu_error {
        Some(error) => cpu_failure_text(error),
        None if paused => trf("Paused: {n} / {max} samples, {s} s", &[("n", &samples), ("max", &max), ("s", &format!("{:.1}", app.render.elapsed))]),
        None if gpu_time_blocked(app) => tr("GPU time limit unavailable. Select Render on the CPU or set Maximum time to zero.").to_owned(),
        None => trf(template, &[("n", &samples), ("max", &max), ("s", &format!("{:.1}", app.render.elapsed))]),
    };
    let failed = cpu_error.is_some();
    let refused = app
        .render
        .gpu_error
        .as_ref()
        .filter(|_| !on_gpu && !app.ui.render.cpu)
        .map(|(_, error)| trf("The GPU couldn't render this scene: {error}", &[("error", error)]));
    let failure = app
        .render
        .gpu_failure
        .as_ref()
        .filter(|((_, failed_effects), _)| on_gpu && *failed_effects == effects)
        .map(|(_, error)| trf("The GPU couldn't render this scene: {error}", &[("error", error)]));
    let saving = app.render.gpu.as_ref().is_some_and(|g| !matches!(*g.read.lock().unwrap_or_else(PoisonError::into_inner), Read::Idle));
    let ready = if on_gpu {
        app.render.gpu.as_ref().is_some_and(|view| gpu_save_ready(view.has_image, saving))
    } else {
        app.render.shown.is_some() && (paused || gpu_time_blocked(app) || (!failed && app.render.shown_output == Some(output(app))))
    };
    let offers_cpu = app.render_state.as_ref().is_some_and(|rs| GpuTracer::supported(&rs.device));
    let settings = app.ui.render;
    let time_unit = app.render.time_unit;

    let body = move |ui: &mut Ui, _: &mut BodyCx<'_>| {
        let mut edit = CardEdit::default();
        let line = Text::new(status.clone()).shade(Shade::Muted);
        match &refused {
            Some(reason) => line.tooltip(reason.clone()).show(ui),
            None => line.show(ui),
        };
        if let Some(failure) = &failure {
            Text::new(failure.clone()).tone(Tone::Bad).show(ui);
        }

        Progress::new(samples as f32 / max as f32).show(ui);
        Row::new().show(ui, |ui, _| {
            edit.max_samples = count_field(ui, tr("Samples"), settings.max_samples, texturecraft_render::trace::MAX_TRACE_SAMPLES);
            edit.bounces = count_field(ui, tr("Bounces"), settings.bounces, texturecraft_render::trace::MAX_BOUNCES);
        });
        let (max_seconds, selected_unit) = time_limit_edit(ui, settings.max_seconds, time_unit);
        edit.max_seconds = max_seconds;
        edit.time_unit = selected_unit;
        let denoise = Checkbox::new(Bind::given(settings.denoise))
            .label(tr("Denoise"))
            .tooltip(tr("Filter the remaining noise while keeping edges and texture detail"))
            .show(ui);
        edit.denoise = denoise.events.landed().copied().filter(|&on| on != settings.denoise);
        if offers_cpu {
            let cpu = Checkbox::new(Bind::given(settings.cpu))
                .label(tr("Render on the CPU"))
                .tooltip(tr("Path trace on the processor instead of the graphics card (slower)"))
                .show(ui);
            edit.cpu = cpu.events.landed().copied().filter(|&on| on != settings.cpu);
        }

        if Button::new(if paused { tr("Resume") } else { tr("Pause") }).show(ui).clicks > 0 {
            edit.paused = Some(!paused);
        }
        edit.save = Button::new(tr("Save render...")).enabled(ready).show(ui).clicks > 0;
        edit.back = Button::new(tr("Back to painting")).show(ui).clicks > 0;
        (edit != CardEdit::default()).then_some(edit)
    };
    Some(Placed::container_with_output("render-card", GroupBox::new(tr("RENDERING"), None).fill(false).surface(SurfaceKind::Popup), body, out))
}

/// Writes what the Rendering card changed in a pass: its settings, a save of the shown render and the return to
/// painting.
pub(crate) fn apply_card(app: &mut TextureCraftApp, ctx: &egui::Context, edit: CardEdit) {
    let settings = &mut app.ui.render;
    if let Some(max_samples) = edit.max_samples {
        settings.max_samples = max_samples;
    }
    if let Some(max_seconds) = edit.max_seconds {
        settings.max_seconds = max_seconds;
    }
    if let Some(bounces) = edit.bounces {
        settings.bounces = bounces;
    }
    if let Some(denoise) = edit.denoise {
        settings.denoise = denoise;
    }
    if let Some(cpu) = edit.cpu {
        settings.cpu = cpu;
    }
    if let Some(unit) = edit.time_unit {
        app.render.time_unit = unit;
    }
    refresh_gpu_budget(app);
    if let Some(paused) = edit.paused {
        set_paused(app, ctx, paused);
    }

    if edit.save {
        match app.render.gpu.as_ref() {
            Some(g) => {
                if let Some(render) = &app.render_state {
                    g.request_save(render);
                }
            }
            None => {
                let png = app.render.encode_shown_png();
                save(app, png);
            }
        }
    }
    if edit.back {
        app.ui.mode = crate::state::Mode::Painting;
    }
}

/// Unmultiplied RGBA pixels of a render as PNG bytes; `None` when the encoder fails.
fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let image = craft::image_codecs::Image::from_u8(width, height, craft::image_codecs::ChannelLayout::Rgba, rgba.to_vec()).ok()?;
    craft::image_codecs::encode(&image, craft::image_codecs::Format::Png, &Default::default()).ok()
}

/// Save the shown render as PNG.
fn save(app: &mut TextureCraftApp, png: Option<Vec<u8>>) {
    let Some(png) = png else {
        app.toast(tr("Couldn't encode the render"), true);
        return;
    };

    let name = format!("{}_render.png", texturecraft_engine::formats::export::sanitize_file_stem(&app.session.doc.project.name));
    #[cfg(not(target_arch = "wasm32"))]
    {
        use crate::file_dialogs::Bound;
        let request = craft::host::PickRequest::save("render").filter(tr("PNG image"), &["png"]).file_name(name);
        app.ask_file(request, Bound::App, move |app, paths| {
            let Some(path) = paths.first() else { return };
            match std::fs::write(path, &png) {
                Ok(()) => app.toast(trf("Saved {path}", &[("path", &path.display())]), false),
                Err(e) => app.toast(trf("Couldn't save the render: {error}", &[("error", &e)]), true),
            }
        });
    }
    #[cfg(target_arch = "wasm32")]
    match crate::web_files::download(&name, &png) {
        Ok(()) => app.toast(trf("Downloaded {name}", &[("name", &name)]), false),
        Err(e) => app.toast(trf("Couldn't save the render: {error}", &[("error", &e)]), true),
    }
}

impl RenderView {
    /// Samples the shown render has taken.
    pub(crate) fn samples(&self) -> u32 {
        self.samples
    }

    pub(crate) fn is_paused(&self) -> bool {
        self.paused_at.is_some()
    }

    pub(crate) fn status(&self, app: &TextureCraftApp) -> serde_json::Value {
        let current = app.session.project_open && self.project_id == Some(app.session.project_id);
        serde_json::json!({
            "paused": current && self.is_paused(),
            "timeLimitBlocked": current && app.ui.mode == crate::state::Mode::Rendering && gpu_time_blocked(app),
            "samples": if current { self.samples } else { 0 },
            "elapsedSeconds": if current { self.elapsed } else { 0.0 },
        })
    }

    fn effect_error(&self, effects: TraceEffects) -> Option<&String> {
        self.cpu_effect_error.as_ref().filter(|(failed, _)| *failed == effects).map(|(_, error)| error)
    }

    /// Whether the GPU tracer renders the scene.
    pub(crate) fn on_gpu(&self) -> bool {
        self.gpu.is_some()
    }

    /// The shown CPU render as a PNG; the pixels stay with the view, so a second save writes them again.
    fn encode_shown_png(&self) -> Option<Vec<u8>> {
        let (width, height, pixels) = self.shown.as_ref()?;
        encode_png(*width, *height, pixels)
    }

    pub fn is_active(&self) -> bool {
        self.is_paused() || self.job.is_some() || self.gpu.is_some() || self.texture.is_some() || self.cpu_error.is_some()
    }
}

/// Window > Views > Renderer Settings: what the path tracer is doing. It sets its samples per
/// frame by itself and uses the camera and environment from Display Settings.
pub(crate) fn settings_body(app: &mut TextureCraftApp, ui: &mut Ui) {
    let tracer = if app.render.gpu.is_some() { tr("GPU") } else { tr("CPU") };
    let samples = app.render.samples.to_string();
    Field::new(tr("Tracer")).value(tracer).show(ui, |ui, _| {
        Text::new(tracer).shade(Shade::Muted).show(ui);
    });
    Field::new(tr("Samples")).value(samples.clone()).show(ui, |ui, _| {
        Text::new(samples.clone()).shade(Shade::Muted).show(ui);
    });
    Text::new(tr("The path tracer adds samples while the view stands still. Environment and camera come from Display Settings.")).shade(Shade::Muted).show(ui);
}

/// Stop rendering (leaving Rendering mode frees the worker, the GPU memory and the image).
pub fn stop(app: &mut TextureCraftApp) {
    retire_gpu(app);
    app.render = RenderView {
        project_id: app.render.project_id,
        retired_save: app.render.retired_save.take(),
        retired_save_project: app.render.retired_save_project.take(),
        ..RenderView::default()
    };
}
