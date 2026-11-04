//! The side panel list's edits in Settings > Start: the tools its focused
//! line shows (Show as an icon or with its name, Move up and down, Remove),
//! a line dragged, an entry from a cascade of "+ Add" (opened and closed
//! here), and an icon row or a divider put at the end. Each
//! is one step on the list `settings.ini` holds, made as Start makes it; the
//! focus lands on what moved or came, scrolled into view, and a refusal is
//! said under the list. Nothing changes while `config.ini` sets the panel.

// -- Crate Imports --
use super::SettingsView;
use super::band_menu::{cascade_height, offered};
use super::band_model::{BandCascade, BandChoice, BandLine, band_lines};
use super::copy;
use super::outcome::{SettingsAction, SettingsOutcome};
use super::rows::RowId;
use super::target::Target;
use crate::config::{BandEntry, Edit, SideDone, SideEdit, SideItem, SideRefusal, apply_side_edit};
use crate::locale::TextKey;
use crate::render::Glyph;
use crate::ui::copy::Phrase;
use crate::ui::glyphs::{glyph_edit, glyph_tools, side_glyphs};
use crate::ui::{RecordOpen, RecordRequest};

/// A tool of the list's focused line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum BandTool {
    AsIcon,
    WithName,
    Up,
    Down,
    Remove,
}

/// An item that holds no action, as "+ Add" puts one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum EmptyItem {
    IconRow,
    Divider,
}

/// Where the focus lands once an edit is made.
enum Landing {
    /// The item at this place, or its icon.
    Place(usize, Option<usize>),
    /// The line of `entry`: as an icon in a row, or with its name.
    Entry(BandEntry, bool),
    /// The line at this place, or the last one.
    Line(usize),
}

impl BandTool {
    pub(in crate::ui) fn glyph(self) -> &'static Glyph {
        match self {
            BandTool::AsIcon => &side_glyphs::ICON_ROW,
            BandTool::WithName | BandTool::Down => &glyph_tools::CHEVRON_DOWN,
            BandTool::Up => &glyph_tools::CHEVRON_UP,
            BandTool::Remove => &glyph_edit::CLOSE,
        }
    }

    /// Its name on `line`.
    pub(in crate::ui) fn name(self, line: &BandLine) -> TextKey {
        match (self, line) {
            (BandTool::AsIcon, _) => copy::BAND_SHOW_AS_ICON,
            (BandTool::WithName, _) => copy::BAND_SHOW_WITH_NAME,
            (BandTool::Up, _) => copy::BAND_MOVE_UP,
            (BandTool::Down, _) => copy::BAND_MOVE_DOWN,
            (BandTool::Remove, BandLine::IconRow { .. }) => copy::BAND_REMOVE_ICON_ROW,
            (BandTool::Remove, BandLine::Divider { .. }) => copy::BAND_REMOVE_DIVIDER,
            (BandTool::Remove, _) => copy::BAND_REMOVE,
        }
    }
}

/// The tools `line` shows while it has the focus, left to right.
pub(in crate::ui) fn line_tools(line: &BandLine) -> &'static [BandTool] {
    match line {
        BandLine::Action { .. } => &[BandTool::AsIcon, BandTool::Up, BandTool::Down, BandTool::Remove],
        BandLine::IconRow { .. } | BandLine::Divider { .. } => &[BandTool::Up, BandTool::Down, BandTool::Remove],
        BandLine::Icon { .. } => &[BandTool::WithName, BandTool::Remove],
        BandLine::Unreadable(_) => &[],
    }
}

/// A chip that only names `entry`, for finding lines.
fn bare_chip(entry: &BandEntry) -> BandChoice {
    BandChoice {
        entry: entry.clone(),
        label: String::new(),
        copy_label: None,
        item: None,
    }
}

/// The line `landing` names among `lines`.
fn landing_line(lines: &[BandLine], landing: &Landing) -> Option<usize> {
    match landing {
        Landing::Place(index, entry) => lines.iter().position(|line| line.place() == Some((*index, *entry))),
        Landing::Entry(held, icon) => lines.iter().position(|line| match line {
            BandLine::Icon { choice, .. } => *icon && choice.entry == *held,
            BandLine::Action { choice, .. } => !*icon && choice.entry == *held,
            _ => false,
        }),
        Landing::Line(line) => lines.len().checked_sub(1).map(|last| (*line).min(last)),
    }
}

impl SettingsView {
    /// Use `tool` on the list's line `line`.
    pub(in crate::ui) fn use_band_tool(&mut self, line: usize, tool: BandTool) -> SettingsOutcome {
        let Some(shown) = self.model.band.get(line).cloned() else {
            return SettingsOutcome::unchanged();
        };
        let (Some((index, icon)), entry) = (shown.place(), shown.choice().map(|choice| choice.entry.clone())) else {
            return SettingsOutcome::unchanged();
        };
        let (edit, landing) = match (tool, icon, entry) {
            (BandTool::AsIcon, None, Some(entry)) => (SideEdit::ShowAsIcon { index }, Landing::Entry(entry, true)),
            (BandTool::WithName, Some(at), Some(entry)) => {
                (SideEdit::ShowWithName { index, entry: at }, Landing::Entry(entry, false))
            }
            (BandTool::Up, None, _) if index > 0 => {
                (SideEdit::Move { from: index, to: index - 1 }, Landing::Place(index - 1, None))
            }
            (BandTool::Down, None, _) => (SideEdit::Move { from: index, to: index + 1 }, Landing::Place(index + 1, None)),
            (BandTool::Up, Some(at), _) if at > 0 => {
                (SideEdit::MoveIcon { index, from: at, to: at - 1 }, Landing::Place(index, Some(at - 1)))
            }
            (BandTool::Down, Some(at), _) => {
                (SideEdit::MoveIcon { index, from: at, to: at + 1 }, Landing::Place(index, Some(at + 1)))
            }
            (BandTool::Remove, None, _) => (SideEdit::Remove { index }, Landing::Line(line)),
            (BandTool::Remove, Some(at), _) => (SideEdit::RemoveIcon { index, entry: at }, Landing::Line(line)),
            _ => return SettingsOutcome::unchanged(),
        };
        self.edit_band(&edit, landing)
    }

    /// The item on the line `from`, let go on the line `onto`: an action
    /// over an icon row joins it, before the icon under it; anything else
    /// takes the place of the item under it.
    pub(in crate::ui) fn drop_band_line(&mut self, from: usize, onto: usize) -> SettingsOutcome {
        let (Some(lifted), Some(under)) = (self.model.band.get(from).cloned(), self.model.band.get(onto).cloned()) else {
            return SettingsOutcome::unchanged();
        };
        let (Some((index, None)), Some((to, icon))) = (lifted.place(), under.place()) else {
            return SettingsOutcome::unchanged();
        };
        match (lifted, under) {
            (BandLine::Action { choice, .. }, BandLine::IconRow { .. } | BandLine::Icon { .. }) => {
                let edit = SideEdit::IntoRow { from: index, row: to, position: icon.unwrap_or(usize::MAX) };
                self.edit_band(&edit, Landing::Entry(choice.entry, true))
            }
            _ => self.edit_band(&SideEdit::Move { from: index, to }, Landing::Place(to, None)),
        }
    }

    /// Open `cascade` beside "+ Add", or close it when it is open. Opened
    /// from the keyboard, the focus goes to its first row.
    pub(in crate::ui) fn toggle_band_cascade(&mut self, cascade: BandCascade) -> SettingsOutcome {
        if cascade_height(&self.model, cascade).is_none() {
            return SettingsOutcome::unchanged();
        }
        if self.band.cascade == Some(cascade) {
            self.band.cascade = None;
            return SettingsOutcome::redraw(true);
        }
        self.band.cascade = Some(cascade);
        if self.focus_visible {
            let first = offered(&self.model, cascade).first().map(|(index, _)| Target::BandChoice(*index));
            self.focus = Some(first.unwrap_or(Target::BandNew(cascade)));
        }
        SettingsOutcome::redraw(true)
    }

    /// The cascade a row of an open cascade belongs to.
    pub(in crate::ui) fn cascade_of(&self, target: Target) -> Option<BandCascade> {
        match target {
            Target::BandChoice(index) => self.model.band_choices.get(index).map(|offer| offer.cascade),
            Target::BandNew(cascade) => Some(cascade),
            _ => None,
        }
    }

    /// Make a new quick command or routine in the editor window; once it is
    /// written, it lands at the panel's end.
    pub(in crate::ui) fn new_band_record(&mut self, cascade: BandCascade) -> SettingsOutcome {
        self.close_band_menu();
        let open = match cascade {
            BandCascade::Routines => RecordOpen::NewRoutine,
            _ => RecordOpen::NewCommand,
        };
        let request = RecordRequest { to_side: true, ..RecordRequest::of(open) };
        SettingsOutcome::action(SettingsAction::OpenRecord(request))
    }

    /// Put the entry "+ Add" offers at `offer` at the panel's end.
    pub(in crate::ui) fn add_band_entry(&mut self, offer: usize) -> SettingsOutcome {
        let Some(offer) = self.model.band_choices.get(offer).cloned() else {
            return SettingsOutcome::unchanged();
        };
        self.close_band_menu();
        let at = self.model.settings.start_side_items.len();
        let edit = SideEdit::Insert { at, item: SideItem::offered(offer.choice.entry) };
        self.edit_band(&edit, Landing::Line(usize::MAX))
    }

    /// Put an icon row or a divider at the panel's end.
    pub(in crate::ui) fn add_band_empty(&mut self, item: EmptyItem) -> SettingsOutcome {
        self.close_band_menu();
        let item = match item {
            EmptyItem::IconRow => SideItem::Icons(Vec::new()),
            EmptyItem::Divider => SideItem::Divider,
        };
        let at = self.model.settings.start_side_items.len();
        self.edit_band(&SideEdit::Insert { at, item }, Landing::Line(usize::MAX))
    }

    /// Make `edit` as one step, the focus landing on `landing`; a refusal is
    /// said under the list. A removal is said with its Undo.
    fn edit_band(&mut self, edit: &SideEdit, landing: Landing) -> SettingsOutcome {
        if self.band_locked() {
            return SettingsOutcome::unchanged();
        }
        let edited = match apply_side_edit(&self.model.settings.start_side_items, &|_| true, edit) {
            Ok(edited) => edited,
            Err(SideRefusal::Unchanged) => return SettingsOutcome::unchanged(),
            Err(refusal) => {
                let words = match refusal {
                    SideRefusal::RowFull => copy::BAND_ROW_FULL,
                    SideRefusal::Held => copy::BAND_HELD,
                    SideRefusal::Launcher => copy::BAND_LAUNCHER,
                    SideRefusal::EndsSession => copy::BAND_ENDS_SESSION,
                    SideRefusal::PanelFull | SideRefusal::Unchanged => copy::BAND_PANEL_FULL,
                };
                self.note = Some((RowId::Band, Phrase::new(words)));
                return SettingsOutcome::redraw(true);
            }
        };
        if self.note.as_ref().is_some_and(|(row, _)| *row == RowId::Band) {
            self.note = None;
        }
        let lines = band_lines(&edited.items, &bare_chip);
        self.focus = Some(landing_line(&lines, &landing).map_or(Target::BandAdd, Target::BandRow));
        self.band.reveal = true;
        let announce = matches!(edited.done, SideDone::Removed(_) | SideDone::RemovedRow(_) | SideDone::RemovedDivider);
        SettingsOutcome::action(SettingsAction::Commit {
            label: self.band_step(&edited.done),
            edits: vec![Edit::SideItems(edited.items)],
            coalesce: None,
            announce,
        })
    }

    /// The step `done` makes, naming its entry as the list or "+ Add" shows it.
    fn band_step(&self, done: &SideDone) -> Phrase {
        let named = |key, entry: &BandEntry| {
            let shown = self.model.band.iter().filter_map(BandLine::choice);
            let offered = self.model.band_choices.iter().map(|offer| &offer.choice);
            match shown.chain(offered).find(|choice| choice.entry == *entry) {
                Some(choice) => choice.named_in(Phrase::new(key)),
                None => Phrase::new(key).with("chip", entry.text()),
            }
        };
        match done {
            SideDone::Added(entry) => named(copy::STEP_BAND_ADDED, entry),
            SideDone::Removed(entry) => named(copy::STEP_BAND_REMOVED, entry),
            SideDone::Moved(Some(entry)) => named(copy::STEP_BAND_MOVED, entry),
            SideDone::AsIcon(entry) => named(copy::STEP_BAND_AS_ICON, entry),
            SideDone::WithName(entry) => named(copy::STEP_BAND_WITH_NAME, entry),
            SideDone::AddedRow => Phrase::new(copy::STEP_ICON_ROW_ADDED),
            SideDone::AddedDivider => Phrase::new(copy::STEP_DIVIDER_ADDED),
            SideDone::RemovedRow(_) => Phrase::new(copy::STEP_ICON_ROW_REMOVED),
            SideDone::RemovedDivider => Phrase::new(copy::STEP_DIVIDER_REMOVED),
            SideDone::MovedRow => Phrase::new(copy::STEP_ICON_ROW_MOVED),
            SideDone::Moved(None) => Phrase::new(copy::STEP_DIVIDER_MOVED),
        }
    }
}
