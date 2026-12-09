//! XInput2 raw tablet events → egui Touch force, for the X11 window Xwayland serves to the pen.
//!
//! Copyright (c) 2026 ArtCraft Team and the PhotoCraft contributors for the adapted code.
//! Licensed under the MIT License or the Apache License, Version 2.0, at your option.
//!
//! Adapted from PhotoCraft (storytold/photocraft `f706a67cc3f82139d95287e18e0d210657dd9f10`,
//! MIT OR Apache-2.0):
//! `crates/tablet/src/xi.rs` (pure XInput2 state machine: Device, Axis, AxisKind, State,
//! valuators, fp3232) and `crates/tablet/src/x11.rs` (the XI2 background reader), mapped to
//! egui `Event::Touch` instead of PhotoCraft's StylusFeed. See the repository's NOTICE for
//! the port.
//!
//! winit 0.30 selects XI2 events on the master pointer, whose valuator layout changes with which
//! slave is active, and which go to winit alone during a pointer grab (a drag). Raw events
//! (`XI_RawMotion`, `XI_RawButtonPress/Release`) selected on the root window reach every client
//! and always carry the slave's device ID, so the pressure maps correctly grabbed or not.
//!
//! Each frame, [`TabletFeed::inject`] reads the latest pressure and inserts an `Event::Touch`
//! with `force = Some(pressure)` into egui's raw input, where
//! `texturecraft_ui_egui::viewport::pen_pressure` reads it. No `unsafe`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{self, ConnectionExt as _, DeviceClassData, DeviceType, XIEventMask};
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

/// A fixed egui touch device ID for the pen, distinct from any touchscreen the user may have.
const PEN_DEVICE_ID: egui::TouchDeviceId = egui::TouchDeviceId(0x786f_786f_786f_786f);
/// A single pen contact.
const PEN_TOUCH_ID: egui::TouchId = egui::TouchId(0);

/// `XIAllDevices`: receives events from all devices, slaves included.
const ALL_DEVICES: u16 = 0;
const MAX_QUERY_WARNINGS: u8 = 4;
const MAX_AXES: usize = 64;
const MAX_DEVICES: usize = 256;

// ── Pure XInput2 state machine (adapted from photocraft-tablet/xi.rs) ───────────────────────

/// Which pen axis a valuator carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum AxisKind {
    Pressure,
    TiltX,
    TiltY,
    Rotation,
}

impl AxisKind {
    fn from_label(label: &str) -> Option<Self> {
        match label {
            "Abs Pressure" => Some(Self::Pressure),
            "Abs Tilt X" => Some(Self::TiltX),
            "Abs Tilt Y" => Some(Self::TiltY),
            "Abs Rotary Z" => Some(Self::Rotation),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Axis {
    kind: AxisKind,
    number: u16,
    min: f64,
    max: f64,
}

impl Axis {
    fn map(&self, v: f64) -> f32 {
        if !v.is_finite() {
            return 1.0;
        }
        let span = self.max - self.min;
        if span.is_finite() && span > 0.0 {
            ((v - self.min) / span).clamp(0.0, 1.0) as f32
        } else {
            v.clamp(0.0, 1.0) as f32
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Device {
    id: u16,
    name: String,
    axes: Vec<Axis>,
}

impl Device {
    fn new(id: u16, name: &str, valuators: impl IntoIterator<Item = (u16, String, f64, f64)>) -> Self {
        let axes = valuators
            .into_iter()
            .filter(|(n, ..)| usize::from(*n) < MAX_AXES)
            .filter_map(|(number, label, min, max)| {
                Some(Axis { kind: AxisKind::from_label(&label)?, number, min, max })
            })
            .take(MAX_AXES)
            .collect();
        Self { id, name: name.to_string(), axes }
    }

    fn is_tablet(&self) -> bool {
        self.axes.iter().any(|a| a.kind == AxisKind::Pressure)
    }
}

/// Per-device last pressure and XInput2 device list.
#[derive(Default)]
struct State {
    devices: HashMap<u16, Device>,
    last_pressure: HashMap<u16, f32>,
}

impl State {
    fn set_devices(&mut self, devices: impl IntoIterator<Item = Device>) {
        let new: HashMap<_, _> = devices.into_iter().take(MAX_DEVICES).map(|d| (d.id, d)).collect();
        // Drop cached pressure only for devices whose axes changed.
        self.last_pressure.retain(|id, _| {
            match (self.devices.get(id), new.get(id)) {
                (Some(old), Some(next)) => old.axes == next.axes,
                _ => false,
            }
        });
        self.devices = new;
    }

    /// Process a raw event from slave device `id` with its changed valuators.
    /// Returns `Some(pressure)` for a tablet device, `None` for a known mouse (or on a device
    /// change since the last query); unknown ids (master, unqueried) return `None`.
    fn handle(&mut self, id: u16, valuators: impl IntoIterator<Item = (u16, f64)>) -> Option<f32> {
        let dev = self.devices.get(&id)?;
        if !dev.is_tablet() {
            return None;
        }
        let pressure_axis = dev.axes.iter().find(|a| a.kind == AxisKind::Pressure).copied();
        if let Some(axis) = pressure_axis {
            for (n, v) in valuators {
                if n == axis.number {
                    self.last_pressure.insert(id, axis.map(v));
                }
            }
        }
        Some(*self.last_pressure.get(&id).unwrap_or(&0.0))
    }
}

/// 32.32 fixed-point X value as f64.
fn fp3232(integral: i32, frac: u32) -> f64 {
    f64::from(integral) + f64::from(frac) / 4_294_967_296.0
}

/// Bit values in a valuator mask (32 bits per word, LSB first) paired with their values.
fn valuators<'a>(mask: &'a [u32], values: &'a [f64]) -> impl Iterator<Item = (u16, f64)> + 'a {
    let numbers = mask.iter().enumerate().flat_map(|(w, bits)| {
        (0..32u32).filter(move |b| bits & (1 << b) != 0).map(move |b| w.saturating_mul(32).saturating_add(b as usize))
    });
    numbers.zip(values.iter().copied()).filter_map(|(n, v)| u16::try_from(n).ok().map(|n| (n, v)))
}

// ── Shared state and UI-side feed ────────────────────────────────────────────────────────────

/// Contact state shared between the XI2 reader thread and the UI thread.
#[derive(Clone, Copy, Default)]
struct PressureState {
    /// `Some(p)` while the pen button is physically held; `None` once it lifts.
    /// Cleared on release so mouse strokes after a pen stroke use `viewport::pen_pressure`'s
    /// fresh-press fallback of 1.0 instead of a stale value.
    pressing: Option<f32>,
    /// Pressure saved from a press+release that completed before inject ran (light tap).
    /// `inject` consumes this in one frame then resets it to `None`.
    tapped: Option<f32>,
}
type SharedPressure = Arc<Mutex<PressureState>>;

/// Injects egui `Event::Touch` force values derived from XInput2 pen pressure.
///
/// Call [`Self::inject`] from `eframe::App::raw_input_hook` each frame before the app's own
/// hook. When the pen has pressure, it inserts one `TouchPhase::Move` event with the pen's
/// force so that `texturecraft_ui_egui::viewport::pen_pressure` returns the correct value.
/// No event is injected while the pen hovers (pressure == 0) or when the mouse is active.
pub struct TabletFeed {
    shared: SharedPressure,
}

impl TabletFeed {
    /// Insert an egui `Event::Touch` for this frame's pen pressure, if any.
    pub fn inject(&self, raw: &mut egui::RawInput) {
        let pressure = {
            let mut guard = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            match (guard.pressing, guard.tapped) {
                (Some(p), _) => p,          // pen currently held
                (None, Some(p)) => { guard.tapped = None; p }  // light tap: consume once
                (None, None) => return,     // no pen activity; mouse gets 1.0 fallback
            }
        };

        if pressure <= 0.0 {
            return;
        }

        // Find the pointer position for this frame. pen_pressure ignores the Touch position, but
        // egui requires a finite one.
        let pos = raw
            .events
            .iter()
            .rev()
            .find_map(|e| if let egui::Event::PointerMoved(pos) = e { Some(*pos) } else { None })
            .unwrap_or(egui::Pos2::ZERO);

        raw.events.push(egui::Event::Touch {
            device_id: PEN_DEVICE_ID,
            id: PEN_TOUCH_ID,
            phase: egui::TouchPhase::Move,
            pos,
            force: Some(pressure.clamp(0.0, 1.0)),
        });
    }
}

// ── Background reader (adapted from photocraft-tablet/x11.rs) ────────────────────────────────

/// Start the XI2 background reader and return a [`TabletFeed`] for the main thread to call each
/// frame. Connection setup and device discovery happen on the worker thread so the UI thread is
/// never blocked waiting for the X server.
pub fn spawn(egui_ctx: egui::Context) -> TabletFeed {
    let shared: SharedPressure = Arc::new(Mutex::new(PressureState::default()));
    let thread_shared = shared.clone();
    if let Err(e) = std::thread::Builder::new()
        .name("texturecraft-tablet-xi2".into())
        .spawn(move || {
            if let Err(e) = connect_and_run(thread_shared, egui_ctx) {
                eprintln!("texturecraft: tablet pressure unavailable: {e}");
            }
        })
    {
        eprintln!("texturecraft: tablet pressure unavailable: cannot start thread: {e}");
    }
    TabletFeed { shared }
}

/// Connect to `$DISPLAY`, select XI2 raw events, discover devices and run the event loop.
/// Runs entirely on the worker thread started by [`spawn`].
fn connect_and_run(shared: SharedPressure, egui_ctx: egui::Context) -> Result<(), String> {
    let (conn, screen) =
        RustConnection::connect(None).map_err(|e| format!("cannot connect to the X server: {e}"))?;
    let root = conn
        .setup()
        .roots
        .get(screen)
        .map(|s| s.root)
        .ok_or_else(|| format!("X screen {screen} not found"))?;

    // Raw events for everyone need XI 2.1; ask for 2.2.
    let version = conn
        .xinput_xi_query_version(2, 2)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| format!("no XInput2: {e}"))?;
    if (version.major_version, version.minor_version) < (2, 1) {
        return Err(format!("XInput {}.{} (raw events need 2.1)", version.major_version, version.minor_version));
    }

    let mask = XIEventMask::RAW_MOTION
        | XIEventMask::RAW_BUTTON_PRESS
        | XIEventMask::RAW_BUTTON_RELEASE
        | XIEventMask::HIERARCHY
        | XIEventMask::DEVICE_CHANGED;
    conn.xinput_xi_select_events(root, &[xinput::EventMask { deviceid: ALL_DEVICES, mask: vec![mask] }])
        .map_err(|e| e.to_string())?
        .check()
        .map_err(|e| format!("XISelectEvents: {e}"))?;

    let mut xi_state = State::default();
    let mut query_warnings = 0u8;
    let initial_devices = query_devices(&conn, &mut query_warnings);
    log_pen_devices(&initial_devices);
    xi_state.set_devices(initial_devices);

    run(conn, xi_state, shared.clone(), egui_ctx, query_warnings);

    // Reader exited (X connection dropped or error). Clear any residual press so stale
    // pressure is not injected on subsequent frames.
    *shared.lock().unwrap_or_else(|e| e.into_inner()) = PressureState::default();
    Ok(())
}

/// Event loop: read until the connection closes.
fn run(conn: RustConnection, mut xi_state: State, shared: SharedPressure, egui_ctx: egui::Context, mut query_warnings: u8) {
    loop {
        let event = match conn.wait_for_event() {
            Ok(event) => event,
            Err(error) => {
                log::warn!("tablet: XI2 reader stopped: {error}");
                break;
            }
        };

        // Split press / motion / release so each transition updates the shared state correctly.
        // Xwayland co-fires a virtual mouse slave event for every stylus raw event; handle()
        // returns None for non-tablet devices, so those leave shared alone and skip the repaint.
        let (is_press, is_release, pen_pressure) = match event {
            Event::XinputRawButtonPress(e) => {
                let values: Vec<f64> = e.axisvalues.iter().map(|v| fp3232(v.integral, v.frac)).collect();
                // Button 1 is the tip; barrel buttons (2, 3, …) must not start a new press state.
                (e.detail == 1, false, xi_state.handle(e.deviceid, valuators(&e.valuator_mask, &values)))
            }
            Event::XinputRawMotion(e) => {
                let values: Vec<f64> = e.axisvalues.iter().map(|v| fp3232(v.integral, v.frac)).collect();
                (false, false, xi_state.handle(e.deviceid, valuators(&e.valuator_mask, &values)))
            }
            Event::XinputRawButtonRelease(e) => {
                let values: Vec<f64> = e.axisvalues.iter().map(|v| fp3232(v.integral, v.frac)).collect();
                // Only the tip release ends the pressing state; a barrel-button release while the
                // tip is still down must not clear it.
                (false, e.detail == 1, xi_state.handle(e.deviceid, valuators(&e.valuator_mask, &values)))
            }
            Event::XinputHierarchy(_) | Event::XinputDeviceChanged(_) => {
                xi_state.set_devices(query_devices(&conn, &mut query_warnings));
                continue;
            }
            _ => continue,
        };

        // Non-tablet event (handle returned None): nothing to update, no repaint needed.
        let Some(p) = pen_pressure else { continue };

        let changed = {
            let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
            if is_press {
                // Button down: start (or restart) the pressing state.
                // Cancel any stale tap so a rapid double-press doesn't double-emit.
                let prev = guard.pressing;
                guard.pressing = Some(p);
                guard.tapped = None;
                prev != Some(p)
            } else if is_release {
                // Button up: move pressing → tapped so inject can emit it once (light-tap
                // bridge), then clear pressing so subsequent mouse strokes get 1.0.
                let was = guard.pressing.is_some();
                guard.tapped = guard.pressing.filter(|&q| q > 0.0);
                guard.pressing = None;
                was
            } else {
                // Motion or non-tip button: update pressure while the tip is held, including
                // zero (pen lifting), so stale positive force is not preserved.
                if let Some(cur) = guard.pressing {
                    guard.pressing = Some(p);
                    cur != p
                } else {
                    false
                }
            }
        };

        if changed {
            egui_ctx.request_repaint();
        }
    }
}

/// Query all slave pointer devices with their pen valuators (empty on failure).
fn query_devices(conn: &RustConnection, warnings: &mut u8) -> Vec<Device> {
    let reply = match conn.xinput_xi_query_device(ALL_DEVICES).map_err(|e| e.to_string()).and_then(|c| c.reply().map_err(|e| e.to_string())) {
        Ok(reply) => reply,
        Err(error) => {
            query_warning(warnings, format_args!("device query failed: {error}"));
            return Vec::new();
        }
    };

    let mut out = Vec::new();
    for info in reply.infos.iter().take(MAX_DEVICES) {
        if info.type_ != DeviceType::SLAVE_POINTER && info.type_ != DeviceType::FLOATING_SLAVE {
            continue;
        }
        let name = String::from_utf8_lossy(&info.name);
        let valuators: Vec<(u16, String, f64, f64)> = info
            .classes
            .iter()
            .take(MAX_AXES)
            .filter_map(|c| match &c.data {
                DeviceClassData::Valuator(v) => {
                    let label = atom_name(conn, v.label, info.deviceid, warnings)?;
                    Some((v.number, label, fp3232(v.min.integral, v.min.frac), fp3232(v.max.integral, v.max.frac)))
                }
                _ => None,
            })
            .collect();
        out.push(Device::new(info.deviceid, &name, valuators));
    }
    out
}

/// Look up an atom name, using the shared query-warning budget on failure.
fn atom_name(conn: &RustConnection, atom: u32, device: u16, warnings: &mut u8) -> Option<String> {
    if atom == 0 {
        return None;
    }
    match conn.get_atom_name(atom).map_err(|e| e.to_string()).and_then(|c| c.reply().map_err(|e| e.to_string())) {
        Ok(reply) => Some(String::from_utf8_lossy(&reply.name).into_owned()),
        Err(error) => {
            query_warning(warnings, format_args!("label atom {atom} for device {device}: {error}"));
            None
        }
    }
}

fn query_warning(warnings: &mut u8, message: std::fmt::Arguments<'_>) {
    if *warnings >= MAX_QUERY_WARNINGS {
        return;
    }
    *warnings += 1;
    let suffix = if *warnings == MAX_QUERY_WARNINGS { "; further query diagnostics suppressed" } else { "" };
    log::warn!("tablet: XI2 {message}{suffix}");
}

fn log_pen_devices(devices: &[Device]) {
    const MAX_LISTED: usize = 16;
    let pens: Vec<_> = devices.iter().filter(|d| d.is_tablet()).take(MAX_LISTED).collect();
    if pens.is_empty() {
        eprintln!("texturecraft: tablet: XI2 reader started; no pen devices found yet");
        return;
    }
    let total = devices.iter().filter(|d| d.is_tablet()).count();
    let names: Vec<_> = pens.iter().map(|d| {
        let pressure = d.axes.iter()
            .find(|a| a.kind == AxisKind::Pressure)
            .map(|a| format!(" pressure=[{:.0},{:.0}] valuator {}", a.min, a.max, a.number))
            .unwrap_or_default();
        format!("{}{} (id {})", d.name, pressure, d.id)
    }).collect();
    let suffix = if total > names.len() { format!("; {} further suppressed", total - names.len()) } else { String::new() };
    eprintln!("texturecraft: tablet: XI2 reader started; pen devices: {}{suffix}", names.join(", "));
}
