//! The Texture Set Settings panel: general properties, the set's channels and their mixing, and its mesh maps

use std::cell::RefCell;

use craft::behavior::{EditEvent, IconId, Mixed, keyed};
use craft::ui::buttons::{Button, IconButton, ToggleButton};
use craft::ui::choice::Checkbox;
use craft::ui::contract::{
    Bind, Entry, FieldLayout, LabelScheme, MemoProps, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, Sizing, TooltipSpec, Trigger,
};
use craft::ui::display::Text;
use craft::ui::form::{Field, FieldDecimals, FieldGroup, SliderField, SliderFieldLayout};
use craft::ui::layout_components::Row;
use craft::ui::list::{List, ListRow};
use craft::ui::menu::Menu;
use craft::ui::patterns::presets::PickerField;
use craft::ui::pickers::Select;
use craft::ui::primitives::{ContentPainterCx, FacePaint, PaintShape, StrokeWidth};
use craft::ui::sections::{DropAction, Panel, Section};
use craft::ui::style::{DataChannel, DataColor};
use craft::ui::text::TextField;
use egui::{Color32, CornerRadius, Rect, Ui};
use serde_json::{Value, json};
use texturecraft_engine::core::{
    AoMixing, BakedMap, Channel, ChannelFormat, HeightToNormalMethod, MAX_RESOLUTION, MIN_RESOLUTION, NormalFormat, NormalMixing, TextureSet, UvPaddingMode,
};

use crate::TextureCraftApp;
use crate::edit_merge::merged;
use crate::i18n::{baked_map_label, tr, trf};
use crate::picker_group::PickerGroup;
use crate::picker_tab::PickerTab;
use crate::resource_picker;
use crate::resource_picker_item::ResourcePickerItem;
use crate::shader_settings::INSTANCE_NAME;
use crate::shelf::{Asset, ShelfDrag};
use crate::shelf_drop::{AssetZone, slot_takes};

/// Height to normal strength's slider range
const HEIGHT_STRENGTH_RANGE: std::ops::RangeInclusive<f32> = 0.0..=10.0;

/// What a pass of the panel asks of the app, run once after the panel has shown: a body may run twice in a pass
enum Edit {
    /// An engine command with its arguments
    Run(&'static str, Value),
    /// Resize the set to a width and height, through the resize worker
    Resize(u32, u32),
    /// Open the Channels dialog on the set
    Channels,
    /// A menu command by id
    Invoke(&'static str),
}

/// What a mesh map slot's picker lists: the Import tile, an image of the project, or the baked map itself, which no
/// tile stands for, so the slot's face draws it with the map's data colour
#[derive(Clone, Debug, PartialEq, Eq, Hash, MemoProps)]
enum MapSource {
    Import,
    Image(String),
    Baked,
}

/// The panel's body for the session's current texture set
pub(crate) fn show(app: &mut TextureCraftApp, ui: &mut Ui) {
    let ts = app.session.ts();
    let Some(set) = app.session.doc.project.texture_sets.get(ts).cloned() else { return };
    let tile = app.ui.texture_sets.tile_of((app.session.project_id, app.session.mesh_id), ts, &set);
    let sizes: Vec<Entry<u32>> = resolutions().into_iter().map(|size| Entry::new(size, size.to_string())).collect();
    let ctx = ui.ctx().clone();
    let edits = {
        let app: &TextureCraftApp = app;
        Panel::new(tr("Texture Set Settings"))
            .id_salt(("texture_set_settings", ts))
            .show(ui, |ui, _| {
                let mut edits = Section::fixed(tr("General Properties").to_uppercase())
                    .show(ui, |ui, _| {
                        FieldGroup::new(tr("General Properties")).labels(LabelScheme::Inspector).show(ui, |ui, _| general(ui, ts, &set, tile, &sizes)).inner
                    })
                    .inner
                    .flatten()
                    .unwrap_or_default();
                edits.extend(
                    Section::fixed(tr("Channels").to_uppercase())
                        .show(ui, |ui, _| FieldGroup::new(tr("Channels")).labels(LabelScheme::Inspector).show(ui, |ui, _| channels(ui, app, ts, &set)).inner)
                        .inner
                        .flatten()
                        .unwrap_or_default(),
                );
                edits.extend(Section::fixed(tr("Mesh Maps").to_uppercase()).show(ui, |ui, _| mesh_maps(ui, app, ts, &set)).inner.unwrap_or_default());
                edits
            })
            .inner
            .unwrap_or_default()
    };
    for edit in edits {
        match edit {
            Edit::Run(command, params) => {
                app.run(command, params);
            }
            Edit::Resize(width, height) => app.start_resize_to(ts, width, height),
            Edit::Channels => crate::channel_manager::open(app, &ctx, ts),
            Edit::Invoke(command) => crate::menus::invoke(app, &ctx, command),
        }
    }
}

/// Name, description, size (of the UV tile picked in the list, else of the set), UV tiles and shader
fn general(ui: &mut Ui, ts: usize, set: &TextureSet, tile: Option<u32>, sizes: &[Entry<u32>]) -> Vec<Edit> {
    let mut edits = Vec::new();
    Field::new(tr("Name")).value(set.name.clone()).layout(FieldLayout::Beside).show(ui, |ui, _| {
        Text::new(set.name.clone()).show(ui);
    });

    // A typing run is one gesture: its first event opens the undo step and the rest merge into it
    let description = Field::new(tr("Description"))
        .layout(FieldLayout::Above)
        .show(ui, |ui, _| {
            let typed =
                TextField::new(tr("Description"), Bind::given(set.description.clone())).sizing(Sizing::FillWidth).edit_target(("tss_description", ts)).show(ui);
            typed.events.into_iter().collect::<Vec<EditEvent<String>>>()
        })
        .inner
        .unwrap_or_default();
    for (description, merge) in merged(ui.ctx(), &description) {
        edits.push(Edit::Run("textureSet.settings", json!({"ts": ts, "description": description, "merge": merge})));
    }

    if let Some(udim) = tile {
        let label = trf("Size of UV tile {udim}", &[("udim", &udim)]);
        let picked = Field::new(label.clone())
            .layout(FieldLayout::Above)
            .show(ui, |ui, _| Select::new(label.clone(), Bind::given(set.tile_resolution(udim)), sizes).sizing(Sizing::FillWidth).show(ui).value().copied())
            .inner
            .flatten();
        if let Some(size) = picked {
            edits.push(Edit::Run("textureSet.tile.resolution", json!({"ts": ts, "tile": udim, "resolution": size})));
        }
    } else {
        edits.extend(size_pair(ui, ts, set, sizes));
    }

    let tiled = !set.uv_tiles.is_empty();
    if let Some(enabled) = Checkbox::new(Bind::given(tiled)).label(tr("UV tiles (UDIM)")).show(ui).value().copied() {
        edits.push(Edit::Run("textureSet.uvTiles", json!({"ts": ts, "enabled": enabled})));
    }

    // The project has one shader: the list holds it
    let shaders = [Entry::new(0_u8, tr(INSTANCE_NAME))];
    let _ = select_row(ui, tr("Shader Instance"), 0, &shaders);
    edits
}

/// The set's width and height with Lock Size between them: while locked a width pick sets the height too, and the
/// height list takes no picks
fn size_pair(ui: &mut Ui, ts: usize, set: &TextureSet, sizes: &[Entry<u32>]) -> Option<Edit> {
    let square = set.resolution == set.height();
    Field::new(tr("Size"))
        .layout(FieldLayout::Above)
        .show(ui, |ui, _| {
            Row::new()
                .fill_width()
                .show(ui, |ui, _| {
                    let width = Select::new(tr("Width"), Bind::given(set.resolution), sizes).sizing(Sizing::FillWidth).show(ui).value().copied();

                    // The lock is the toggle's own kept value, one per set, starting locked on a square set
                    let lock = ToggleButton::new(tr("Lock Size"), Bind::kept().reset(square))
                        .icon(IconId::new("unlink"))
                        .on_icon(IconId::new("link"))
                        .icon_only()
                        .id_salt(("tss_size_lock", ts))
                        .show(ui);
                    let locked = match lock.edit.shown.as_ref() {
                        Some(Mixed::Same(on)) => **on,
                        _ => square,
                    };

                    let height =
                        Select::new(tr("Height"), Bind::given(set.height()), sizes).sizing(Sizing::FillWidth).enabled(!locked).show(ui).value().copied();
                    match (width, height) {
                        (Some(width), _) => Some(Edit::Resize(width, if locked { width } else { set.height() })),
                        (None, Some(height)) => Some(Edit::Resize(set.resolution, height)),
                        (None, None) => None,
                    }
                })
                .inner
                .flatten()
        })
        .inner
        .flatten()
}

/// Keep the whole caption beside the slider and numeric input when the three controls fit.
fn height_strength_edit(ui: &mut Ui, ts: usize, strength: f32) -> Vec<EditEvent<f64>> {
    use craft::behavior::{Flow, Proposal};
    use craft::ui::runtime::env::Env;
    use craft::ui::style::TypeRole;
    use craft::ui::value_drag::Slider;
    use egui::{Sense, vec2};

    let label = tr("Height to normal strength");
    let value = f64::from(strength);
    let range = f64::from(*HEIGHT_STRENGTH_RANGE.start())..=f64::from(*HEIGHT_STRENGTH_RANGE.end());
    let make_slider = || {
        SliderField::new(label, Bind::given(value), range.clone())
            .layout(SliderFieldLayout::Inline)
            .field_decimals(FieldDecimals::Fixed(2))
            .edit_target(("tss_height_strength", ts))
    };
    let mut slider = make_slider();

    let mut caption = Text::new(label).role(TypeRole::Label);
    let caption_size = caption.measure_in(ui, Proposal::Ideal);
    let control_size = slider.measure_in(ui, Proposal::Ideal);
    let track_size = Slider::new(Bind::given(value), range.clone()).measure_in(ui, Proposal::Ideal);
    let width = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let control_width = width - caption_size.x - gap;

    // The pinned SliderField measures its ideal track even when asked for its minimum.
    // Keep its measured number field and gap, and allow its track to shrink to a usable size.
    let minimum_track = track_size.y.max(32.0);
    let minimum_control = control_size.x - track_size.x + minimum_track;
    if !(minimum_control..control_size.x).contains(&control_width) {
        return Field::new(label)
            .layout(FieldLayout::Beside)
            .show(ui, |ui, _| make_slider().show(ui).edit.events.into_iter().collect())
            .inner
            .unwrap_or_default();
    }

    let height = caption_size.y.max(control_size.y);
    let (row, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let direction = Env::of(ui).direction;
    let (caption_column, rest) = Flow::new(row, direction.is_rtl()).take_start(caption_size.x);
    let (_, controls) = rest.take_start(gap);
    let caption_rect = Rect::from_center_size(caption_column.center(), caption_size);
    let control_rect = Rect::from_center_size(controls.rect().center(), vec2(control_width, control_size.y));
    caption.show_at(ui, caption_rect);
    slider.show_at(ui, control_rect).edit.events.into_iter().collect()
}

/// Add or remove channels, a row per channel (name, format and its menu, remove), then how they mix
fn channels(ui: &mut Ui, app: &TextureCraftApp, ts: usize, set: &TextureSet) -> Vec<Edit> {
    let mut edits = Vec::new();
    if Button::new(tr("Add or remove channels")).icon(IconId::new("list_plus")).sizing(Sizing::FillWidth).show(ui).clicks > 0 {
        edits.push(Edit::Channels);
    }
    edits.extend(channel_list(ui, ts, set));

    let mixing = NormalMixing::ALL.map(|mixing| Entry::new(mixing, tr(if mixing == NormalMixing::Combine { "Combine" } else { "Replace" })));
    if let Some(picked) = select_row(ui, tr("Normal mixing"), set.normal_mixing, &mixing) {
        edits.push(Edit::Run("textureSet.settings", json!({"ts": ts, "normalMixing": picked.id()})));
    }
    let methods =
        HeightToNormalMethod::ALL.map(|method| Entry::new(method, tr(if method == HeightToNormalMethod::Sharp { "Sharp" } else { "Smooth (Sobel)" })));
    if let Some(picked) = select_row(ui, tr("Height to normal method"), set.height_to_normal, &methods) {
        edits.push(Edit::Run("textureSet.settings", json!({"ts": ts, "heightToNormal": picked.id()})));
    }

    // A drag is one gesture: its first change opens the undo step and the rest merge into it
    let strength = height_strength_edit(ui, ts, set.height_strength);
    for (strength, merge) in merged(ui.ctx(), &strength) {
        edits.push(Edit::Run("textureSet.settings", json!({"ts": ts, "heightStrength": strength as f32, "merge": merge})));
    }

    // Occlusion mixes a baked or set ambient occlusion map in: disabled until the set has one
    let has_occlusion = has_map(app, ts, BakedMap::AmbientOcclusion);
    let occlusion = AoMixing::ALL.map(|mixing| Entry::new(mixing, tr(if mixing == AoMixing::Multiply { "Multiply" } else { "None" })));
    let label = tr("Ambient occlusion mixing");
    let picked = Field::new(label)
        .layout(FieldLayout::Above)
        .show(ui, |ui, _| {
            let select = Select::new(label, Bind::given(set.ao_mixing), &occlusion).sizing(Sizing::FillWidth);
            let select = if has_occlusion {
                select
            } else {
                let reason = tr("Needs an Ambient occlusion mesh map");
                select.enabled(false).tooltip(TooltipSpec::new(reason).disabled_text(reason))
            };
            select.show(ui).value().copied()
        })
        .inner
        .flatten();
    if let Some(picked) = picked {
        edits.push(Edit::Run("textureSet.settings", json!({"ts": ts, "aoMixing": picked.id()})));
    }

    let paddings =
        UvPaddingMode::ALL.map(|mode| Entry::new(mode, tr(if mode == UvPaddingMode::Space3d { "Across Seams (3D)" } else { "From Island Edges (2D)" })));
    if let Some(picked) = select_row(ui, tr("UV padding"), set.uv_padding, &paddings) {
        edits.push(Edit::Run("textureSet.settings", json!({"ts": ts, "uvPadding": picked.id()})));
    }

    // For the whole project, shown here beside the other normal settings
    let formats = [Entry::new(NormalFormat::OpenGl, "OpenGL"), Entry::new(NormalFormat::DirectX, "DirectX")];
    if let Some(picked) = select_row(ui, tr("Normal map format"), app.session.doc.project.normal_format, &formats) {
        let id = if picked == NormalFormat::DirectX { "directX" } else { "openGl" };
        edits.push(Edit::Run("textureSet.settings", json!({"ts": ts, "normalFormat": id})));
    }
    edits
}

/// The set's channels, a row each with its format's menu and a remove button; returns the picks and removals as edits
fn channel_list(ui: &mut Ui, ts: usize, set: &TextureSet) -> Vec<Edit> {
    let rows: Vec<(usize, Channel, ChannelFormat)> = set.formats().into_iter().enumerate().map(|(at, (channel, format))| (at, channel, format)).collect();
    let gears: RefCell<Vec<(Channel, ChannelFormat, egui::Response)>> = RefCell::new(Vec::new());
    let removed: RefCell<Vec<Channel>> = RefCell::new(Vec::new());
    let source = keyed(&rows[..], |row: &(usize, Channel, ChannelFormat)| row.0);
    // The row's trailing closures outlive this item call: each owns its copies and a borrow of the collectors
    let (gear_sink, removal_sink) = (&gears, &removed);
    // Every channel row shows in the panel's own scroll
    List::new(tr("Channel formats")).select(SelectMode::None).natural_height(true).show_items(ui, &source, &mut |key: &usize, _| {
        let (_, channel, format) = rows[*key];
        let name = tr(channel.label());
        let gear = IconButton::new(IconId::new("settings")).label(trf("{channel} format", &[("channel", &name)]));
        let remove = IconButton::new(IconId::new("close")).label(trf("Remove {channel}", &[("channel", &name)]));
        let mut row = ListRow::new(name).strong(true).layer(true);
        if channel == Channel::BaseColor {
            // Base color cannot be removed: its row keeps the remove button's room, so its format lines up with the others'
            row = row.trailing_space(remove);
        } else {
            row = row.trailing_field(remove, move |out| {
                if out.clicks > 0 {
                    removal_sink.borrow_mut().push(channel);
                }
            });
        }
        // Trailing items are arranged from outermost to innermost, leaving the format text before the gear.
        row.trailing_field(gear, move |out| {
            gear_sink.borrow_mut().push((channel, format, out.response.clone()));
        })
        .trailing(format.label())
    });

    let mut edits = Vec::new();
    for (channel, format, gear) in gears.into_inner() {
        let name = tr(channel.label());
        let entries: Vec<Entry<ChannelFormat>> =
            ChannelFormat::ALL.into_iter().map(|option| Entry::new(option, option.label()).checked(option == format)).collect();
        let menu = Menu::new(trf("{channel} formats", &[("channel", &name)])).values().opened_by(&gear, Trigger::Click);
        let picked = crate::menu_look::small_menus(ui, |ui| menu.pick(ui, &entries).picked).filter(|picked| *picked != format);
        if let Some(picked) = picked {
            edits.push(Edit::Run("textureSet.channel.format", json!({"ts": ts, "channel": channel.id(), "format": picked.label()})));
        }
    }
    for channel in removed.into_inner() {
        edits.push(Edit::Run("textureSet.channel.remove", json!({"ts": ts, "channel": channel.id()})));
    }
    edits
}

/// The Bake Mesh Maps button, then a slot per map: a click lists the project's images and Import, clear empties a
/// baked map, and a shelf image dropped on the slot becomes the map
fn mesh_maps(ui: &mut Ui, app: &TextureCraftApp, ts: usize, set: &TextureSet) -> Vec<Edit> {
    let mut edits = Vec::new();
    if Button::new(tr("Bake Mesh Maps")).icon(IconId::new("atom")).sizing(Sizing::FillWidth).show(ui).clicks > 0 {
        edits.push(Edit::Invoke("ui.mode.bake"));
    }
    let tabs = [PickerTab {
        icon: IconId::new("layout_grid"),
        name: tr("Resources"),
        groups: vec![PickerGroup {
            header: Some(tr("Textures")),
            items: ResourcePickerItem::textures(&app.session, MapSource::Import, |name| MapSource::Image(name.to_owned())),
        }],
    }];
    for (index, map) in BakedMap::ALL.into_iter().enumerate() {
        let present = has_map(app, ts, map);
        let label = tr(baked_map_label(map));
        let detail = if present { format!("{}_{}", set.name, map.id()) } else { trf("Select {map} map", &[("map", &label.to_lowercase())]) };
        let clear = trf("Clear {map}", &[("map", &label)]);
        let shown =
            DropAction::<ShelfDrag>::new(slot_takes(AssetZone::ImageSlot)).id_salt(("tss_mesh_map", map.id())).sizing(Sizing::FillWidth).show(ui, |ui, _| {
                resource_picker::show(ui, label, Bind::given(present.then_some(MapSource::Baked)), &tabs, &app.thumbs, |picker| {
                    let picker = picker.field(PickerField::Card).face_sizing(Sizing::FillWidth).placeholder(label).display_name(label).detail(detail.clone());
                    let face_id = index as u64 * 2 + u64::from(present);
                    let face = FacePaint::new(face_id, move |cx, rect| paint_map_swatch(cx, rect, present.then_some(map)));
                    if present { picker.clear_part(clear.clone()).value_face(face) } else { picker.face_thumb(face) }
                })
            });
        let set_image = |name: String| Edit::Run("textureSet.meshMap.set", json!({"ts": ts, "map": map.id(), "image": name}));
        if let Some(picker) = shown.inner.as_ref() {
            if picker.cleared {
                edits.push(Edit::Run("textureSet.meshMap.clear", json!({"ts": ts, "map": map.id()})));
            }
            match &picker.picked {
                Some(MapSource::Import) => edits.push(Edit::Invoke("resource.import")),
                Some(MapSource::Image(name)) => edits.push(set_image(name.clone())),
                Some(MapSource::Baked) | None => {}
            }
        }
        if let Some(ShelfDrag { asset: Asset::Texture(name), .. }) = shown.output.dropped {
            edits.push(set_image(name));
        }
    }
    edits
}

/// The map's data swatch, or a neutral well when the slot is empty.
fn paint_map_swatch(cx: &ContentPainterCx<'_>, rect: Rect, map: Option<BakedMap>) {
    let radius = CornerRadius::same(cx.style_cx().tokens.tokens().shape.radius.sm.round().clamp(0.0, 255.0) as u8);
    cx.with_draw(|draw| {
        let shape = PaintShape::Rect(rect, radius);
        if let Some(map) = map {
            let color = match map {
                BakedMap::Normal => Color32::from_rgb(128, 128, 255),
                BakedMap::WorldNormal => Color32::from_rgb(120, 200, 140),
                BakedMap::Id => Color32::from_rgb(220, 60, 60),
                BakedMap::AmbientOcclusion => Color32::from_gray(200),
                BakedMap::Curvature | BakedMap::Height => Color32::from_gray(128),
                BakedMap::Position => Color32::from_rgb(120, 180, 90),
                BakedMap::Thickness => Color32::from_gray(160),
                BakedMap::BentNormal => Color32::from_rgb(140, 170, 230),
                BakedMap::Opacity => Color32::from_gray(230),
            };
            draw.data_fill(&shape, DataColor::new(color));
        } else {
            draw.fill(&shape, draw.role(|colors| colors.surface.sunken));
            draw.stroke(&PaintShape::Rect(rect.shrink(1.0), radius), StrokeWidth::Thin, draw.role(|colors| colors.line.control_edge));
        }
    });
}

/// One labelled list of `entries`; returns the entry picked this pass
fn select_row<T: craft::behavior::Value + Copy>(ui: &mut Ui, label: impl Into<craft::ui::runtime::env::Label>, current: T, entries: &[Entry<T>]) -> Option<T> {
    let label = label.into();
    Field::new(label.clone())
        .layout(FieldLayout::Beside)
        .show(ui, |ui, _| Select::new(label.clone(), Bind::given(current), entries).show(ui).value().copied())
        .inner
        .flatten()
}

/// Whether the set has `map` baked or set
fn has_map(app: &TextureCraftApp, ts: usize, map: BakedMap) -> bool {
    app.session.doc.baked.get(&ts).is_some_and(|baked| baked.maps.contains_key(&map))
}

/// A baked map's mark as a theme data colour: the normal maps blue, the world-space maps green, Id red and the grey
/// maps luminance
pub(crate) fn mesh_map_color(map: BakedMap) -> DataChannel {
    match map {
        BakedMap::Normal | BakedMap::BentNormal => DataChannel::Blue,
        BakedMap::WorldNormal | BakedMap::Position => DataChannel::Green,
        BakedMap::Id => DataChannel::Red,
        BakedMap::AmbientOcclusion | BakedMap::Curvature | BakedMap::Thickness | BakedMap::Height | BakedMap::Opacity => DataChannel::Luma,
    }
}

/// Every size a set or tile can take
pub(crate) fn resolutions() -> Vec<u32> {
    std::iter::successors(Some(MIN_RESOLUTION), |size| size.checked_mul(2)).take_while(|size| *size <= MAX_RESOLUTION).collect()
}

#[cfg(test)]
mod tests {
    use craft::theme::Variant;
    use craft::ui::runtime::env::Env;
    use craft::ui::style::rgba_color;
    use egui::{Color32, epaint::ClippedShape, vec2};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    use super::*;

    fn harness(mesh: &str) -> Harness<'static, TextureCraftApp> {
        let mesh_ref = format!("builtin:{mesh}");
        let geometry = texturecraft_engine::geom::primitives::builtin(mesh).unwrap();
        let session = texturecraft_engine::Session::new_project("Texture set settings", geometry, &mesh_ref, None, 128).unwrap();
        let mut harness = Harness::builder()
            // Tall enough that the list's rows and the settings' channels show without scrolling
            .with_size(vec2(1600.0, 2400.0))
            .with_context_setup(crate::framework::install_headless)
            .build_eframe(|context| TextureCraftApp::new(context, session));
        harness.run_steps(4);
        let ctx = harness.ctx.clone();
        crate::menus::invoke(harness.state_mut(), &ctx, "ui.view.textureSetSettings");
        harness.run_steps(4);
        harness
    }

    /// Presses and lets go at `at` through the real pointer path, as a person's click lands on a control drawn over a row
    fn click_at(harness: &mut Harness<'static, TextureCraftApp>, at: egui::Pos2) {
        let modifiers = egui::Modifiers::NONE;
        harness.event(egui::Event::PointerMoved(at));
        harness.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers });
        harness.run_steps(1);
        harness.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers });
        harness.run_steps(2);
    }

    fn click(harness: &mut Harness<'static, TextureCraftApp>, role: egui::Role, label: &str) {
        let rect = harness.get_by_role_and_label(role, label).rect();

        // A row's middle is under its size list in a narrow panel: aim at its name
        let at = if role == egui::Role::TreeItem { egui::pos2(rect.left() + rect.width() * 0.25, rect.center().y) } else { rect.center() };
        click_at(harness, at);
    }

    fn visible_text(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
        let mut pending: Vec<_> = shapes.iter().map(|clipped| clipped.shape.clone()).collect();
        let mut text = Vec::new();
        while let Some(shape) = pending.pop() {
            match shape {
                egui::Shape::Text(shape) => text.push(shape.galley.text().to_owned()),
                egui::Shape::Vec(shapes) => pending.extend(shapes),
                _ => {}
            }
        }
        text
    }

    #[test]
    fn typing_in_the_description_again_after_leaving_it_is_its_own_undo_step() {
        let mut harness = harness("material_ball");
        let description = |harness: &Harness<'static, TextureCraftApp>| harness.state().session.doc.project.texture_sets[0].description.clone();
        let type_into_description = |harness: &mut Harness<'static, TextureCraftApp>, text: &str| {
            let field = harness
                .query_by_role_and_label(egui::Role::TextInput, "Description")
                .map(|node| node.rect().center())
                .expect("the panel shows the description field");
            click_at(harness, field);
            for character in text.chars() {
                harness.event(egui::Event::Text(character.to_string()));
                harness.run_steps(1);
            }

            // Tab leaves the field, which ends its typing run
            harness.key_press(egui::Key::Tab);
            harness.run_steps(2);
        };

        type_into_description(&mut harness, "ab");
        let first = description(&harness);
        type_into_description(&mut harness, "c");
        assert!(description(&harness).len() > first.len(), "the second typing landed: {:?}", description(&harness));

        harness.state_mut().session.undo().unwrap();
        assert_eq!(description(&harness), first, "undo takes back the second typing alone");
    }

    #[test]
    fn texture_set_settings_keep_the_three_open_caps_headings() {
        let harness = harness("material_ball");
        for heading in ["GENERAL PROPERTIES", "CHANNELS", "MESH MAPS"] {
            assert!(harness.query_by_role_and_label(egui::Role::Heading, heading).is_some(), "the settings panel shows {heading}");
        }
    }

    #[test]
    fn stacked_texture_settings_fields_use_the_available_width() {
        let harness = harness("material_ball");
        let general = harness.get_by_role_and_label(egui::Role::Group, "GENERAL PROPERTIES");
        let channels = harness.get_by_role_and_label(egui::Role::Group, "CHANNELS");
        let description_label = general.get_by_role_and_label(egui::Role::Label, "Description").rect();
        let size_label = general.get_by_role_and_label(egui::Role::Label, "Size").rect();
        let description = general.get_by_role_and_label(egui::Role::TextInput, "Description").rect();
        let width = general.get_by_role_and_label(egui::Role::ComboBox, "Width").rect();
        // Mesh Maps has a separate Height picker.
        let height = general.get_by_role_and_label(egui::Role::ComboBox, "Height").rect();
        let ao_label = channels.get_by_role_and_label(egui::Role::Label, "Ambient occlusion mixing").rect();
        let ao = channels.get_by_role_and_label(egui::Role::ComboBox, "Ambient occlusion mixing");
        let normal = channels.get_by_role_and_label(egui::Role::ComboBox, "Normal mixing").rect();

        assert!(description_label.bottom() <= description.top() + 1.0);
        assert!(size_label.bottom() <= width.top() + 1.0);
        assert!((width.center().y - height.center().y).abs() <= 1.0, "the size controls stay together");
        assert!(width.right() < height.left(), "both size selectors have room beside the lock");
        assert!((description.left() - width.left()).abs() <= 2.0 && (description.right() - height.right()).abs() <= 2.0);

        assert!(ao_label.bottom() <= ao.rect().top() + 1.0);
        assert!(ao.rect().width() > normal.width(), "the stacked selector can use more of the panel");
        assert!(ao.accesskit_node().is_disabled(), "no ambient occlusion map means there is no mixing choice");
    }

    #[test]
    fn settings_captions_share_rows_with_their_controls() {
        let harness = harness("material_ball");
        for (label, control_role) in [("Normal mixing", egui::Role::ComboBox), ("Height to normal strength", egui::Role::Slider)] {
            let caption = harness.get_by_role_and_label(egui::Role::Label, label).rect();
            let control = harness.get_by_role_and_label(control_role, label).rect();
            assert!(caption.right() < control.left(), "{label} caption sits before its control: {caption:?}, {control:?}");
            assert!((caption.center().y - control.center().y).abs() <= 1.0, "{label} shares a row with its control: {caption:?}, {control:?}");
        }

        let track = harness.get_by_role_and_label(egui::Role::Slider, "Height to normal strength").rect();
        let value = harness.get_by_role_and_label(egui::Role::SpinButton, "Height to normal strength").rect();
        assert!(track.width() >= 32.0, "Height keeps usable pointer travel: {track:?}");
        assert!(track.right() <= value.left(), "Height has separate slider and numeric controls: {track:?}, {value:?}");
        assert!((track.center().y - value.center().y).abs() <= 1.0, "Height's number stays on the slider row: {track:?}, {value:?}");

        let normal_caption = harness.get_by_role_and_label(egui::Role::Label, "Normal mixing").rect();
        let normal_control = harness.get_by_role_and_label(egui::Role::ComboBox, "Normal mixing").rect();
        let padding_caption = harness.get_by_role_and_label(egui::Role::Label, "UV padding").rect();
        let padding_control = harness.get_by_role_and_label(egui::Role::ComboBox, "UV padding").rect();
        assert!(
            (normal_control.left() - padding_control.left()).abs() <= 0.5,
            "channel selectors share a control column: {normal_control:?}, {padding_control:?}"
        );
        assert!((normal_caption.min.x - padding_caption.min.x).abs() <= 0.5, "channel captions start in one column: {normal_caption:?}, {padding_caption:?}");
        assert!((padding_caption.center().y - padding_control.center().y).abs() <= 1.0, "UV padding shares a row: {padding_caption:?}, {padding_control:?}");
    }

    #[test]
    fn height_strength_uses_one_row_when_it_fits_in_either_direction() {
        use craft::ui::runtime::env::{Direction, with_env};

        let name = "Height to normal strength";
        for (width, beside) in [(180.0, false), (288.0, true), (460.0, true)] {
            for direction in [Direction::Ltr, Direction::Rtl] {
                let mut harness = Harness::builder().with_size(vec2(width, 160.0)).with_context_setup(crate::framework::install_headless).build_ui(move |ui| {
                    with_env(
                        ui,
                        |scope| scope.direction = Some(direction),
                        |ui| {
                            height_strength_edit(ui, 0, 1.0);
                        },
                    );
                });
                harness.run_steps(4);
                let caption = harness.get_by_role_and_label(egui::Role::Label, name).rect();
                let track = harness.get_by_role_and_label(egui::Role::Slider, name).rect();
                let value = harness.get_by_role_and_label(egui::Role::SpinButton, name).rect();

                assert!(track.width() >= 32.0, "{width} {direction:?}: {track:?}");
                assert!(!track.intersects(value), "{width} {direction:?}: {track:?}, {value:?}");
                assert_eq!(track.center().y, value.center().y);
                if beside {
                    let controls = track.union(value);
                    assert!(
                        if direction.is_rtl() { controls.right() <= caption.left() } else { caption.right() <= controls.left() },
                        "{width} {direction:?}: caption {caption:?}, controls {controls:?}"
                    );
                    assert!((caption.center().y - track.center().y).abs() <= 1.0);
                } else {
                    assert!(caption.bottom() <= track.top(), "{width} {direction:?}: caption {caption:?}, track {track:?}");
                }
            }
        }
    }

    #[test]
    fn settings_paint_the_reviewed_captions_without_colons() {
        let mut harness = harness("material_ball");
        harness.state_mut().ui.prefs.language = "en".into();
        harness.run_steps(4);

        let painted: Vec<_> = painted_shapes(&harness.output().shapes)
            .filter_map(|(clip, transform, shape)| {
                let egui::Shape::Text(text) = shape else { return None };
                let bounds = transform * text.visual_bounding_rect();
                (bounds.is_positive() && clip.contains_rect(bounds)).then_some((text.galley.text(), bounds))
            })
            .collect();

        for label in ["Name", "Normal mixing", "Height to normal strength"] {
            let nearby: Vec<_> = harness
                .query_all_by_role_and_label(egui::Role::Label, label)
                .flat_map(|node| {
                    let caption = node.rect().expand(2.0);
                    painted.iter().filter_map(move |(text, bounds)| caption.contains_rect(*bounds).then_some(*text))
                })
                .collect();
            assert!(nearby.contains(&label), "expected visible caption {label:?} without a colon; found {nearby:?}");
        }
    }

    #[test]
    fn the_channel_format_gear_precedes_remove() {
        let harness = harness("material_ball");
        let gear = harness.get_by_role_and_label(egui::Role::Button, "Roughness format").rect();
        let remove = harness.get_by_role_and_label(egui::Role::Button, "Remove Roughness").rect();
        assert!(gear.right() < remove.left(), "the channel format gear stands to the left of remove");
        assert!(harness.query_by_role_and_label(egui::Role::Button, "Remove Base color").is_none());
    }

    #[test]
    fn a_uv_tile_picked_in_the_list_is_what_size_edits() {
        let mut harness = harness("udim_plane");
        let tiles = harness.state().session.doc.project.texture_sets[0].uv_tiles.clone();
        assert!(harness.query_by_role_and_label(egui::Role::ComboBox, &format!("Size of UV tile {}", tiles[1])).is_none());

        // A tile's row sits under its set's row in the list
        click(&mut harness, egui::Role::TreeItem, &format!("UV tile {}", tiles[1]));
        click(&mut harness, egui::Role::ComboBox, &format!("Size of UV tile {}", tiles[1]));
        click(&mut harness, egui::Role::ListBoxOption, "256");
        harness.run_steps(3);

        let set = &harness.state().session.doc.project.texture_sets[0];
        assert!(set.tile_resolution(tiles[1]) > set.tile_resolution(tiles[0]), "only the picked tile grew");
    }

    #[test]
    fn the_channels_and_bake_actions_fill_their_sections() {
        let harness = harness("material_ball");
        for (section, label) in [("CHANNELS", "Add or remove channels"), ("MESH MAPS", "Bake Mesh Maps")] {
            let section = harness.get_by_role_and_label(egui::Role::Group, section);
            let body = section.rect();
            let button = section.get_by_role_and_label(egui::Role::Button, label).rect();
            assert!(
                (button.left() - body.left()).abs() <= 2.0 && (button.right() - body.right()).abs() <= 2.0,
                "{label} fills its section: button {button:?}, section {body:?}"
            );
        }
    }

    fn painted_shapes(shapes: &[ClippedShape]) -> impl Iterator<Item = (Rect, egui::emath::TSTransform, &egui::Shape)> {
        let mut pending: Vec<_> = shapes.iter().map(|clipped| (clipped.clip_rect, clipped.transform_after_tessellation, &clipped.shape)).collect();
        std::iter::from_fn(move || {
            while let Some((clip, transform, shape)) = pending.pop() {
                match shape {
                    egui::Shape::Vec(children) => pending.extend(children.iter().map(|shape| (clip, transform, shape))),
                    egui::Shape::PaintChunk(children) => pending.extend(
                        children
                            .iter()
                            .map(|child| (clip.intersect(transform * child.clip_rect), transform * child.transform_after_tessellation, &child.shape)),
                    ),
                    _ => return Some((clip, transform, shape)),
                }
            }
            None
        })
    }

    fn painted_button_fill(shapes: &[ClippedShape], button: Rect, pixels_per_point: f32) -> Option<Color32> {
        // The surface painter rounds the face to physical pixels; the accessibility bounds are unrounded.
        let pixel = 1.0 / pixels_per_point;
        let interior = button.shrink(pixel);
        painted_shapes(shapes).find_map(|(clip, transform, shape)| {
            let egui::Shape::Rect(face) = shape else { return None };
            let bounds = transform * face.rect;
            (face.fill.a() > 0
                && face.blur_width == 0.0
                && clip.contains_rect(interior)
                && (bounds.min - button.min).length() <= pixel
                && (bounds.max - button.max).length() <= pixel
                && bounds.contains_rect(interior))
            .then_some(face.fill)
        })
    }

    #[test]
    fn the_channel_window_marks_unread_material_channels_but_not_user_channels() {
        let mut harness = harness("material_ball");
        click(&mut harness, egui::Role::Button, "Add or remove channels");

        // The dialog opens on the frame after the click and lays itself out before its checks are in the tree
        harness.run_steps(4);
        let dialog = harness.get_by_role_and_label(egui::Role::Dialog, "Add or remove channels").rect();
        assert!((dialog.width() - 970.0).abs() <= 4.0, "the channel dialog takes its reference width: {dialog:?}");
        let marked = |label: &str| {
            let row_y = harness.get_by_role_and_label(egui::Role::CheckBox, label).rect().center().y;
            harness.query_all_by_label("Not used by the shader").any(|marker| (marker.rect().center().y - row_y).abs() <= 1.0)
        };

        let base_weight = harness.get_by_role_and_label(egui::Role::CheckBox, "Base weight");
        assert_eq!(base_weight.accesskit_node().description().as_deref(), Some("Not used by the shader"));
        assert!(marked("Base weight"), "a channel the shader ignores is marked");
        let user = harness.get_by_role_and_label(egui::Role::CheckBox, "User0");
        assert!(user.accesskit_node().description().is_none(), "a user channel is not marked");

        let apply = harness.get_by_role_and_label(egui::Role::Button, "Apply").rect();
        let cancel = harness.get_by_role_and_label(egui::Role::Button, "Cancel").rect();
        let all_sets = harness.get_by_role_and_label(egui::Role::CheckBox, "Apply to all Texture Sets").rect();
        assert!(all_sets.right() < cancel.left() && cancel.right() < apply.left(), "the footer reads Apply to all Texture Sets, Cancel, then Apply");
        assert!((0.0..=48.0).contains(&(dialog.right() - apply.right())), "the action buttons stay at the dialog's right edge: {dialog:?}, {apply:?}");

        let x = |label: &str| harness.get_by_role_and_label(egui::Role::CheckBox, label).rect().left();
        assert!(x("Base color") < x("Coat weight") && x("Coat weight") < x("Height") && x("Height") < x("User0"));
        for title in ["BASE", "COAT", "GEOMETRY", "USER"] {
            assert!(harness.query_by_label(title).is_some(), "the dialog shows the open {title} group");
        }

        // Neutral outlined buttons have no fill at rest, so hover each action without changing focus or activating it
        let env = Env::of_root(&harness.ctx);
        let tokens = env.tokens.tokens().as_ref();
        let [neutral, primary] = [Variant::SECONDARY, Variant::PRIMARY].map(|variant| rgba_color(variant.resolve(tokens).fill.hover));
        assert_ne!(neutral, primary, "the test theme distinguishes neutral and primary hover fills");
        for label in ["Cancel", "Apply"] {
            harness.hover_at(harness.get_by_role_and_label(egui::Role::Button, label).rect().center());
            harness.run_steps(4);
            let button = harness.get_by_role_and_label(egui::Role::Button, label).rect();
            let fill = painted_button_fill(&harness.output().shapes, button, harness.output().pixels_per_point);
            assert_eq!(fill, Some(neutral), "{label} paints a neutral button face under the pointer");
        }
    }

    #[test]
    fn the_channel_window_fits_a_narrow_viewport() {
        let mut harness = harness("material_ball");
        harness.set_size(vec2(760.0, 2400.0));
        harness.run_steps(4);
        let ctx = harness.ctx.clone();
        crate::channel_manager::open(harness.state_mut(), &ctx, 0);
        harness.run_steps(4);

        let dialog = harness.get_by_role_and_label(egui::Role::Dialog, "Add or remove channels").rect();
        let viewport = ctx.content_rect();
        assert!(viewport.contains_rect(dialog), "the channel dialog stays inside the viewport: {dialog:?}");
        assert!((dialog.width() - (viewport.width() - 24.0)).abs() <= 4.0, "the narrow dialog keeps its reference side margins: {dialog:?}");
    }

    #[test]
    fn every_mesh_map_slot_shows_its_map_name() {
        let harness = harness("material_ball");
        let text = visible_text(&harness.output().shapes);

        for map in BakedMap::ALL {
            let label = tr(baked_map_label(map));
            assert!(text.iter().any(|shown| shown == label), "mesh map slot title {label:?} is visible");
        }
    }
}
