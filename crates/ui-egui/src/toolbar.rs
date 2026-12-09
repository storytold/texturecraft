//! The top bar (tool options, view and mode buttons), the tool shelf and the status bar

use std::ops::RangeInclusive;

use craft::behavior::IconId;
use craft::ui::bars::{Bar, BarKind, StatusMessage, StatusProgress};
use craft::ui::buttons::{IconButton, PopupMark, ToggleButton};
use craft::ui::choice::Segmented;
use craft::ui::contract::{Bind, BodyCx, Entry, MemoProps, PlainData, PopupKind, Props as _, Show as _, ShowContainer as _, TooltipSpec, Tracked, Trigger};
use craft::ui::display::{Divider, Icon, Shade, Text};
use craft::ui::form::{SliderField, SliderFieldLayout};
use craft::ui::layout_components::Row;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::primitives::IconSpec;
use craft::ui::rails::{LastUsed, RailFooter, RailTool as RailEntry, SlotId, ToolRail, ToolSlot};
use craft::ui::runtime::commands::CommandRef;
use egui::Ui;
use serde_json::json;
use texturecraft_engine::{FillMode, Tool};

use crate::TextureCraftApp;
use crate::frame_gizmo::warp_toolbar::{self, WarpTarget};
<<<<<<< HEAD
use crate::i18n::{n_, tr, trf};
use crate::project_form::NOT_AVAILABLE;
=======
use crate::i18n::{n_, tr};
use crate::keymap::{shortcut_of, tip};
>>>>>>> 1820b24b0a7bc239537ad5d8c0b934cca24c9691
use crate::state::{Mode, ViewLayout};

<<<<<<< HEAD
/// The catalog icon of a tool, on its shelf button and at the start of its options
pub(crate) fn tool_icon(tool: Tool) -> IconId {
    IconId::new(match tool {
        Tool::Paint => "brush",
        Tool::Eraser => "eraser",
        Tool::Projection => "cube_focus",
        Tool::PolygonFill => "pentagon",
        Tool::Smudge => "fingerprint",
        Tool::Clone => "stamp",
        Tool::ColorPicker => "eyedropper",
        Tool::Path => "pen_nib_straight",
        Tool::GeometryMask => "selection_slash",
    })
=======
mod cache_status;

const BAR_SPACING: f32 = 10.0;
const COMPACT_BAR_SPACING: f32 = 4.0;
const BAR_SEPARATOR_WIDTH: f32 = 6.0;

/// Height of the top bar, in points
const BAR_HEIGHT: f32 = 40.0;

/// Padding inside the top bar card on its left and right, in points
const BAR_PADDING: egui::Margin = egui::Margin::symmetric(8, 0);

pub fn tool_icon(tool: Tool) -> &'static str {
    match tool {
        Tool::Paint => ic::PAINT_BRUSH,
        Tool::Eraser => ic::ERASER,
        Tool::Projection => ic::CUBE_FOCUS,
        Tool::PolygonFill => ic::POLYGON,
        Tool::Smudge => ic::FINGERPRINT,
        Tool::Clone => ic::STAMP,
        Tool::ColorPicker => ic::EYEDROPPER,
        Tool::Path => ic::PEN_NIB_STRAIGHT,
        Tool::GeometryMask => ic::SELECTION_SLASH,
    }
>>>>>>> 1820b24b0a7bc239537ad5d8c0b934cca24c9691
}

/// The top bar: in Painting the selected tool's options (or the warp controls), a rule and the view buttons; the mode
/// buttons stay at the end, outside the scroll, in every mode
pub(crate) fn paint_bar(app: &mut TextureCraftApp, ui: &mut Ui) {
    let mode = app.ui.mode;
    Bar::new(tr("Tools"), BarKind::Options).trailing(move |ui: &mut Ui, _: &mut BodyCx<'_>| mode_buttons(ui, mode)).show(ui, |ui, _| {
        if mode != Mode::Painting {
            return;
        }

        let warp_target = WarpTarget::of(app);
        let tool_usable = warp_target.is_none() && app.session.tool_usable(app.session.tool.tool);
        if let Some(target) = warp_target {
            warp_toolbar::controls(app, ui, target);
        } else if tool_usable {
            tool_controls(app, ui);
        }

        if warp_target.is_some() || tool_usable {
            Divider::vertical().show(ui);
        }
        view_buttons(app, ui);
    });
}

/// Bake, Painting and Rendering, in reading order; each runs its mode command, which also greys it without a project
fn mode_buttons(ui: &mut Ui, current: Mode) {
    for (mode, icon, command) in
        [(Mode::Baking, "atom", "ui.mode.bake"), (Mode::Painting, "palette", "ui.mode.paint"), (Mode::Rendering, "aperture", "ui.mode.render")]
    {
        IconButton::command(IconId::new(icon), command).selected(current == mode).id_salt(command).show(ui);
    }
}

/// The layout, projection and rotation menus, a rule, then the screenshot and UV checker buttons
fn view_buttons(app: &mut TextureCraftApp, ui: &mut Ui) {
    // Only the layout works without a project: the others act on it
    let project_open = app.session.project_open;
    layout_menu(app, ui);
    projection_menu(app, ui, project_open);
    rotation_menu(app, ui, project_open);
    Divider::vertical().show(ui);

    let screenshot = IconButton::new(IconId::new("camera")).label(tr("Screenshot of the viewport")).enabled(project_open).show(ui);
    if screenshot.clicked() {
        app.toast(tr("Use the control channel or `texturecraft-cli render` for screenshots"), false);
    }

    let checker = app.session.view == texturecraft_engine::ViewMode::UvChecker;
    let uv_checker = IconButton::new(IconId::new("checkerboard")).label(tr("UV checker")).selected(checker).enabled(project_open).show(ui);
    if uv_checker.clicked() {
        let mode = if checker { "material" } else { "uvChecker" };
        app.run("viewport.view", json!({"mode": mode}));
    }
}

/// A view button that picks one of its menu's rows: it shows the current row's icon and reads as a combo box named by
/// that row
fn choice_button(ui: &mut Ui, id_salt: &str, icon: &'static str, current: &'static str, enabled: bool) -> egui::Response {
    IconButton::new(IconId::new(icon))
        .label(current)
        .tooltip(TooltipSpec::new(current))
        .popup(PopupKind::Menu)
        .popup_mark(PopupMark::Menu)
        .choice(current)
        .enabled(enabled)
        .id_salt(id_salt)
        .show(ui)
        .response
}

/// The 3D/2D, 3D-only and 2D-only layouts and the swap; the rows run the layout commands, which carry their shortcuts
fn layout_menu(app: &mut TextureCraftApp, ui: &mut Ui) {
    const LAYOUTS: [(ViewLayout, &str, &str, &str); 3] = [
        (ViewLayout::Split, "split_vertical", n_("3D/2D views"), "ui.layout.split"),
        (ViewLayout::Only3D, "sphere", n_("3D view only"), "ui.layout.3d"),
        (ViewLayout::Only2D, "square", n_("2D view only"), "ui.layout.2d"),
    ];

    let current = app.ui.layout;
    let (_, icon, label, _) = LAYOUTS.iter().copied().find(|(layout, ..)| *layout == current).unwrap_or(LAYOUTS[0]);
    let button = choice_button(ui, "view_layout", icon, tr(label), true);
    Menu::new(tr("View layout")).opened_by(&button, Trigger::Press).show(ui, |ui, _| {
        for (layout, icon, _, command) in LAYOUTS {
            MenuItem::command(command).icon(IconId::new(icon)).check(current == layout).id_salt(command).show(ui);
        }
        MenuItem::command("ui.layout.swap").icon(IconId::new("swap_horizontal")).id_salt("ui.layout.swap").show(ui);
    });
}

/// Perspective or orthographic projection, the same setting as the Display Settings checkbox
fn projection_menu(app: &mut TextureCraftApp, ui: &mut Ui, enabled: bool) {
    let projections = [(false, "perspective_crop", tr("Perspective")), (true, "cube", tr("Orthographic"))];
    let ortho = app.session.camera.ortho;
    let (_, icon, label) = projections.iter().copied().find(|(choice, ..)| *choice == ortho).unwrap_or(projections[0]);
    let button = choice_button(ui, "view_projection", icon, label, enabled);
    let mut chosen = None;
    Menu::new(tr("Projection")).opened_by(&button, Trigger::Press).show(ui, |ui, _| {
        for (choice, icon, label) in projections {
            if MenuItem::new(label).icon(IconId::new(icon)).check(ortho == choice).id_salt(icon).show(ui).ran {
                chosen = Some(choice);
            }
        }
    });

    // Picking the current projection changes nothing
    if let Some(choice) = chosen.filter(|choice| *choice != ortho) {
        app.run("camera.set", json!({"ortho": choice}));
    }
}

/// Constrained (horizon stays level) or free (trackball) camera rotation; the rows run the rotation commands
fn rotation_menu(app: &mut TextureCraftApp, ui: &mut Ui, enabled: bool) {
    const MODES: [(bool, &str, &str, &str); 2] = [
        (false, "arrows_horizontal", n_("Constrained rotation"), "camera.rotation.constrained"),
        (true, "refresh", n_("Free rotation"), "camera.rotation.free"),
    ];

    let free = app.session.camera.free;
    let (_, icon, label, _) = MODES.iter().copied().find(|(choice, ..)| *choice == free).unwrap_or(MODES[0]);
    let button = choice_button(ui, "view_rotation", icon, tr(label), enabled);
    Menu::new(tr("Camera rotation")).opened_by(&button, Trigger::Press).show(ui, |ui, _| {
        for (choice, icon, _, command) in MODES {
            MenuItem::command(command).icon(IconId::new(icon)).check(free == choice).id_salt(command).show(ui);
        }
    });
}

/// A percent slider of the top bar over `range`: the value a drag, a step or typing proposed this pass
fn percent_field(ui: &mut Ui, label: &'static str, value: f32, range: RangeInclusive<f32>) -> Option<f32> {
    bar_field(ui, label, value, range, "%")
}

/// A slider and number on one line, as the top bar shows its settings, in `unit`
fn bar_field(ui: &mut Ui, label: &'static str, value: f32, range: RangeInclusive<f32>, unit: &'static str) -> Option<f32> {
    let range = f64::from(*range.start())..=f64::from(*range.end());
    let edit = SliderField::new(label, Bind::given(f64::from(value)), range).layout(SliderFieldLayout::Inline).short(true).unit(unit).show(ui);
    // The engine keeps brush settings in f32
    edit.value().map(|value| *value as f32)
}

/// The selected tool's icon and its settings; every edit runs a tool command
pub(crate) fn tool_controls(app: &mut TextureCraftApp, ui: &mut Ui) {
    use texturecraft_engine::brush_ranges::{
        DEFAULT_LAZY_DISTANCE_PX, FRACTION_PERCENT, LAZY_DISTANCE_PX, MAX_BRUSH_SIZE, PERCENT, SIZE_PERCENT, SPACING_PERCENT,
    };

    let tool = app.session.tool.tool;
    // A labelled icon shows its label as its tooltip
    Icon::new(IconSpec::svg(tool_icon(tool))).label(tr(tool.label())).show(ui);

    match tool {
        Tool::Paint | Tool::Eraser | Tool::Projection | Tool::Smudge | Tool::Clone | Tool::Path => {
            let brush = app.session.tool.brush.clone();
            if let Some(size) = percent_field(ui, tr("Size"), brush.size / MAX_BRUSH_SIZE * PERCENT, SIZE_PERCENT) {
                app.run("tool.brush", json!({"size": size}));
            }
            if let Some(flow) = percent_field(ui, tr("Flow"), brush.flow * PERCENT, FRACTION_PERCENT) {
                app.run("tool.brush", json!({"flow": flow}));
            }
            if let Some(opacity) = percent_field(ui, tr("Stroke opacity"), brush.opacity * PERCENT, FRACTION_PERCENT) {
                app.run("tool.brush", json!({"opacity": opacity}));
            }
            if let Some(spacing) = percent_field(ui, tr("Spacing"), brush.spacing * PERCENT, SPACING_PERCENT) {
                app.run("tool.brush", json!({"spacing": spacing}));
            }

            Divider::vertical().show(ui);
            let lazy_on = brush.lazy > 0.0;
            let lazy = ToggleButton::new(tr("Lazy mouse"), Bind::given(lazy_on)).icon(IconId::new("scribble")).icon_only().show(ui);
            if let Some(on) = lazy.edit.value().copied() {
                app.run("tool.brush", json!({"lazy": if on { DEFAULT_LAZY_DISTANCE_PX } else { 0.0 }}));
            }
            if lazy_on && let Some(distance) = bar_field(ui, tr("Distance"), brush.lazy, LAZY_DISTANCE_PX, "px") {
                app.run("tool.brush", json!({"lazy": distance}));
            }

            if crate::symmetry::applies_to(tool) {
                Divider::vertical().show(ui);
                crate::symmetry::toolbar_controls(app, ui);
            }

            if tool == Tool::Smudge {
                Divider::vertical().show(ui);
                let strength = app.session.tool.smudge_strength * PERCENT;
                if let Some(strength) = percent_field(ui, tr("Strength"), strength, FRACTION_PERCENT) {
                    app.run("tool.brush", json!({"smudgeStrength": strength}));
                }
            }

            if tool == Tool::Clone && app.session.tool.clone_source.is_none() {
                Divider::vertical().show(ui);
                Text::new(tr("Hold V and click the mesh to set the clone source")).shade(Shade::Muted).show(ui);
            }

            if tool == Tool::Path {
                Divider::vertical().show(ui);
                path_controls(app, ui);
            }
        }
        Tool::PolygonFill => {
            fill_modes(app, ui);
            Divider::vertical().show(ui);
            crate::symmetry::toolbar_controls(app, ui);
        }
        Tool::ColorPicker => {
            Text::new(tr("Click the mesh to pick its material into the brush")).shade(Shade::Muted).show(ui);
        }
        Tool::GeometryMask => {
            Text::new(tr("Click a mesh part to show or hide the selected layer on it.")).shade(Shade::Muted).show(ui);
        }
    }
}

/// Polygon fill's fill modes (top bar and properties): one row of icon segments that runs `tool.fillMode`
pub(crate) fn fill_modes(app: &mut TextureCraftApp, ui: &mut Ui) {
    // Each mode with its icon, its name and its `tool.fillMode` parameter
    const MODES: [(FillMode, &str, &str, &str); 4] = [
        (FillMode::Triangle, "triangle", n_("Triangle fill"), "triangle"),
        (FillMode::Polygon, "parallelogram", n_("Polygon fill"), "polygon"),
        (FillMode::Mesh, "cube", n_("Mesh fill"), "mesh"),
        (FillMode::UvIsland, "checkerboard", n_("UV island fill"), "uvIsland"),
    ];

    let entries = MODES.map(|(mode, icon, label, _)| Entry::new(mode, tr(label)).icon(IconId::new(icon)));
    let picked = Segmented::new(tr("Fill mode"), Bind::given(app.session.tool.fill_mode), &entries).show(ui);
    let parameter = picked.value().and_then(|picked| MODES.iter().find(|(mode, ..)| mode == picked)).map(|(.., parameter)| *parameter);
    if let Some(parameter) = parameter {
        app.run("tool.fillMode", json!({"mode": parameter}));
    }
}

/// Path tool options and actions (top bar and properties)
pub(crate) fn path_controls(app: &mut TextureCraftApp, ui: &mut Ui) {
    let path = &app.session.tool.path;
    let (closed, fill) = (path.closed, path.fill);
    let selected = path.selected.is_some_and(|i| i < path.points.len());
    let has_points = !path.points.is_empty();
    let corner = path.selected.is_some_and(|i| path.is_corner(i));

    let closed_edit = ToggleButton::new(tr("Closed path"), Bind::given(closed)).icon(IconId::new("pentagon")).icon_only().show(ui);
    if let Some(on) = closed_edit.edit.value().copied() {
        app.run("tool.path", json!({"closed": on}));
    }

    let fill_name = if closed { tr("Fill the closed path (lasso)") } else { tr("Fill the path (close it first)") };
    let fill_edit = ToggleButton::new(fill_name, Bind::given(fill)).icon(IconId::new("paint_bucket")).icon_only().show(ui);
    if let Some(on) = fill_edit.edit.value().copied() {
        app.run("tool.path", json!({"fill": on}));
    }

    let corner_edit =
        ToggleButton::new(tr("Corner point (Shift+click places one)"), Bind::given(corner)).icon(IconId::new("angle")).icon_only().enabled(selected).show(ui);
    if corner_edit.edit.value().is_some() {
        // The command repaints an edited path and is one undo step
        app.run("path.corner", json!({}));
    }

    if IconButton::new(IconId::new("backspace")).label(tr("Remove point")).enabled(selected).show(ui).clicked() {
        app.run("path.removePoint", json!({}));
    }

    if IconButton::new(IconId::new("check")).label(tr("Apply")).enabled(has_points).show(ui).clicked() {
        app.run("tool.path", json!({"commit": true}));
    }
}

/// Shelf order of the tools; their shortcut keys follow `Tool::ALL`
const SHELF_TOOLS: [Tool; 9] =
    [Tool::Paint, Tool::Eraser, Tool::Path, Tool::Projection, Tool::PolygonFill, Tool::Smudge, Tool::Clone, Tool::ColorPicker, Tool::GeometryMask];

/// The tools Baking keeps on its shelf, greyed
const BAKING_SHELF_TOOLS: [Tool; 3] = [Tool::Paint, Tool::Eraser, Tool::PolygonFill];

/// The most cells the shelf's rail lays out, in either mode with tools: the dock caps the shelf's columns by it
pub(crate) fn shelf_cells() -> usize {
    SHELF_TOOLS.len().max(BAKING_SHELF_TOOLS.len())
}

/// A shelf tool as the rail names it
#[derive(Clone, Copy, Debug, PartialEq, Eq, PlainData)]
pub(crate) struct RailTool(#[plain_data(assume = "a fieldless engine enum owns no data")] pub Tool);

// The engine's `Tool` has no `Hash`; its stable id names it
impl std::hash::Hash for RailTool {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.id().hash(state);
    }
}

impl MemoProps for RailTool {
    fn key(&self, key: &mut craft::ui::contract::MemoKey) {
        key.feed_hash(self.0.id());
    }
}

/// The shelf's slots and the tool each showed last, kept with the app so the rail keys its views by revision
pub(crate) struct ShelfRail {
    slots: Tracked<Vec<ToolSlot<RailTool>>>,
    last_used: Tracked<LastUsed<RailTool>>,
    /// The mode and tool setting the slots were built for
    built_for: Option<(Mode, bool)>,
}

impl Default for ShelfRail {
    fn default() -> Self {
        ShelfRail { slots: Tracked::new(Vec::new()), last_used: Tracked::default(), built_for: None }
    }
}

impl ShelfRail {
    /// Rebuilds the slots when the mode or the toolbar's tool setting changed since they were built
    fn follow(&mut self, mode: Mode, tools_shown: bool) {
        if self.built_for == Some((mode, tools_shown)) {
            return;
        }

        self.built_for = Some((mode, tools_shown));
        let slots = shelf_slots(shelf_tools(mode, tools_shown));
        self.slots.edit(|kept| *kept = slots);
    }
}

/// The tools the shelf shows: none with the toolbar's tools hidden or in Rendering, which has nothing to paint
fn shelf_tools(mode: Mode, tools_shown: bool) -> &'static [Tool] {
    if !tools_shown {
        return &[];
    }

    match mode {
        Mode::Painting => &SHELF_TOOLS,
        Mode::Baking => &BAKING_SHELF_TOOLS,
        Mode::Rendering => &[],
    }
}

/// One slot per tool, keyed by the tool's place in `Tool::ALL` so a tool keeps its slot across modes; the last ends the
/// group, which sets the footer apart
fn shelf_slots(tools: &[Tool]) -> Vec<ToolSlot<RailTool>> {
    tools
        .iter()
        .enumerate()
        .map(|(at, &tool)| {
            let id: SlotId = Tool::ALL.iter().position(|each| *each == tool).and_then(|place| SlotId::try_from(place).ok()).unwrap_or_default();
            let entry = vec![RailEntry::new(RailTool(tool), CommandRef::new(format!("tool.{}", tool.id()))).icon(IconSpec::svg(tool_icon(tool)))];
            if at + 1 == tools.len() { ToolSlot::ending_group(id, entry) } else { ToolSlot::new(id, entry) }
        })
        .collect()
}

/// The tool the shelf shows as current. In Baking, Paint stands for the cage or skew brush while one of them is being
/// painted; otherwise it is the equipped tool, whose `tool.*` command state greys it where it cannot act
fn shelf_current(app: &TextureCraftApp) -> Tool {
    if app.ui.mode == Mode::Baking && app.ui.bake_paint_brush.on { Tool::Paint } else { app.session.tool.tool }
}

/// The tool shelf, the body of the Tools dock panel: the tools' rail with Snooze Autosave and the Resources Updater
/// below them. A tool's slot runs its `tool.*` command, which is enabled only where the tool can act
pub(crate) fn tool_shelf(app: &mut TextureCraftApp, ui: &mut Ui) {
    app.shelf_rail.follow(app.ui.mode, app.ui.toolbar_tools);

    let current = RailTool(shelf_current(app));
    let project_open = app.session.project_open;
    let updater_open = app.ui.windows.resources_updater.is_some();
    let mut updater_clicked = false;

    let footer = |ui: &mut Ui, footer: RailFooter| {
        let mut buttons = |ui: &mut Ui| {
            IconButton::new(IconId::new("hourglass"))
                .label(tr("Snooze Autosave"))
                .tooltip(TooltipSpec::new(tr("Snooze Autosave")).disabled_text(tr(NOT_AVAILABLE)))
                .enabled(false)
                .show(ui);
            updater_clicked |= resources_updater_button(ui, project_open, updater_open);
        };
        // With more than one column the footer's buttons sit side by side
        if footer.columns > 1 {
            Row::new().show(ui, |ui, _| buttons(ui));
        } else {
            buttons(ui);
        }
    };
    // Named apart from the top bar, which is the tools' options
    let shown = ToolRail::new(tr("Tool shelf"), &app.shelf_rail.slots, &current, &app.shelf_rail.last_used).show_rail(ui, footer);

    if let Some(last_used) = shown.last_used {
        app.shelf_rail.last_used.edit(|kept| *kept = last_used);
    }

    #[cfg(not(target_arch = "wasm32"))]
    if updater_clicked {
        crate::resources_updater::toggle(app);
    }
}

/// The shelf's Resources Updater button: opens or closes its window while a project is open. Whether it was clicked
#[cfg(not(target_arch = "wasm32"))]
fn resources_updater_button(ui: &mut Ui, project_open: bool, open: bool) -> bool {
    let label = tr("Resources Updater");
    IconButton::new(IconId::new("refresh"))
        .label(label)
        .tooltip(TooltipSpec::new(label).disabled_text(tr("Open a project to check its resources")))
        .selected(open)
        .enabled(project_open)
        .show(ui)
        .clicked()
}

/// The browser reads no files from disk, so there is nothing to update: the button stays greyed and never reports a
/// click
#[cfg(target_arch = "wasm32")]
fn resources_updater_button(ui: &mut Ui, _: bool, _: bool) -> bool {
    let label = tr("Resources Updater");
    IconButton::new(IconId::new("refresh")).label(label).tooltip(TooltipSpec::new(label).disabled_text(tr(NOT_AVAILABLE))).enabled(false).show(ui);
    false
}

/// The status bar, the shell's status slot: the compositor mode with its reason, the running task's progress or the
/// last log line, and the version with the GPU at the end
pub(crate) fn status_bar(ui: &mut Ui, _: &mut BodyCx<'_>, app: &mut TextureCraftApp) {
    let gpu = app.gpu.as_ref().map_or_else(|| tr("no GPU").to_owned(), |gpu| gpu.adapter.clone());
    let version = trf("Version: {version} ({gpu})", &[("version", &texturecraft_engine::VERSION), ("gpu", &gpu)]);
    let mut cancel_bake = false;

    Bar::new(tr("Status"), BarKind::Status)
        .trailing(move |ui: &mut Ui, _: &mut BodyCx<'_>| {
            Text::new(version.clone()).shade(Shade::Faint).show(ui);
        })
        .show(ui, |ui, _| {
            if app.session.project_open {
                let (label, reason) = app.gpu.as_ref().map_or((n_("Layers: CPU"), n_("The GPU renderer is unavailable.")), |gpu| gpu.compositor_status());
                StatusMessage::new(tr(label).to_owned()).tooltip(tr(reason).to_owned()).show(ui);
            }

            #[cfg(not(target_arch = "wasm32"))]
            if let Some(progress) = app.save_progress() {
                StatusProgress::new(tr("Saving project"), Some(progress)).show(ui);
            }

            if let Some(progress) = app.bake_progress() {
                cancel_bake |= StatusProgress::new(tr("Baking"), Some(progress)).cancel(tr("Cancel")).show(ui).cancelled;
            } else if let Some(job) = &app.resize {
                StatusProgress::new(tr("Resizing textures"), Some(job.progress.fraction())).show(ui);
            } else if app.gpu.as_ref().is_some_and(|gpu| gpu.cpu_padding_pending()) {
                StatusProgress::new(tr("CPU preparing UV padding"), None).show(ui);
            } else if let Some(progress) = app.gpu.as_ref().and_then(|gpu| gpu.composite_progress(&app.session)) {
                StatusProgress::new(tr("CPU compositing"), Some(progress)).show(ui);
                // The CPU compositor reports progress without waking the window
                ui.ctx().request_repaint();
            } else if app.gpu.as_ref().is_some_and(|gpu| gpu.gpu_composite_pending()) {
                StatusProgress::new(tr("GPU compositing"), None).show(ui);
            } else if let Some(entry) = app.session.log.last() {
                StatusMessage::new(entry.message.clone()).show(ui);
            }
        });

<<<<<<< HEAD
    if cancel_bake {
        app.cancel_bake();
    }
=======
pub fn status_bar(app: &mut TextureCraftApp, ui: &mut egui::Ui) {
    const PROGRESS_WIDTH_PT: f32 = 160.0;
    const PROGRESS_HEIGHT_PT: f32 = 10.0;
    const PROGRESS_TEXT_SIZE_PT: f32 = 10.0;

    let tk = Tokens::get(ui.ctx());
    egui::Panel::bottom("status_bar")
        .exact_size(22.0)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(tk.chrome).inner_margin(egui::Margin::symmetric(10, 0)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                if app.session.project_open {
                    let (label, reason) = app.gpu.as_ref().map_or((n_("Layers: CPU"), n_("The GPU renderer is unavailable.")), |gpu| gpu.compositor_status());
                    let reason = tr(reason);
                    let status = ui.label(RichText::new(tr(label)).size(11.0)).on_hover_text(reason);
                    ui.ctx().accesskit_node_builder(status.id, |node| {
                        node.set_live(egui::accesskit::Live::Polite);
                        node.set_description(reason);
                    });
                    ui.separator();
                }
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(progress) = app.save_progress() {
                    ui.add(
                        egui::ProgressBar::new(progress)
                            .desired_width(PROGRESS_WIDTH_PT)
                            .desired_height(PROGRESS_HEIGHT_PT)
                            .text(RichText::new(tr("Saving project")).size(PROGRESS_TEXT_SIZE_PT)),
                    );
                    ui.separator();
                }
                if let Some(progress) = app.bake_progress() {
                    ui.add(
                        egui::ProgressBar::new(progress)
                            .desired_width(PROGRESS_WIDTH_PT)
                            .desired_height(PROGRESS_HEIGHT_PT)
                            .text(RichText::new(tr("Baking")).size(PROGRESS_TEXT_SIZE_PT)),
                    );
                    if ui.small_button(tr("Cancel")).clicked() {
                        app.cancel_bake();
                    }
                } else if let Some(job) = &app.resize {
                    let bar = egui::ProgressBar::new(job.progress.fraction()).desired_width(PROGRESS_WIDTH_PT).desired_height(PROGRESS_HEIGHT_PT);
                    ui.add(bar.animate(true).text(RichText::new(tr("Resizing textures")).size(PROGRESS_TEXT_SIZE_PT)));
                } else if app.gpu.as_ref().is_some_and(|gpu| gpu.cpu_padding_pending()) {
                    ui.add(egui::Spinner::new().size(10.0));
                    ui.label(RichText::new(tr("CPU preparing UV padding")).size(11.0));
                } else if let Some(progress) = app.gpu.as_ref().and_then(|g| g.composite_progress(&app.session)) {
                    ui.add(
                        egui::ProgressBar::new(progress)
                            .desired_width(PROGRESS_WIDTH_PT)
                            .desired_height(PROGRESS_HEIGHT_PT)
                            .text(RichText::new(tr("CPU compositing")).size(PROGRESS_TEXT_SIZE_PT)),
                    );
                    ui.ctx().request_repaint();
                } else if app.gpu.as_ref().is_some_and(|gpu| gpu.gpu_composite_pending()) {
                    ui.add(egui::Spinner::new().size(10.0));
                    ui.label(RichText::new(tr("GPU compositing")).size(11.0));
                } else if let Some(msg) = app.session.log.last() {
                    ui.label(RichText::new(&msg.message).size(11.0).color(tk.text_dim));
                }

                let id = ui.make_persistent_id("cache_status");
                let layout = egui::Layout::right_to_left(egui::Align::Center);
                ui.scope_builder(egui::UiBuilder::new().scope_id(id).layout(layout), |ui| {
                    cache_status::show(app, ui, tk);
                });
            });
        });
>>>>>>> 1820b24b0a7bc239537ad5d8c0b934cca24c9691
}
