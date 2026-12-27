//! What the query finds, as the lines Results draws: an answer card first when
//! the query is a question, then the matching apps (every tile Start holds),
//! the matching quick commands and routines, the matching actions, and the
//! tray's icons last, each ranked as `match_rank` says.

// -- Crate Imports --
use super::Start;
use super::answers::{Answer, Moment, Prefill, answer, colour_answers, moment_answer};
use super::app_faces::shown_face;
use super::app_results::app_entries;
use super::apps::{AppList, StartApp};
use super::commands::{CommandContent, CommandKind};
use super::content::{StartActionEntry, StartWindow};
use super::converter_entry;
use super::icons::IconOf;
use super::match_rank::rank;
use super::start_copy::{
    HEADER_ACTIONS, HEADER_APPS, HEADER_COMMANDS, HEADER_ROUTINES, HEADER_WINDOWS, HINT_RUN,
    HINT_SWITCH, KIND_ACTION, TURNED_OFF, UNREADABLE_STEP,
};
use super::tiles::TileGlyph;
use super::tray_results::{is_tray_icon, tray_lines};
use super::window_results::window_entries;
use crate::config::{StartLayout, TileTarget};
use crate::locale::{Catalog, TextKey, folded_needle};
use crate::ui::copy::not_added_reason;
use crate::ui::widget::QuickAction;

pub(super) const ANSWER_HEIGHT: f32 = 80.0;
pub(super) const FORMAT_HEIGHT: f32 = 32.0;
pub(super) const HEADER_HEIGHT: f32 = 32.0;
pub(super) const ROW_HEIGHT: f32 = 44.0;
pub(super) const CONFIRM_ROW_HEIGHT: f32 = 76.0;

/// What activating an entry does.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum EntryRun {
    Open(TileTarget, String),
    /// A built-in action, with the confirm's question when it asks first.
    Quick(QuickAction, Option<String>),
    /// The converter window, opened on a typed value.
    Converter(Prefill),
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
    /// More words it is found by, below a match of its title.
    pub(super) keywords: String,
    /// A policy turns it off: it shows dimmed, says why, and runs nothing.
    pub(super) off: bool,
}

/// One line of Results.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum ResultLine {
    Answer(Answer),
    /// A colour in one more format, as a compact line under its card, with
    /// the note that qualifies the value, if any.
    Format(Answer, Option<TextKey>),
    Header(TextKey),
    Entry(Entry),
}

impl ResultLine {
    pub(super) fn height(&self) -> f32 {
        match self {
            ResultLine::Answer(_) => ANSWER_HEIGHT,
            ResultLine::Format(..) => FORMAT_HEIGHT,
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
    /// A policy hides Control Panel: its action shows dimmed with why.
    pub(super) control_panel_off: bool,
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
            control_panel_off: self.action_off(QuickAction::ControlPanel).is_some(),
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
        control_panel_off,
    } = *searched;
    let mut lines = Vec::new();
    let timely = moment.and_then(|moment| moment_answer(query, catalog, moment));
    if let Some(found) = timely {
        lines.push(ResultLine::Answer(found));
    } else {
        // A colour answers once per format: the card, then a compact line
        // for each other format. Anything else answers with one card.
        let mut colours = colour_answers(query, catalog).into_iter();
        match colours.next() {
            Some((card, _)) => {
                lines.push(ResultLine::Answer(card));
                lines.extend(colours.map(|(format, note)| ResultLine::Format(format, note)));
            }
            None => lines.extend(answer(query, catalog).map(ResultLine::Answer)),
        }
    }
    let needle = folded_needle(query);
    if needle.is_empty() {
        return lines;
    }
    let answers = lines.len();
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
    let control_panel_action = actions.iter().any(|action| action.action == QuickAction::ControlPanel);
    let app_lines = app_entries(layout, apps, catalog, control_panel_action);
    let mut found_apps = rank(app_lines, &needle, recent);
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
        subtitle: match commands.lacks(command) {
            Some(module) => not_added_reason(module).render(catalog),
            None if command.usable => command.line.clone(),
            None => catalog.text(UNREADABLE_STEP).to_owned(),
        },
        hint: HINT_RUN,
        glyph: TileGlyph::Glyph(commands.glyph(command)),
        matched: (0, 0),
        run: EntryRun::Command(command.target.clone()),
        icon: None,
        app: None,
        record: None,
        keywords: String::new(),
        off: commands.lacks(command).is_some(),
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
    let action_entries = actions.iter().filter(|action| !is_tray_icon(action)).map(|action| {
        let off = control_panel_off && action.action == QuickAction::ControlPanel;
        Entry {
            title: action.label.clone(),
            subtitle: match &action.note {
                Some(note) if !off => note.clone(),
                _ => catalog.text(if off { TURNED_OFF } else { KIND_ACTION }).to_owned(),
            },
            hint: HINT_RUN,
            glyph: TileGlyph::Glyph(action_glyph(action.action)),
            matched: (0, 0),
            run: EntryRun::Quick(action.action, action.confirm.clone()),
            icon: None,
            app: None,
            record: None,
            keywords: action.keywords.clone(),
            off,
        }
    });
    let found_actions = rank(action_entries.collect(), &needle, recent);
    if !found_actions.is_empty() {
        lines.push(ResultLine::Header(HEADER_ACTIONS));
        lines.extend(found_actions.into_iter().map(ResultLine::Entry));
    }
    lines.extend(tray_lines(actions, &needle, recent, catalog));
    converter_entry::arrange(&mut lines, answers, (query, &needle), catalog);
    lines
}

/// Whether an entry runs a routine.
fn is_routine(commands: &CommandContent, entry: &Entry) -> bool {
    matches!(&entry.run, EntryRun::Command(target)
        if commands.find(target).is_some_and(|command| command.kind == CommandKind::Routine))
}

pub(in crate::ui) use crate::ui::glyphs::action_glyph;
