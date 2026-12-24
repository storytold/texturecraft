//! The resource picker of every slot: a `PresetPicker` over the tiles of a tab list, its tab strip as the popover's head

use std::cell::Cell;
use std::hash::Hash;

use craft::behavior::{DisplayOrder, IconId, ItemSource, SelectionChange, Value};
use craft::i18n::matcher::Matcher;
use craft::theme::Srgba;
use craft::theme::variant::Tone;
use craft::ui::contract::{Bind, BodyCx, CollectionEvent, MemoKey, MemoProps, ShowCollection as _};
use craft::ui::patterns::presets::{PresetFns, PresetPicker, PresetPickerOutput, PresetRow, PresetSource, ThumbInfo};
use craft::ui::primitives::{ContentPainterCx, Priority, WellFill};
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
}

impl<K: MemoProps> MemoProps for PickerRows<'_, K> {
    // The thumbnail store is one per app and is not an input of the rows
    fn key(&self, key: &mut MemoKey) {
        self.rows.key(key);
        self.pictures.key(key);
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

    match picture {
        TilePicture::Shape(alpha, hardness) => {
            cx.with_draw(|draw| draw.swatch_well(rect, PICTURE_CORNERS, WellFill::Color(Srgba::from(egui::Color32::BLACK))));
            crate::thumbs::paint_alpha(&cx.painter, rect, *alpha, *hardness);
        }
        TilePicture::Swatch(color) => {
            cx.with_draw(|draw| draw.swatch_well(rect, PICTURE_CORNERS, WellFill::Color(Srgba::from(*color))));
        }
        // These tiles are icons, which the row carries
        TilePicture::Glyph(_) | TilePicture::Import => {}
        other => {
            let Some(key) = other.thumb_key() else { return };
            match inputs.thumbs.texture(cx.painter.ctx(), &key, rect.width(), Priority::VISIBLE) {
                // The store's own painting leaves the corners square
                Some(texture) => {
                    let whole = Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                    cx.painter.add(egui::epaint::RectShape::filled(rect, PICTURE_CORNERS, egui::Color32::WHITE).with_texture(texture, whole));
                }
                None => {
                    inputs.thumbs.paint(cx, rect, &key);
                }
            }
        }
    }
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
                // PLAN: assumed catalog id "dice" for the die (tools-w2)
                TilePicture::Generator(kind) if kind.includes_randomness() => {
                    row = row.badge(TileBadge::new(
                        BadgeSlot::EndBottom,
                        BadgeKind::Glyph(IconId::new("dice")),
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

    // The rows are the open tab's, so the face is empty while the current item is on another tab
    let (rows, pictures) = tabs.get(open_tab).map(tab_rows).unwrap_or_default();
    let source = PresetSource::new(
        PickerRows { rows, pictures, thumbs },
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

    let picker = PresetPicker::new(label, Bind::given(current.clone().map(RowKey::Item)), &source, Bind::bound(&mut memory.state))
        .head(head)
        .columns(COLUMNS)
        .width(POPUP_WIDTH)
        .max_rows(MAX_ROWS)
        .caption_place(CaptionPlace::BelowWrapped)
        .toolbar(true)
        .search(true);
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
