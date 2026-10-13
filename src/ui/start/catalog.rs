//! What the query finds, as the lines Results draws: an answer card first when
//! the query is a question, then the matching apps (every tile Start holds),
//! the matching quick commands and routines, the matching actions, and the
//! tray's icons last, each ranked as `match_rank` says.

// -- Crate Imports --
use super::Start;
use super::answers::{Answer, Moment, answer, moment_answer};
use super::app_faces::shown_face;
use super::apps::{AppList, StartApp};
use super::commands::{CommandContent, CommandKind};
use super::content::{StartActionEntry, StartWindow};
use super::icons::{IconOf, tile_icon};
use super::match_rank::rank;
use super::start_copy::{
    HEADER_ACTIONS, HEADER_APPS, HEADER_COMMANDS, HEADER_ROUTINES, HEADER_WINDOWS, HINT_OPEN,
    HINT_RUN, HINT_SWITCH, KIND_ACTION, KIND_APP, KIND_LAUNCHER, UNREADABLE_STEP,
};
use super::tiles::{TileGlyph, tile_glyph};
use super::tray_results::{is_tray_icon, tray_lines};
use super::window_results::window_entries;
use crate::config::{StartItem, StartLayout, StartTile, TileTarget};
use crate::locale::{Catalog, TextKey, folded_needle};
use crate::ui::widget::QuickAction;

pub(super) const ANSWER_HEIGHT: f32 = 80.0;
pub(super) const HEADER_HEIGHT: f32 = 32.0;
pub(super) const ROW_HEIGHT: f32 = 44.0;
pub(super) const CONFIRM_ROW_HEIGHT: f32 = 76.0;

/// What activating an entry does.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum EntryRun {
    Open(TileTarget, String),
    /// A built-in action, with the confirm's question when it asks first.
    Quick(QuickAction, Option<String>),
    /// A quick command or a routine, by its target.
    Command(TileTarget),
    /// Switch to an open window.
    SwitchTo(u64),
    /// Launch an open app again.
    NewWindow(u64),
}

/// One matching entry.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Entry {
    pub(super) title: String,
    pub(super) subtitle: String,
    pub(super) hint: TextKey,
    pub(super) glyph: TileGlyph,
    /// The matched run of the title, in bytes.
    pub(super) matched: (usize, usize),
    pub(super) run: EntryRun,
    pub(super) icon: Option<IconOf>,
    /// The installed app it is, for its menu: pin, its file's folder, elevated.
    pub(super) app: Option<Box<StartApp>>,
    /// The tile it comes from, when it is one.
    pub(super) record: Option<String>,
}

/// One line of Results.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum ResultLine {
    Answer(Answer),
    Header(TextKey),
    Entry(Entry),
}

impl ResultLine {
    pub(super) fn height(&self) -> f32 {
        match self {
            ResultLine::Answer(_) => ANSWER_HEIGHT,
            ResultLine::Header(_) => HEADER_HEIGHT,
            ResultLine::Entry(_) => ROW_HEIGHT,
        }
    }

    pub(super) fn is_selectable(&self) -> bool {
        !matches!(self, ResultLine::Header(_))
    }
}

/// What Start searches through for a query, and the language it words
/// results in.
pub(super) struct Searched<'a> {
    pub(super) layout: &'a StartLayout,
    pub(super) apps: &'a AppList,
    pub(super) actions: &'a [StartActionEntry],
    pub(super) commands: &'a CommandContent,
    pub(super) windows: &'a [StartWindow],
    pub(super) catalog: &'a Catalog,
    /// The sources date and time answers read, once Start has opened.
    pub(super) moment: Option<Moment<'a>>,
}

impl Start {
    /// What this open of Start searches through.
    pub(super) fn searched(&self) -> Searched<'_> {
        Searched {
            layout: &self.layout,
            apps: &self.apps,
            actions: &self.actions,
            commands: &self.runs.commands,
            windows: &self.windows,
            catalog: self.catalog,
            moment: self.answer_sources.as_ref().map(Moment::now),
        }
    }
}

/// The lines for `query`.
pub(super) fn find(query: &str, searched: &Searched<'_>) -> Vec<ResultLine> {
    let Searched {
        layout,
        apps,
        actions,
        commands,
        windows,
        catalog,
        moment,
    } = *searched;
    let mut lines = Vec::new();
    let timely = moment.and_then(|moment| moment_answer(query, catalog, moment));
    if let Some(found) = timely.or_else(|| answer(query, catalog)) {
        lines.push(ResultLine::Answer(found));
    }
    let needle = folded_needle(query);
    if needle.is_empty() {
        return lines;
    }
    let recent = &commands.recent;
    let mut found_windows = window_entries(windows, &needle, catalog);
    for entry in &mut found_windows {
        let (icon, glyph) = shown_face(&layout.app_icons, entry.icon.take(), entry.glyph);
        entry.icon = icon;
        entry.glyph = glyph;
    }
    if !found_windows.is_empty() {
        lines.push(ResultLine::Header(HEADER_WINDOWS));
        lines.extend(found_windows.into_iter().map(ResultLine::Entry));
    }
    let mut found_apps = rank(app_entries(layout, apps, catalog), &needle, recent);
    for entry in &mut found_apps {
        let running = windows.iter().any(|window| {
            matches!(&entry.run, EntryRun::Open(target, _) if window.targets.contains(target))
        });
        if running {
            entry.hint = HINT_SWITCH;
        }
    }
    if !found_apps.is_empty() {
        lines.push(ResultLine::Header(HEADER_APPS));
        lines.extend(found_apps.into_iter().map(ResultLine::Entry));
    }
    let command_entries = commands.commands.iter().map(|command| Entry {
        title: command.name.clone(),
        subtitle: if command.usable {
            command.line.clone()
        } else {
            catalog.text(UNREADABLE_STEP).to_owned()
        },
        hint: HINT_RUN,
        glyph: TileGlyph::Glyph(command.kind.glyph()),
        matched: (0, 0),
        run: EntryRun::Command(command.target.clone()),
        icon: None,
        app: None,
        record: None,
    });
    let found_commands = rank(command_entries.collect(), &needle, recent);
    if !found_commands.is_empty() {
        let header = if found_commands
            .iter()
            .all(|entry| is_routine(commands, entry))
        {
            HEADER_ROUTINES
        } else {
            HEADER_COMMANDS
        };
        lines.push(ResultLine::Header(header));
        lines.extend(found_commands.into_iter().map(ResultLine::Entry));
    }
    let action_entries = actions.iter().filter(|action| !is_tray_icon(action)).map(|action| Entry {
        title: action.label.clone(),
        subtitle: catalog.text(KIND_ACTION).to_owned(),
        hint: HINT_RUN,
        glyph: TileGlyph::Glyph(action_glyph(action.action)),
        matched: (0, 0),
        run: EntryRun::Quick(action.action, action.confirm.clone()),
        icon: None,
        app: None,
        record: None,
    });
    let found_actions = rank(action_entries.collect(), &needle, recent);
    if !found_actions.is_empty() {
        lines.push(ResultLine::Header(HEADER_ACTIONS));
        lines.extend(found_actions.into_iter().map(ResultLine::Entry));
    }
    lines.extend(tray_lines(actions, &needle, recent, catalog));
    lines
}

/// Every runnable tile, once, then every installed app no tile opens. A
/// pinned app comes first within its rank.
fn app_entries(layout: &StartLayout, apps: &AppList, catalog: &Catalog) -> Vec<Entry> {
    let text = |key| catalog.text(key).to_owned();
    let mut entries: Vec<Entry> = Vec::new();
    let mut add = |tile: &StartTile| {
        let Some(target) = &tile.target else {
            return;
        };
        let subtitle = match target {
            TileTarget::App(_) => text(KIND_APP),
            TileTarget::Path(path) => path.clone(),
            TileTarget::Url(url) => url.clone(),
            TileTarget::Launcher(_) => text(KIND_LAUNCHER),
            TileTarget::Builtin(_) => text(KIND_ACTION),
            TileTarget::Command(_) | TileTarget::Routine(_) => return,
        };
        let duplicate = entries.iter().any(|entry| {
            entry.title == tile.label
                && entry.run == EntryRun::Open(target.clone(), tile.label.clone())
        });
        if !duplicate {
            entries.push(Entry {
                title: tile.label.clone(),
                subtitle,
                hint: HINT_OPEN,
                glyph: tile_glyph(tile),
                matched: (0, 0),
                run: EntryRun::Open(target.clone(), tile.label.clone()),
                record: tile.record.clone(),
                icon: tile_icon(tile),
                app: match target {
                    TileTarget::App(name) => apps
                        .apps
                        .iter()
                        .find(|app| app.parsing_name.eq_ignore_ascii_case(name))
                        .cloned()
                        .map(Box::new),
                    _ => None,
                },
            });
        }
    };
    for page in &layout.pages {
        for item in &page.items {
            match item {
                StartItem::Tile(tile) => add(tile),
                StartItem::Folder { tiles, .. } => tiles.iter().for_each(&mut add),
            }
        }
    }
    for app in &apps.apps {
        let target = app.target();
        let pinned = entries
            .iter()
            .any(|entry| matches!(&entry.run, EntryRun::Open(opened, _) if *opened == target));
        if !pinned {
            entries.push(Entry {
                title: app.name.clone(),
                subtitle: text(KIND_APP),
                hint: HINT_OPEN,
                glyph: tile_glyph(&StartTile {
                    size: crate::config::TileSize::Medium,
                    label: app.name.clone(),
                    target: Some(target.clone()),
                    locked: false,
                    record: None,
                    label_from_app: false,
                    default_name: None,
                    target_path: None,
                    appearance: Default::default(),
                }),
                matched: (0, 0),
                run: EntryRun::Open(target.clone(), app.name.clone()),
                record: None,
                icon: Some(IconOf::App(app.parsing_name.clone())),
                app: Some(Box::new(app.clone())),
            });
        }
    }
    for entry in &mut entries {
        let (icon, glyph) = shown_face(&layout.app_icons, entry.icon.take(), entry.glyph);
        entry.icon = icon;
        entry.glyph = glyph;
    }
    entries
}

/// Whether an entry runs a routine.
fn is_routine(commands: &CommandContent, entry: &Entry) -> bool {
    matches!(&entry.run, EntryRun::Command(target)
        if commands.find(target).is_some_and(|command| command.kind == CommandKind::Routine))
}

pub(in crate::ui) use crate::ui::glyphs::action_glyph;
