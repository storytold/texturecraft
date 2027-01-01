//! The resource picker of every slot: a `PresetPicker` over the tiles of a tab list, its tab strip as the popover's head

use std::cell::Cell;
use std::hash::Hash;

use craft::behavior::{DisplayOrder, IconId, ItemSource, SelectionChange, Value};
use craft::i18n::matcher::Matcher;
use craft::theme::Srgba;
use craft::theme::variant::Tone;
use craft::ui::contract::{Bind, BodyCx, CollectionEvent, MemoKey, MemoProps, ShowCollection as _};
use craft::ui::patterns::presets::{PresetFns, PresetPicker, PresetPickerOutput, PresetRow, PresetSource, ThumbInfo};
use craft::ui::primitives::{ContentPainterCx, FacePaint, IconSpec, Priority, WellFill};
use craft::ui::runtime::env::{Env, Label, with_env};
use craft::ui::runtime::memory::with_session;
use craft::ui::style::{PopupLook, ScrollBarRest};
use craft::ui::tabs::{Tab as TabItem, TabKind, TabStrip};
use craft::ui::tile_grid::{BadgeKind, BadgeSlot, CaptionPlace, TileBadge, TilePick};
use egui::{CornerRadius, Rect, Ui};

use crate::i18n::tr;
use crate::picker_tab::PickerTab;
use crate::thumbs::Thumbs;
use crate::tile_picture::TilePicture;

/// Columns of tiles in the popover's grid
const COLUMNS: u16 = 4;
/// Rows of tiles the popover shows before it scrolls
const MAX_ROWS: u16 = 4;
/// Size of a tile's picture as a factor of the grid's large thumbnail: 52 points
const PICTURE_ZOOM: f64 = 52.0 / 48.0;
/// The corners of a tile's picture
const PICTURE_CORNERS: CornerRadius = CornerRadius::same(3);
/// The least width of the popup, in points: that of the Properties panel's slots
const POPUP_WIDTH: f32 = 288.0;

/// What names a row of the picker: a header or caption row by its place among the group rows of the tab, an item by
/// the caller's id. The framework keys groups and items by one type.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum RowKey<K> {
    /// The nth header or caption row of the open tab
    Group(u32),
    /// A tile
    Item(K),
}

impl<K: MemoProps> MemoProps for RowKey<K> {
    fn key(&self, key: &mut MemoKey) {
        match self {
            RowKey::Group(at) => {
                key.write_u32(0);
                key.write_u32(*at);
            }
            RowKey::Item(id) => {
                key.write_u32(1);
                id.key(key);
            }
        }
    }
}

/// What the picker remembers between passes: the tab, whether the popover was open after the last pass, and the
/// browser's view settings (the search text the tab counts read)
#[derive(Clone)]
struct ResourcePickerMemory<K> {
    tab: Option<usize>,
    open: bool,
    state: craft::ui::patterns::presets::PresetState<RowKey<K>>,
}

impl<K> Default for ResourcePickerMemory<K> {
    fn default() -> Self {
        let mut state = craft::ui::patterns::presets::PresetState::default();
        state.zoom = PICTURE_ZOOM;
        Self { tab: None, open: false, state }
    }
}

/// The inputs of the picker's source: the open tab's rows and the picture of each item
struct PickerRows<'t, K> {
    rows: Vec<PresetRow<RowKey<K>>>,
    pictures: Vec<(RowKey<K>, TilePicture)>,
    thumbs: &'t Thumbs,
    /// The side of a glyph tile's icon: the theme's standard icon size, which the tile painter cannot read
    glyph: f32,
}

impl<K: MemoProps> MemoProps for PickerRows<'_, K> {
    // The store is shared across the app, but the theme can resize the icons
    fn key(&self, key: &mut MemoKey) {
        self.rows.key(key);
        self.pictures.key(key);
        key.write_u32(self.glyph.to_bits());
    }
}

/// The rows a source over `inputs` shows
fn build_rows<K: Clone>(inputs: &PickerRows<'_, K>, _: &Env) -> Vec<PresetRow<RowKey<K>>> {
    inputs.rows.clone()
}

/// The picker offers no rename, delete or move
fn never<K>(_: &PickerRows<'_, K>, _: &RowKey<K>) -> bool {
    false
}

/// Paints the picture of the tile `info` names
fn paint_thumb<K: PartialEq>(inputs: &PickerRows<'_, K>, cx: &ContentPainterCx, rect: Rect, info: ThumbInfo<'_, RowKey<K>>) {
    // A scan for the few tiles in view costs less than an index of every picture, made again on each pass
    let Some((_, picture)) = inputs.pictures.iter().find(|(key, _)| key == info.key) else { return };

    // The grid does not draw the row icon, so glyph tiles supply it here
    match picture {
        TilePicture::Glyph(icon) => paint_glyph(cx, rect, inputs.glyph, icon),
        TilePicture::Import => paint_glyph(cx, rect, inputs.glyph, &IconId::new("plus")),
        other => paint_picture(inputs.thumbs, cx, rect, other),
    }
}

/// Paints a picture shared by a browser tile and the field's face
fn paint_picture(thumbs: &Thumbs, cx: &ContentPainterCx, rect: Rect, picture: &TilePicture) {
    match picture {
        TilePicture::Shape(alpha, hardness) => {
            cx.with_draw(|draw| draw.swatch_well(rect, PICTURE_CORNERS, WellFill::Color(Srgba::from(egui::Color32::BLACK))));
            crate::thumbs::paint_alpha(&cx.painter, rect, *alpha, *hardness);
        }
        TilePicture::Swatch(color) => {
            cx.with_draw(|draw| draw.swatch_well(rect, PICTURE_CORNERS, WellFill::Color(Srgba::from(*color))));
        }
        other => {
            let Some(key) = other.thumb_key() else { return };
            match thumbs.texture(cx.painter.ctx(), &key, rect.width(), Priority::VISIBLE) {
                // The store's own painting leaves the corners square
                Some(texture) => {
                    let whole = Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                    cx.painter.add(egui::epaint::RectShape::filled(rect, PICTURE_CORNERS, egui::Color32::WHITE).with_texture(texture, whole));
                }
                None => {
                    thumbs.paint(cx, rect, &key);
                }
            }
        }
    }
}

/// The selected item's picture across all tabs. The caller supplies the face for unlisted values and icons.
fn current_face<K: Eq>(tabs: &[PickerTab<K>], current: Option<&K>, thumbs: &Thumbs) -> Option<FacePaint> {
    let current = current?;
    let item = tabs.iter().flat_map(PickerTab::items).find(|item| &item.id == current)?;
    if matches!(item.picture, TilePicture::Glyph(_) | TilePicture::Import) {
        return None;
    }

    // The same item can change its picture, for example when the brush hardness changes
    let picture = item.picture.clone();
    let key = MemoKey::of(&picture) as u64;
    let thumbs = thumbs.clone();
    Some(FacePaint::new(key, move |cx, rect| paint_picture(&thumbs, cx, rect, &picture)))
}

/// Centres the theme-sized icon in the tile
fn paint_glyph(cx: &ContentPainterCx, rect: Rect, side: f32, icon: &IconId) {
    cx.icon(Rect::from_center_size(rect.center(), egui::Vec2::splat(side)), &IconSpec::svg(icon.clone()));
}

/// A tab's rows, and the picture of each item row
type TabRows<K> = (Vec<PresetRow<RowKey<K>>>, Vec<(RowKey<K>, TilePicture)>);

/// The rows and pictures of `tab`: a header row (when the group has one), a caption row where an item's caption
/// differs from the one before it, and the items. A caption run's items sit one level inside it.
fn tab_rows<K: Clone + Eq + Hash>(tab: &PickerTab<K>) -> TabRows<K> {
    let mut rows = Vec::new();
    let mut pictures = Vec::new();
    let mut group_rows = 0u32;
    let mut next_group = |label: &str, depth: usize| {
        let row = PresetRow::group(RowKey::Group(group_rows), label, depth);
        group_rows += 1;
        row
    };
    for group in &tab.groups {
        let base = match group.header {
            Some(header) => {
                rows.push(next_group(header, 0));
                1
            }
            None => 0,
        };
        let mut caption = None;
        for item in &group.items {
            if item.caption != caption {
                caption = item.caption;
                if let Some(text) = caption {
                    rows.push(next_group(text, base));
                }
            }
            let key = RowKey::Item(item.id.clone());
            let mut row = PresetRow::item(key.clone(), item.label.clone(), base + usize::from(caption.is_some()));
            row.search_name = item.search_name();
            match &item.picture {
                TilePicture::Glyph(icon) => row = row.icon(icon.clone()),
                TilePicture::Import => row = row.icon(IconId::new("plus")),
                TilePicture::Generator(kind) if kind.includes_randomness() => {
                    row = row.badge(TileBadge::new(
                        BadgeSlot::EndBottom,
                        BadgeKind::Glyph(IconId::new("random")),
                        Tone::Neutral,
                        Some(Label::from(tr("Includes randomness"))),
                    ));
                }
                _ => {}
            }
            rows.push(row);
            pictures.push((key, item.picture.clone()));
        }
    }
    (rows, pictures)
}

/// The tab strip's tabs by position
struct TabOrder(usize);

impl DisplayOrder<usize> for TabOrder {
    fn len(&self) -> usize {
        self.0
    }

    fn key(&self, at: usize) -> usize {
        at
    }
}

impl ItemSource<usize> for TabOrder {}

/// The resource picker of a slot that holds `value`: a field the caller configures over the tiles of `tabs`
pub(crate) fn show<K: Value + Eq + Hash + MemoProps + Send + Sync + 'static>(
    ui: &mut Ui,
    label: impl Into<Label>,
    mut value: Bind<'_, Option<K>>,
    tabs: &[PickerTab<K>],
    thumbs: &Thumbs,
    // Keyed by `RowKey`, because the framework keys group rows and items by one type
    configure: impl FnOnce(PresetPicker<'_, RowKey<K>>) -> PresetPicker<'_, RowKey<K>>,
) -> PresetPickerOutput<K> {
    let label: Label = label.into();
    let env = Env::of(ui);
    let ctx = ui.ctx().clone();
    let id = ui.make_persistent_id(("resource_picker", label.as_str()));
    let current: Option<K> = value.value().cloned().flatten();

    let mut memory = with_session(&ctx, id, |kept: &mut ResourcePickerMemory<K>| kept.clone());
    if !memory.open {
        // A closed picker will open on the tab of the current item; with none, on the tab it was left at
        let current_tab = current.as_ref().and_then(|current| tabs.iter().position(|tab| tab.items().any(|item| &item.id == current)));
        memory.tab = current_tab.or(memory.tab);
    }
    let open_tab = memory.tab.unwrap_or(0).min(tabs.len().saturating_sub(1));

    // Only the open tab supplies browser rows, even when the selected item is on another tab
    let (rows, pictures) = tabs.get(open_tab).map(tab_rows).unwrap_or_default();
    let source = PresetSource::new(
        PickerRows { rows, pictures, thumbs, glyph: env.tokens.size.icon.md },
        PresetFns::new(build_rows::<K>).can_rename(never::<K>).can_delete(never::<K>).can_move(never::<K>).thumb(paint_thumb::<K>),
    );

    let filter = memory.state.filter.clone();
    let matcher = (!filter.trim().is_empty()).then(|| Matcher::new(&env.folder(), &filter));
    let clicked = Cell::new(None);
    let head = |ui: &mut Ui, _: &mut BodyCx<'_>| {
        if tabs.len() < 2 {
            return;
        }
        let strip = TabStrip::new(tr("Resource kinds")).kind(TabKind::Text).shown(open_tab);
        let out = strip.show_items(ui, &TabOrder(tabs.len()), &mut |at, _| {
            let tab = &tabs[*at];
            let item = TabItem::new(tab.name).icon(tab.icon.clone());
            match &matcher {
                Some(matcher) => {
                    let count = tab
                        .items()
                        .filter(|item| matcher.score(&item.label).is_some() || item.search_name().is_some_and(|name| matcher.score(&name).is_some()))
                        .count();
                    item.detail(Label::from(env.format().integer(count as u64)))
                }
                None => item,
            }
        });
        for event in out.response.events {
            if let CollectionEvent::Selection { change: SelectionChange::Set(keys), .. } = event
                && let Some(at) = keys.into_iter().last()
            {
                clicked.set(Some(at));
            }
        }
    };

    let face = current_face(tabs, current.as_ref(), thumbs);
    let picker = PresetPicker::new(label, Bind::given(current.map(RowKey::Item)), &source, Bind::bound(&mut memory.state))
        .head(head)
        .columns(COLUMNS)
        .width(POPUP_WIDTH)
        .max_rows(MAX_ROWS)
        .caption_place(CaptionPlace::BelowWrapped)
        .toolbar(true)
        .search(true);

    // The caller's configure may set a face of its own over this one
    let picker = match face {
        Some(face) => picker.face_thumb(face),
        None => picker,
    };
    let out = with_env(
        ui,
        |overrides| {
            overrides.values.set(TilePick::Tile);
            overrides.values.set(PopupLook::Picker);
            overrides.values.set(ScrollBarRest::Pointed);
        },
        |ui| configure(picker).show(ui),
    )
    .map_keys(|key| match key {
        RowKey::Item(id) => Some(id),
        RowKey::Group(_) => None,
    });

    for event in out.edit.events.iter() {
        let _ = value.reborrow().apply(event);
    }
    memory.open = out.open;
    if let Some(at) = clicked.get() {
        memory.tab = Some(at);
    }
    with_session(&ctx, id, |kept: &mut ResourcePickerMemory<K>| *kept = memory);
    out
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use texturecraft_engine::paint::BrushAlpha;

    use super::*;
    use crate::picker_group::PickerGroup;
    use crate::resource_picker_item::ResourcePickerItem;

    fn item(id: u32, picture: TilePicture) -> ResourcePickerItem<u32> {
        ResourcePickerItem { id, label: format!("item {id}"), caption: None, picture }
    }

    fn tab(items: Vec<ResourcePickerItem<u32>>) -> PickerTab<u32> {
        PickerTab { icon: IconId::new("contrast"), name: "tab", groups: vec![PickerGroup { header: None, items }] }
    }

    /// A slot card shows the picture of what it holds, as v0.7.4's slots did (the Alpha slot's round shape, #1335),
    /// whichever tab lists it; a glyph tile or a value no tab lists leaves the face to the caller
    #[test]
    fn the_face_shows_the_current_items_picture_from_any_tab() {
        let thumbs = Thumbs::new(&egui::Context::default(), Arc::default());
        let tabs = [
            tab(vec![item(1, TilePicture::Glyph(IconId::new("plus")))]),
            tab(vec![item(2, TilePicture::Shape(BrushAlpha::Round, 0.5)), item(3, TilePicture::Import)]),
        ];

        assert!(current_face(&tabs, Some(&2), &thumbs).is_some(), "the item on the second tab shows its picture");
        assert!(current_face(&tabs, Some(&1), &thumbs).is_none(), "a glyph tile has no picture to show");
        assert!(current_face(&tabs, Some(&3), &thumbs).is_none(), "the import tile has no picture to show");
        assert!(current_face(&tabs, Some(&9), &thumbs).is_none(), "a value no tab lists is the caller's to show");
        assert!(current_face(&tabs, None, &thumbs).is_none(), "an empty slot shows no picture");
    }
}
