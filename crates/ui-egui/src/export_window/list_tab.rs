//! The LIST OF EXPORTS tab of Export textures: the files each texture set writes, folded by set, beside the console
//! of the exports.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};

use craft::behavior::dock::SplitSize;
use craft::behavior::{Axis, ColumnKey, ColumnWidth, DisplayOrder, ItemSource};
use craft::theme::TypeRole;
use craft::theme::variant::Tone;
use craft::ui::contract::{
    CollectionEvent, ColumnSpec, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, SizeLimits, WordSetCx as _,
};
use craft::ui::display::Text;
use craft::ui::docking::SplitArea;
use craft::ui::docking::SplitFramesCx as _;
use craft::ui::docking::tree::FrameRules;
use craft::ui::layout_components::Stack;
use craft::ui::list::{EventLevel, EventList, EventListLayout, EventLog, EventLogState, EventWords, List, ListRow, LogEvent, RowInk};
use craft::ui::primitives::Span;
use craft::ui::runtime::env::Env;
use egui::Ui;
use texturecraft_engine::formats::FileFormat;

use crate::TextureCraftApp;
use crate::i18n::tr;
use crate::state::{ConsoleLine, ExportSetPlan};

use super::choices::depth_label;
use super::tree_file::TreeFile;

/// The file's name, or the texture set's on a set row
const NAME: ColumnKey = ColumnKey::new("name");
/// The size the file is written at
const SIZE: ColumnKey = ColumnKey::new("size");
/// The file type
const TYPE: ColumnKey = ColumnKey::new("type");
/// The bit depth
const BITS: ColumnKey = ColumnKey::new("bits");

/// The two bodies of the tab, in reading order
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Pane {
    Files,
    Console,
}

/// A row of the file tree. A set is keyed by its name, so its fold stays with it whichever list the rows come from:
/// a running export lists only the sets it writes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum TreeKey {
    /// A texture set's row, which folds its files
    Set(String),
    /// The file at this place of the named set's plan
    File(String, usize),
    /// Why the named set plans no files
    Failed(String),
}

/// A texture set as the tree shows it: its name and its files, or why it has none
struct TreeSet {
    name: String,
    files: Result<Vec<TreeFile>, String>,
}

impl TreeSet {
    fn of(plan: &ExportSetPlan, directory: &str) -> Self {
        let files = match &plan.files {
            Ok(_) => Ok(tree_files(plan, directory)),
            Err(error) => Err(error.clone()),
        };
        TreeSet { name: plan.name.clone(), files }
    }
}

/// A row in display order: its key, its set and whether a set row is open
#[derive(Clone, Debug)]
struct Line {
    key: TreeKey,
    set: usize,
    open: bool,
}

/// The rows shown, in display order: each set, then its files or its error while it is open
struct Lines<'a> {
    sets: &'a [TreeSet],
    lines: Vec<Line>,
    /// Each key's position in `lines`, built once per pass
    index: HashMap<TreeKey, usize>,
}

impl<'a> Lines<'a> {
    fn new(sets: &'a [TreeSet], folded: &BTreeSet<String>) -> Self {
        let mut lines = Vec::new();
        for (set, tree_set) in sets.iter().enumerate() {
            let open = !folded.contains(&tree_set.name);
            lines.push(Line { key: TreeKey::Set(tree_set.name.clone()), set, open });
            if !open {
                continue;
            }
            match &tree_set.files {
                Ok(files) => lines.extend((0..files.len()).map(|file| Line { key: TreeKey::File(tree_set.name.clone(), file), set, open: false })),
                Err(_) => lines.push(Line { key: TreeKey::Failed(tree_set.name.clone()), set, open: false }),
            }
        }
        let index = lines.iter().enumerate().map(|(at, line)| (line.key.clone(), at)).collect();
        Lines { sets, lines, index }
    }
}

impl DisplayOrder<TreeKey> for Lines<'_> {
    fn len(&self) -> usize {
        self.lines.len()
    }

    fn key(&self, at: usize) -> TreeKey {
        self.lines[at].key.clone()
    }

    fn index_of(&self, key: &TreeKey) -> Option<usize> {
        self.index.get(key).copied()
    }

    fn depth(&self, at: usize) -> usize {
        usize::from(self.lines.get(at).is_some_and(|line| !matches!(line.key, TreeKey::Set(_))))
    }

    fn has_children(&self, at: usize) -> bool {
        self.lines.get(at).is_some_and(|line| matches!(line.key, TreeKey::Set(_)))
    }

    fn open(&self, at: usize) -> bool {
        self.lines.get(at).is_some_and(|line| line.open)
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        let line = self.lines.get(at)?;
        let set = self.sets.get(line.set)?;
        match &line.key {
            TreeKey::Set(name) => Some(Cow::Borrowed(name.as_str())),
            TreeKey::File(_, file) => set.files.as_ref().ok()?.get(*file).map(|file| Cow::Borrowed(file.name.as_str())),
            TreeKey::Failed(_) => set.files.as_ref().err().map(|error| Cow::Borrowed(error.as_str())),
        }
    }
}

impl ItemSource<TreeKey> for Lines<'_> {}

/// Shows the LIST OF EXPORTS tab: the file tree and the console, the console in the second body of a pair whose
/// width and fold the export window keeps. While an export runs the tree lists the sets it writes, otherwise the
/// sets the export would write.
pub(super) fn show(app: &mut TextureCraftApp, ui: &mut Ui) {
    let export = &app.ui.export;
    let (plans, directory) = match &export.job {
        Some(job) if !job.preview.is_empty() => (job.preview.as_slice(), job.directory.as_str()),
        _ => (export.plans.as_slice(), export.dir.as_str()),
    };
    let sets: Vec<TreeSet> = plans.iter().map(|plan| TreeSet::of(plan, directory)).collect();
    let lines = Lines::new(&sets, &export.folded_sets);
    let events: Vec<LogEvent> = export.console.iter().enumerate().map(|(index, line)| console_event(index, line)).collect();
    let log = EventLog::new(&events, &EventLogState::default()).oldest_first();
    let hidden = export.console_hidden;

    // The console starts as wide as a dock column, the least it takes; the tree keeps a pane's least width
    let (console_least, tree_least) = {
        let env = Env::of(ui);
        (env.tokens.size.dock.column, env.tokens.size.pane.least)
    };
    let width = export.console_width.unwrap_or(console_least);
    let limits = move |pane: &Pane| {
        let least = match pane {
            Pane::Files => tree_least,
            Pane::Console => console_least,
        };
        SizeLimits::at_least(egui::vec2(least, 0.0))
    };
    // The rules read only the two least widths: they are their revision
    let revision = (u128::from(console_least.to_bits()) << 32) | u128::from(tree_least.to_bits());

    let mut opened = Vec::new();
    let area =
        SplitArea::pair(tr("Files and console"), Axis::X, (Pane::Files, Pane::Console), SplitSize::FixedSecond(width), FrameRules::new(&limits), revision)
            .fold_second(hidden, tr("Console"))
            .show(ui, |ui, body| {
                for (pane, rect) in body.group_frames::<Pane>() {
                    match pane {
                        Pane::Files => {
                            Stack::new().show_at(ui, rect, |ui, _| file_tree(ui, &lines, &mut opened));
                        }
                        // A folded console is not shown, so its lines leave the accessibility tree with it
                        Pane::Console if hidden => {}
                        Pane::Console => {
                            Stack::new()
                                .header(|ui, _| {
                                    use craft::ui::contract::Pad;
                                    use craft::ui::style::SurfaceKind;

                                    Stack::new().fill_width().surface(SurfaceKind::Raised).pad(Pad::Roomy).show(ui, |ui, _| {
                                        let _ = Text::new(tr("Console")).role(TypeRole::Title).show(ui);
                                    });
                                })
                                .show_at(ui, rect, |ui, _| console(ui, &log));
                        }
                    }
                }
            });

    let export = &mut app.ui.export;
    for event in area.output.pair_size() {
        if let Some(SplitSize::FixedSecond(next)) = event.value() {
            export.console_width = Some(*next);
        }
    }
    // A double click on the divider gives the console its starting width back
    if area.output.reset.is_some() {
        export.console_width = None;
    }
    if let Some(folded) = area.output.fold {
        export.console_hidden = folded;
    }
    for (name, open) in opened {
        if open {
            export.folded_sets.remove(&name);
        } else {
            export.folded_sets.insert(name);
        }
    }
}

/// The file tree: a row per set that folds its files, each file with its size, type and bit depth and its whole
/// path as its tooltip. The folds the user asks for go into `opened` as each set's name and its new state.
fn file_tree(ui: &mut Ui, lines: &Lines<'_>, opened: &mut Vec<(String, bool)>) {
    let columns = vec![
        ColumnSpec::new(NAME, tr("File"), ColumnWidth::Content),
        ColumnSpec::new(SIZE, tr("File size"), ColumnWidth::Content),
        ColumnSpec::new(TYPE, tr("File format"), ColumnWidth::Content),
        ColumnSpec::new(BITS, tr("File bit depth"), ColumnWidth::Content),
    ];
    let out = List::<TreeKey>::new(tr("Files to export")).id_salt("export_tree").select(SelectMode::None).tree(true).header(false).columns(columns).show_items(
        ui,
        lines,
        &mut |key, icx| {
            let Some(line) = lines.lines.get(icx.at).filter(|line| line.key == *key) else { return ListRow::spacer() };
            let Some(set) = lines.sets.get(line.set) else { return ListRow::spacer() };
            match &line.key {
                TreeKey::Set(name) => ListRow::new(name.clone()).depth(0).group(line.open).strong(true).cells(icx.cells()).state(icx.row.clone()),
                TreeKey::Failed(_) => {
                    let error = set.files.as_ref().err().cloned().unwrap_or_default();
                    ListRow::new(error).depth(1).ink(RowInk::Tone).tone(Tone::Bad).cells(icx.cells()).state(icx.row.clone())
                }
                TreeKey::File(_, at) => {
                    let Some(file) = set.files.as_ref().ok().and_then(|files| files.get(*at)) else { return ListRow::spacer() };
                    ListRow::new(file.name.clone())
                        .depth(1)
                        .tooltip(file.path.clone())
                        .cells(icx.cells())
                        .state(icx.row.clone())
                        .cell(SIZE, file.size.clone())
                        .cell(TYPE, file.format.clone())
                        .cell(BITS, file.bits.clone())
                        .cell_tip(SIZE, file.path.clone())
                        .cell_tip(TYPE, file.path.clone())
                        .cell_tip(BITS, file.path.clone())
                }
            }
        },
    );

    for event in &out.events {
        if let CollectionEvent::Open(change) = event
            && let TreeKey::Set(name) = &change.key
        {
            opened.push((name.clone(), change.open));
        }
    }
}

mod console_label {
    use craft::behavior::{Input, Metrics, Proposal, Sense};
    use craft::ui::contract::{Common, Component, Cx, MeasureCx, PaintUi, Role, Show};
    use craft::ui::display::Text;
    use craft::ui::style::{ComponentStyle, StyleCx};
    use egui::{Response, Vec2};

    pub(super) fn wrapped(text: Text) -> impl Show {
        ConsoleLabel { common: Common::new(), text: Some(text) }
    }

    #[derive(Clone, Debug, PartialEq, ComponentStyle)]
    struct ConsoleLabelStyle {
        #[style(metrics)]
        metrics: Metrics,
    }

    /// A wrapped label takes the row's width instead of setting the console's horizontal extent.
    #[derive(craft::ui::contract::Component, craft::ui::contract::Props)]
    struct ConsoleLabel {
        #[common]
        common: Common,
        text: Option<Text>,
    }

    impl Component for ConsoleLabel {
        const ROLE: Role = Role::None;
        const INPUT: Input = Input::Display;
        const PARTS: bool = false;
        const STOPS: bool = false;
        const OVERLAYS: bool = false;
        type Style = ConsoleLabelStyle;
        type Output = Response;

        fn style(_: &StyleCx<'_>, _: ConsoleLabelStyleKey) -> Self::Style {
            ConsoleLabelStyle { metrics: Metrics::new() }
        }

        fn sense(&self) -> Sense {
            // The console row owns selection and focus. The wrapped label only paints.
            Sense::empty()
        }

        fn measure(&mut self, cx: &MeasureCx<'_, Self>) -> Vec2 {
            let Some(text) = &mut self.text else { return Vec2::ZERO };
            let mut size = cx.child("text", text, cx.proposal);
            if matches!(cx.proposal, Proposal::Ideal | Proposal::Min) {
                size.x = 0.0;
            }
            size
        }

        fn paint(&mut self, ui: &mut PaintUi<'_>, cx: &Cx<'_, Self>) {
            if let Some(text) = self.text.take() {
                ui.child("text", cx.content_rect, text);
            }
        }

        fn finish(self, cx: Cx<'_, Self>) -> Self::Output {
            cx.response.clone()
        }
    }
}

/// The console: one row per event, oldest first, following the newest row
fn console(ui: &mut Ui, log: &EventLog<'_>) {
    if log.event(0).is_none() {
        return;
    }
    let _ = EventList::new(tr("Console")).size(craft::theme::ControlSize::Sm).layout(EventListLayout::Console).show_items(ui, log, &mut |_, icx| {
        let Some(event) = log.event(icx.at) else { return ListRow::spacer() };
        let words = icx.words::<EventWords>();
        let words = words.as_ref();
        let message = event.message_with_count(words, icx.format());
        let spans = match &event.strong {
            Some(run) if message == event.message => {
                vec![Span::new(message[..run.start].to_owned()), Span::new(message[run.clone()].to_owned()).strong(), Span::new(message[run.end..].to_owned())]
            }
            _ => vec![Span::new(message)],
        };
        // Wrap the primary label rather than adding a second copy under it. The row keeps the accessible name.
        let text = Text::styled(spans).tone(event.level.tone()).label("");
        let label = console_label::wrapped(text);
        event.console_row(words, icx.format()).label("").label_spans(Vec::new()).role(TypeRole::Body).label_field(label, |_| {})
    });
}

/// Console line `index` as an event: a step is information, a finished export a success, and a texture set's line
/// shows the set's name in the strong weight
pub(super) fn console_event(index: usize, line: &ConsoleLine) -> LogEvent {
    let id = u64::try_from(index).unwrap_or(u64::MAX);
    // The console layout shows neither a source nor a time
    match line {
        ConsoleLine::Step(text) => LogEvent::new(id, EventLevel::Info, "", text.clone(), 0),
        ConsoleLine::Done(text) => LogEvent::new(id, EventLevel::Success, "", text.clone(), 0),
        ConsoleLine::Set(name) => {
            let template = tr("Texture set {set}");
            let (before, after) = template.split_once("{set}").unwrap_or((template, ""));
            // A byte range of the message: the name starts where the text before it ends
            let start = before.len();
            LogEvent::new(id, EventLevel::Info, "", format!("{before}{name}{after}"), 0).strong(start..start + name.len())
        }
    }
}

/// The texts of each file `set` plans: name, size, file type, bit depth and its whole path
pub(super) fn tree_files(set: &ExportSetPlan, directory: &str) -> Vec<TreeFile> {
    let Ok(files) = &set.files else { return Vec::new() };

    let to_text = |output: &serde_json::Value| {
        let file = output.get("file").and_then(serde_json::Value::as_str).unwrap_or_default();
        let format = FileFormat::from_extension(output.get("format").and_then(serde_json::Value::as_str).unwrap_or_default());
        let depth = output.get("bitDepth").and_then(serde_json::Value::as_u64).unwrap_or(8) as u8;
        let dithering = output.get("dithering").and_then(serde_json::Value::as_bool).unwrap_or(false);
        let dimension = |key: &str| output[key].as_u64().unwrap_or_default() as u32;
        let size = (dimension("size"), dimension("height"));
        let source_size = (dimension("sourceSize"), dimension("sourceHeight"));

        TreeFile {
            name: file.to_string(),
            size: super::set_size_label(size, source_size),
            format: format.map_or("", FileFormat::name).to_string(),
            bits: depth_label(format, depth, dithering),
            path: std::path::Path::new(directory).join(file).display().to_string(),
        }
    };
    files.as_array().into_iter().flatten().map(to_text).collect()
}
