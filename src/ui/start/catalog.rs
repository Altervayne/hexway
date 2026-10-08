//! What the query finds, as the lines Results draws: an answer card first when
//! the query is a question, then the matching apps (every tile Start holds),
//! the matching quick commands and routines, and the matching actions, each
//! ranked as `match_rank` says.

// -- Crate Imports --
use super::answers::{Answer, answer};
use super::apps::{AppList, StartApp};
use super::commands::{CommandContent, CommandKind};
use super::content::{StartActionEntry, StartWindow};
use super::icons::{IconOf, tile_icon};
use super::match_rank::rank;
use super::tiles::{TileGlyph, tile_glyph};
use super::window_results::window_entries;
use crate::config::{StartItem, StartLayout, StartTile, TileTarget};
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
    pub(super) hint: &'static str,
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
    Header(&'static str),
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

/// The lines for `query`.
pub(super) fn find(
    query: &str,
    layout: &StartLayout,
    apps: &AppList,
    actions: &[StartActionEntry],
    commands: &CommandContent,
    windows: &[StartWindow],
) -> Vec<ResultLine> {
    let mut lines = Vec::new();
    if let Some(found) = answer(query) {
        lines.push(ResultLine::Answer(found));
    }
    let needle: Vec<char> = query.trim().chars().flat_map(char::to_lowercase).collect();
    if needle.is_empty() {
        return lines;
    }
    let recent = &commands.recent;
    let found_windows = window_entries(windows, &needle);
    if !found_windows.is_empty() {
        lines.push(ResultLine::Header("Windows"));
        lines.extend(found_windows.into_iter().map(ResultLine::Entry));
    }
    let mut found_apps = rank(app_entries(layout, apps), &needle, recent);
    for entry in &mut found_apps {
        let running = windows.iter().any(|window| {
            matches!(&entry.run, EntryRun::Open(target, _) if window.targets.contains(target))
        });
        if running {
            entry.hint = "Switch";
        }
    }
    if !found_apps.is_empty() {
        lines.push(ResultLine::Header("Apps"));
        lines.extend(found_apps.into_iter().map(ResultLine::Entry));
    }
    let command_entries = commands.commands.iter().map(|command| Entry {
        title: command.name.clone(),
        subtitle: if command.usable {
            command.line.clone()
        } else {
            "A step cannot be read, so it does not run".to_owned()
        },
        hint: "Run",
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
            "Routines"
        } else {
            "Commands"
        };
        lines.push(ResultLine::Header(header));
        lines.extend(found_commands.into_iter().map(ResultLine::Entry));
    }
    let action_entries = actions.iter().map(|action| Entry {
        title: action.label.clone(),
        subtitle: "Hexway action".to_owned(),
        hint: "Run",
        glyph: TileGlyph::Glyph(action_glyph(action.action)),
        matched: (0, 0),
        run: EntryRun::Quick(action.action, action.confirm.clone()),
        icon: None,
        app: None,
        record: None,
    });
    let found_actions = rank(action_entries.collect(), &needle, recent);
    if !found_actions.is_empty() {
        lines.push(ResultLine::Header("Actions"));
        lines.extend(found_actions.into_iter().map(ResultLine::Entry));
    }
    lines
}

/// Every runnable tile, once, then every installed app no tile opens. A
/// pinned app comes first within its rank.
fn app_entries(layout: &StartLayout, apps: &AppList) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut add = |tile: &StartTile| {
        let Some(target) = &tile.target else {
            return;
        };
        let subtitle = match target {
            TileTarget::App(_) => "App".to_owned(),
            TileTarget::Path(path) => path.clone(),
            TileTarget::Url(url) => url.clone(),
            TileTarget::Launcher(_) => "Launcher in config.ini".to_owned(),
            TileTarget::Builtin(_) => "Hexway action".to_owned(),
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
                hint: "Open",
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
                subtitle: "App".to_owned(),
                hint: "Open",
                glyph: tile_glyph(&StartTile {
                    size: crate::config::TileSize::Medium,
                    label: app.name.clone(),
                    target: Some(target.clone()),
                    locked: false,
                    record: None,
                    label_from_app: false,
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
    entries
}

/// Whether an entry runs a routine.
fn is_routine(commands: &CommandContent, entry: &Entry) -> bool {
    matches!(&entry.run, EntryRun::Command(target)
        if commands.find(target).is_some_and(|command| command.kind == CommandKind::Routine))
}

/// The glyph a built-in action shows.
pub(super) fn action_glyph(action: QuickAction) -> &'static crate::render::Glyph {
    use crate::ui::glyphs::glyph_set;
    match action {
        QuickAction::Lock => &glyph_set::LOCK,
        QuickAction::ShowDesktop => &glyph_set::DESKTOP,
        QuickAction::Snip => &glyph_set::SNIP,
        QuickAction::OpenSettings => &glyph_set::SETTINGS,
        QuickAction::SignOut => &glyph_set::SIGN_OUT,
        QuickAction::Restart => &glyph_set::RESTART,
        QuickAction::ShutDown => &glyph_set::POWER,
        QuickAction::OpenHexwayConfig => &glyph_set::PAGE,
        QuickAction::ApplyPreset(_) | QuickAction::SetBarForm(_) | QuickAction::SetBarStyle(_) => {
            &glyph_set::APPS
        }
    }
}
