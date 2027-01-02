//! The resource picker of every slot: a `PresetPicker` over the tiles of a tab list, its tab strip as the popover's head

use std::cell::Cell;
use std::collections::HashMap;
use std::hash::Hash;

use craft::behavior::{DisplayOrder, IconId, ItemSource, SelectionChange, Value};
use craft::i18n::matcher::Matcher;
use craft::theme::Srgba;
use craft::theme::variant::Tone;
use craft::ui::contract::{Bind, BodyCx, CollectionEvent, LeastWidth, MemoKey, MemoProps, Show as _, ShowCollection as _, ShowContainer as _};
use craft::ui::display::PictureSize;
use craft::ui::layout_components::Stack;
use craft::ui::patterns::presets::{PresetFns, PresetPicker, PresetPickerOutput, PresetRow, PresetSource, ThumbInfo};
use craft::ui::primitives::{ContentPainterCx, WellFill};
use craft::ui::runtime::env::{Env, Label};
use craft::ui::runtime::memory::with_session;
use craft::ui::tabs::{Tab as TabItem, TabKind, TabStrip};
use craft::ui::tile_grid::{BadgeKind, BadgeSlot, CaptionPlace, TileBadge};
use egui::{Color32, CornerRadius, Rect, Sense, Ui};

use crate::i18n::tr;
use crate::picker_tab::PickerTab;
use crate::thumbs::Thumbs;
use crate::tile_picture::TilePicture;

/// Columns of tiles in the popover's grid
const COLUMNS: u16 = 4;
/// Rows of tiles the popover shows before it scrolls
const MAX_ROWS: u16 = 4;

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
        Self { tab: None, open: false, state: Default::default() }
    }
}

/// The inputs of the picker's source: the open tab's rows and the picture of each item
struct PickerRows<'t, K> {
    rows: Vec<PresetRow<RowKey<K>>>,
    pictures: &'t [(RowKey<K>, TilePicture)],
    /// Each picture's place in `pictures`, so a tile finds its picture without a scan
    index: &'t HashMap<RowKey<K>, usize>,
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

/// The tile and its enlarged preview use the same row lookup
fn picture_for<'a, K: Eq + Hash>(pictures: &'a [(RowKey<K>, TilePicture)], index: &HashMap<RowKey<K>, usize>, key: &RowKey<K>) -> Option<&'a TilePicture> {
    let at = *index.get(key)?;
    pictures.get(at).map(|(_, picture)| picture)
}

/// Paints the picture of the tile `info` names
fn paint_thumb<K: Eq + Hash>(inputs: &PickerRows<'_, K>, cx: &ContentPainterCx, rect: Rect, info: ThumbInfo<'_, RowKey<K>>) {
    let Some(picture) = picture_for(inputs.pictures, inputs.index, info.key) else { return };
    match picture {
        TilePicture::Shape(alpha, hardness) => {
            cx.with_draw(|draw| draw.swatch_well(rect, CornerRadius::ZERO, WellFill::Color(Srgba::from(egui::Color32::BLACK))));
            crate::thumbs::paint_alpha(&cx.painter, rect, *alpha, *hardness);
        }
        TilePicture::Swatch(color) => {
            cx.with_draw(|draw| draw.swatch_well(rect, CornerRadius::ZERO, WellFill::Color(Srgba::from(*color))));
        }
        // These tiles are icons, which the row carries
        TilePicture::Glyph(_) | TilePicture::Import => {}
        other => {
            if let Some(key) = other.thumb_key() {
                inputs.thumbs.paint(cx, rect, &key);
            }
        }
    }
}

/// Shows a tile's picture at the popover size while its row is hovered.
fn paint_tip(ui: &mut Ui, picture: &TilePicture, thumbs: &Thumbs) {
    if let Some(key) = picture.thumb_key() {
        // A content-sized stack can measure Fill with no width, giving the picture only an icon's size
        let room = ui.available_size();
        let side = LeastWidth::Popover.points(Env::of(ui).tokens.tokens()).min(room.x).min(room.y);
        if side > 0.0 {
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(side), Sense::hover());
            thumbs.picture("", key.hovered()).extent(PictureSize::Fill).show_at(ui, rect);
        }
        return;
    }

    Stack::new().width(LeastWidth::Popover).show(ui, |ui, _| match picture {
        TilePicture::Swatch(color) => {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(180.0, 120.0), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::ZERO, *color);
        }
        TilePicture::Shape(alpha, hardness) => {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(180.0, 120.0), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);
            crate::thumbs::paint_alpha(ui.painter(), rect, *alpha, *hardness);
        }
        _ => {}
    });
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

/// The resource picker of a slot: the field the caller configures (`configure`: its face, `at`, `opened`) over the
/// tiles of `tabs`, `value` the id it holds. A pick, a clear and a reset come back in the output, whose keys are
/// the caller's.
pub(crate) fn show<K: Value + Eq + Hash + MemoProps + Send + Sync + 'static>(
    ui: &mut Ui,
    label: impl Into<Label>,
    mut value: Bind<'_, Option<K>>,
    tabs: &[PickerTab<K>],
    thumbs: &Thumbs,
    // PLAN: the sheet's `PresetPicker<'_, K>` cannot hold the group rows, which the framework keys by the same type as the items; the picker is over `RowKey<K>`, and a caller's closure infers it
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

    // The face shows the current item's picture from the rows, which are the open tab's: while the popover is on
    // another tab than the current item's, the face shows the empty well under it
    let (rows, pictures) = tabs.get(open_tab).map(tab_rows).unwrap_or_default();
    let index = pictures.iter().enumerate().map(|(at, (key, _))| (key.clone(), at)).collect();
    let source = PresetSource::new(
        PickerRows { rows, pictures: &pictures, index: &index, thumbs },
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
        .max_rows(MAX_ROWS)
        .caption_place(CaptionPlace::BelowWrapped)
        .toolbar(true)
        .search(true);
    let picker = picker.tip(|ui, key| {
        if let Some(picture) = picture_for(&pictures, &index, key) {
            paint_tip(ui, picture, thumbs);
        }
    });
    let out = configure(picker).show(ui).map_keys(|key| match key {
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

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;

    use craft::ui::contract::{Role, tooltip};
    use craft::ui::primitives::{CachedTexture, Revision};
    use craft::ui::testing::{Fixture, pointer};
    use egui::{Key, Modifiers, Shape, vec2};
    use texturecraft_engine::paint::{BrushAlpha, alphas};

    use super::*;
    use crate::picker_group::PickerGroup;
    use crate::resource_picker_item::ResourcePickerItem;

    fn hover_tile(fixture: &mut Fixture, label: &str) -> Result<(), String> {
        let tile = fixture.by_label(label).ok_or_else(|| format!("the picker should show {label}"))?;
        fixture.frame(vec![pointer::moved(tile.center())]).advance(tooltip::DELAY).settle();
        Ok(())
    }

    fn hover(fixture: &mut Fixture, label: &str) -> Result<Vec<Shape>, String> {
        hover_tile(fixture, label)?;
        Ok(fixture.frame_shapes())
    }

    // Packed pictures can use the same texture ID. The UV rect identifies each picture's own atlas cell.
    fn painted_picture(shapes: &[(Rect, Shape)], texture: CachedTexture) -> Option<Rect> {
        let uv = texture.uv();
        shapes
            .iter()
            .filter_map(|(clip, shape)| {
                let Shape::Mesh(mesh) = shape else { return None };
                if mesh.texture_id != texture.id {
                    return None;
                }
                let drawn_uv = mesh.vertices.iter().fold(Rect::NOTHING, |bounds, vertex| bounds.union(Rect::from_min_max(vertex.uv, vertex.uv)));
                if drawn_uv != uv {
                    return None;
                }
                let visible = clip.intersect(mesh.calc_bounds());
                visible.is_positive().then_some(visible)
            })
            .max_by(|a, b| a.area().total_cmp(&b.area()))
    }

    #[test]
    fn the_open_picker_previews_each_hovered_picture_and_accepts_a_keyboard_pick() -> Result<(), String> {
        let coral = Color32::from_rgb(235, 87, 63);
        let items = vec![
            ResourcePickerItem { id: 1_u32, label: "Coral".into(), caption: None, picture: TilePicture::Swatch(coral) },
            ResourcePickerItem { id: 2, label: "Round".into(), caption: None, picture: TilePicture::Shape(BrushAlpha::Round, 1.0) },
        ];
        let tabs = [PickerTab { icon: IconId::new("contrast"), name: "Pictures", groups: vec![PickerGroup { header: None, items }] }];
        let picked = Rc::new(Cell::new(None));
        let seen = Rc::clone(&picked);
        let mut thumbs = None;
        let mut fixture = Fixture::new(move |ui| {
            let thumbs = thumbs.get_or_insert_with(|| Thumbs::new(ui.ctx(), Arc::default()));
            let out = show(ui, "Picture", Bind::given(None), &tabs, thumbs, |picker| picker);
            if let Some(id) = out.picked {
                seen.set(Some(id));
            }
        });
        fixture.room(vec2(1000.0, 740.0)).settle();
        let field = fixture.by_role(Role::COMBO_BOX).first().copied().ok_or("the picker field")?;
        fixture.click(&field).settle();

        let enlarged = vec2(180.0, 120.0);
        let swatch = |shape: &Shape| matches!(shape, Shape::Rect(rect) if rect.rect.size() == enlarged && rect.fill == coral);
        let first = hover(&mut fixture, "Coral")?;
        assert!(first.iter().any(swatch), "the enlarged swatch is painted");

        let second = hover(&mut fixture, "Round")?;
        assert!(!second.iter().any(swatch), "the previous picture is gone");
        let preview = second
            .iter()
            .find_map(|shape| match shape {
                Shape::Rect(rect) if rect.rect.size() == enlarged && rect.fill == Color32::BLACK => Some(rect.rect),
                _ => None,
            })
            .ok_or("the brush preview has its own enlarged background")?;
        let ink = second
            .iter()
            .filter_map(|shape| match shape {
                Shape::Rect(rect) if rect.fill == Color32::WHITE && preview.contains(rect.rect.center()) => Some(rect.rect),
                _ => None,
            })
            .fold(Rect::NOTHING, |bounds, cell| bounds.union(cell));
        assert!((ink.width() - preview.height()).abs() < 1.0 && (ink.height() - preview.height()).abs() < 1.0);
        assert!((ink.center() - preview.center()).length() < 1.0, "the brush is centered in the wide preview");
        assert_eq!(picked.get(), None, "hover alone keeps the value");

        // The search field keeps keyboard focus while the pointer moves between tiles
        fixture.type_text("Coral").settle();
        assert!(fixture.by_label("Round").is_none(), "the keyboard filter leaves just Coral");
        fixture.key(Key::ArrowDown, Modifiers::NONE).idle(2);
        fixture.key(Key::Enter, Modifiers::NONE).settle();

        assert_eq!(picked.get(), Some(1));
        assert!(fixture.by_role(Role::DIALOG).is_empty(), "Enter closes the picker");
        Ok(())
    }

    #[test]
    fn hovering_real_library_alphas_draws_each_larger_thumbnail_before_a_keyboard_pick() -> Result<(), String> {
        let soft = alphas::find("round_soft").ok_or("the library Soft round alpha")?;
        let hard = alphas::find("round_hard").ok_or("the library Hard round alpha")?;
        let items = [(1_u32, soft), (2, hard)]
            .into_iter()
            .map(|(id, alpha)| ResourcePickerItem { id, label: alpha.label.clone(), caption: None, picture: TilePicture::Alpha(alpha) })
            .collect();
        let tabs = [PickerTab { icon: IconId::new("contrast"), name: "Alphas", groups: vec![PickerGroup { header: None, items }] }];
        let thumbs = Rc::new(RefCell::new(None::<Thumbs>));
        let render_thumbs = Rc::clone(&thumbs);
        let picked = Rc::new(Cell::new(None));
        let seen = Rc::clone(&picked);
        let mut fixture = Fixture::new(move |ui| {
            let mut thumbs = render_thumbs.borrow_mut();
            let thumbs = thumbs.get_or_insert_with(|| Thumbs::new(ui.ctx(), Arc::default()));
            let out = show(ui, "Library alpha", Bind::given(None), &tabs, thumbs, |picker| picker);
            if let Some(id) = out.picked {
                seen.set(Some(id));
            }
        });
        fixture.room(vec2(1000.0, 740.0)).settle();
        let field = fixture.by_role(Role::COMBO_BOX).first().copied().ok_or("the picker field")?;
        fixture.click(&field).settle();

        let soft_key = TilePicture::Alpha(soft).thumb_key().ok_or("Soft round's thumbnail key")?;
        let hard_key = TilePicture::Alpha(hard).thumb_key().ok_or("Hard round's thumbnail key")?;
        let shown = |fixture: &Fixture, key: &crate::thumbs::AppThumbKey| {
            // Read the store directly so the assertion cannot cause a thumbnail request.
            thumbs.borrow().as_ref()?.pictures.cache().state(fixture.ctx(), key, Revision::default()).shown()
        };
        let before = fixture.frame_clipped_shapes();
        let soft_tile = shown(&fixture, &soft_key).ok_or("Soft round's tile texture")?;
        let hard_tile = shown(&fixture, &hard_key).ok_or("Hard round's tile texture")?;
        let soft_tile_bounds = painted_picture(&before, soft_tile).ok_or("Soft round's tile is painted")?;
        let hard_tile_bounds = painted_picture(&before, hard_tile).ok_or("Hard round's tile is painted")?;
        assert!(shown(&fixture, &soft_key.hovered()).is_none() && shown(&fixture, &hard_key.hovered()).is_none());

        hover_tile(&mut fixture, &soft.label)?;
        let first = fixture.frame_clipped_shapes();
        let soft_preview = shown(&fixture, &soft_key.hovered()).ok_or("the hover requests Soft round's larger texture")?;
        let soft_preview_bounds = painted_picture(&first, soft_preview).ok_or("the tooltip paints Soft round's larger texture")?;
        assert!(
            soft_preview_bounds.width() > soft_tile_bounds.width() && soft_preview_bounds.height() > soft_tile_bounds.height(),
            "Soft round must paint larger in the tooltip: tile {soft_tile_bounds:?}, preview {soft_preview_bounds:?}"
        );

        hover_tile(&mut fixture, &hard.label)?;
        let second = fixture.frame_clipped_shapes();
        let hard_preview = shown(&fixture, &hard_key.hovered()).ok_or("the hover requests Hard round's larger texture")?;
        let hard_preview_bounds = painted_picture(&second, hard_preview).ok_or("the tooltip paints Hard round's larger texture")?;
        assert!(
            hard_preview_bounds.width() > hard_tile_bounds.width() && hard_preview_bounds.height() > hard_tile_bounds.height(),
            "Hard round must paint larger in the tooltip: tile {hard_tile_bounds:?}, preview {hard_preview_bounds:?}"
        );
        assert!(painted_picture(&second, soft_preview).is_none(), "the previous alpha no longer paints in the tooltip");
        assert!(painted_picture(&second, soft_tile).is_some(), "the previous alpha still paints in its tile");
        assert_eq!(picked.get(), None, "hover does not change selection");

        fixture.type_text(hard.label.as_str()).settle();
        assert!(fixture.by_label(&soft.label).is_none(), "the filter leaves just Hard round");
        fixture.key(Key::ArrowDown, Modifiers::NONE).idle(2);
        fixture.key(Key::Enter, Modifiers::NONE).settle();
        assert_eq!(picked.get(), Some(2));
        assert!(fixture.by_role(Role::DIALOG).is_empty(), "Enter closes the picker");
        Ok(())
    }
}
