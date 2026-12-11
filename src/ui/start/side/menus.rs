//! The side panel's menus. An item's own: what its target offers as a tile
//! (Run or Open, its file's folder, Stop routine while it runs, its editor,
//! Terminal (admin)),
//! then Rename for a quick command or routine, Pin to Start, Show as an icon
//! or Show with its name, Move up and Move down, Remove from the side panel,
//! and edit mode; an icon row with no icons and a divider offer the moves
//! and their removal. The panel's own menu puts it on the other side of
//! Start, off with where it is set while `config.ini` sets the side. Edit
//! mode's "+ Add" opens up from the foot line: an app from All apps, a file
//! or a folder by the Open dialog, four cascades (Places and Tools, less what
//! the panel holds; the quick commands and the routines, a new one at their
//! foot, which lands at the panel's end once written), then an icon row and
//! a divider. While `config.ini` sets the panel only what runs is offered.

// -- Crate Imports --
use super::edit::SideLanding;
use crate::config::{BandEntry, PanelSide, SideEdit, SideItem, TileTarget};
use crate::ui::start::account::OffReason;
use crate::ui::start::account::account_words::off_note;
use crate::ui::start::commands::{SideList, SideSlot, SideTarget};
use crate::ui::start::edit::{MenuAction, MenuRow, NameSubject};
use crate::ui::start::start_copy::{
    DIVIDER, ICON_ROW, MOVE_DOWN, MOVE_UP, PLACES, PUT_LEFT, PUT_RIGHT, QUICK_COMMAND, REMOVE_DIVIDER,
    REMOVE_ICON_ROW, ROUTINE, SHOW_AS_ICON, SHOW_WITH_NAME, TOOLS,
};
use crate::ui::start::start_menu_copy::{
    ADD_APP, ADD_FILE, ADD_FOLDER, NEW_QUICK_COMMAND, NEW_ROUTINE, OPEN, PIN_TO_START, REMOVE_FROM_SIDE, RENAME,
    SET_IN_START_SECTION,
};
use crate::ui::start::{
    CommandKind, Creation, PathKind, SideAction, Start, StartAction, StartOutcome, StartRun, Target,
};
use crate::render::LogicalPoint;
use crate::ui::copy::builtin_name;
use crate::ui::glyphs::{glyph_edit, glyph_set, glyph_tools, place_glyphs, side_glyphs};
use crate::ui::widget::QuickAction;

impl Start {
    /// An item's own menu, or an icon's.
    pub(in crate::ui::start) fn side_item_rows(&self, control: Target) -> Vec<MenuRow> {
        let target = self.side_target(control);
        let face = target.as_ref().and_then(|target| self.side_face(target));
        let mut rows = match (&target, &face) {
            (Some(side @ SideTarget::Command(command)), Some(face)) if !face.off => {
                let mut rows = self.record_rows(command, MenuAction::Activate(control));
                rows.splice(1..1, self.side_location_row(side));
                rows
            }
            (Some(SideTarget::Action { action, .. }), Some(face)) if !face.off => {
                let mut rows = vec![MenuRow::new(self.text(OPEN), Some(&glyph_edit::EXTERNAL), MenuAction::Activate(control))];
                if *action == QuickAction::Terminal {
                    let admin = QuickAction::TerminalAdmin;
                    let label = self.catalog.text(builtin_name("terminal_admin").unwrap_or(OPEN));
                    let run = MenuAction::Run(StartRun::Quick(admin));
                    rows.push(MenuRow::new(label, Some(crate::ui::start::action_glyph(admin)), run));
                }
                rows
            }
            _ => Vec::new(),
        };
        rows.iter_mut().for_each(|row| row.separated = false);
        let first_own = rows.len();
        if let (Some(SideTarget::Command(command)), Some(face)) = (&target, &face) {
            let subject = NameSubject::Side { target: command.clone(), control };
            let rename = (!face.off).then_some(MenuAction::Rename(subject));
            rows.push(MenuRow::maybe(self.text(RENAME), Some(&glyph_edit::PENCIL), rename));
        }
        if target.is_some() {
            let (index, entry) = side_place(control);
            let pin = StartAction::SidePanel(SideAction::Pin { index, entry, page: self.page, cell: None });
            rows.push(MenuRow::new(self.text(PIN_TO_START), Some(&glyph_edit::PIN), MenuAction::Request(pin)));
        }
        rows.extend(self.side_edit_rows(control));
        if let Some(own) = rows.get_mut(first_own) {
            own.separated = first_own > 0;
        }
        rows.push(self.edit_mode_row().separated());
        rows
    }

    /// The rows that change an item's place in the panel: as an icon or with
    /// its name, up and down, and its removal; none while `config.ini` sets
    /// the panel.
    fn side_edit_rows(&self, control: Target) -> Vec<MenuRow> {
        if self.runs.commands.side_locked {
            return Vec::new();
        }
        let (index, entry) = side_place(control);
        // The keyboard's focus follows an item it moved.
        let follow = |landing: SideLanding| (self.focus == Some(control)).then_some(landing);
        let side = |edit: SideEdit, landing: Option<SideLanding>| MenuAction::Side { edit, landing };
        let mut rows = Vec::new();
        match (self.runs.commands.side.get(index), entry) {
            (Some(SideSlot::Action(_)), None) => rows.push(MenuRow::new(
                self.text(SHOW_AS_ICON),
                Some(&side_glyphs::ICON_ROW),
                side(SideEdit::ShowAsIcon { index }, None),
            )),
            (Some(SideSlot::Icons(_)), Some(entry)) => rows.push(MenuRow::new(
                self.text(SHOW_WITH_NAME),
                None,
                side(SideEdit::ShowWithName { index, entry }, None),
            )),
            _ => {}
        }
        let count = self.runs.commands.side.len();
        let up = index.checked_sub(1).map(|to| side(SideEdit::Move { from: index, to }, follow(SideLanding::Place(to))));
        let down = (index + 1 < count).then(|| {
            side(SideEdit::Move { from: index, to: index + 1 }, follow(SideLanding::Place(index + 1)))
        });
        rows.push(MenuRow::maybe(self.text(MOVE_UP), Some(&glyph_tools::CHEVRON_UP), up));
        rows.push(MenuRow::maybe(self.text(MOVE_DOWN), Some(&glyph_tools::CHEVRON_DOWN), down));
        let (label, edit) = match (self.runs.commands.side.get(index), entry) {
            (_, Some(entry)) => (REMOVE_FROM_SIDE, SideEdit::RemoveIcon { index, entry }),
            (Some(SideSlot::Divider), None) => (REMOVE_DIVIDER, SideEdit::Remove { index }),
            (Some(SideSlot::Icons(_)), None) => (REMOVE_ICON_ROW, SideEdit::Remove { index }),
            _ => (REMOVE_FROM_SIDE, SideEdit::Remove { index }),
        };
        let landing = match entry {
            Some(entry) => follow(SideLanding::Icon(index, entry)),
            None => follow(SideLanding::Place(index)),
        };
        rows.push(MenuRow::new(self.text(label), Some(&glyph_edit::CLOSE), side(edit, landing)));
        rows
    }

    /// The panel's own menu: the other side of Start, off with where it is
    /// set while `config.ini` sets the side, and edit mode.
    pub(in crate::ui::start) fn side_panel_rows(&self) -> Vec<MenuRow> {
        let (label, glyph, side) = match self.side {
            PanelSide::Right => (PUT_LEFT, &side_glyphs::SIDE_LEFT, PanelSide::Left),
            PanelSide::Left => (PUT_RIGHT, &side_glyphs::SIDE_RIGHT, PanelSide::Right),
        };
        let put = StartAction::SidePanel(SideAction::Put(side));
        let mut put = MenuRow::new(self.text(label), Some(glyph), MenuAction::Request(put));
        if self.runs.commands.side_fixed {
            put.action = None;
            put.note = Some(self.text(SET_IN_START_SECTION).to_owned());
        }
        vec![put, self.edit_mode_row().separated()]
    }

    /// Edit mode's "+ Add" menu.
    fn side_add_rows(&self) -> Vec<MenuRow> {
        let at = self.runs.commands.side.len();
        let insert = |item: SideItem| MenuAction::Side {
            edit: SideEdit::Insert { at, item },
            landing: Some(SideLanding::Place(at)),
        };
        let pick = |kind| MenuAction::Request(StartAction::SidePanel(SideAction::Path(kind)));
        let cascade = |label, glyph, rows: Vec<MenuRow>| {
            let action = (!rows.is_empty()).then_some(MenuAction::Cascade(rows));
            MenuRow::maybe(self.text(label), Some(glyph), action)
        };
        vec![
            MenuRow::new(self.text(ADD_APP), Some(&glyph_set::APPS), MenuAction::Activate(Target::AllAppsButton)),
            MenuRow::new(self.text(ADD_FILE), Some(&glyph_set::PAGE), pick(PathKind::File)),
            MenuRow::new(self.text(ADD_FOLDER), Some(&glyph_edit::FOLDER), pick(PathKind::Folder)),
            cascade(PLACES, &place_glyphs::THIS_PC, self.offer_rows(SideList::Places)).separated(),
            cascade(TOOLS, &glyph_tools::SLIDERS, self.offer_rows(SideList::Tools)),
            cascade(QUICK_COMMAND, &glyph_set::BOLT, self.record_offer_rows(false)),
            cascade(ROUTINE, &glyph_set::SEQUENCE, self.record_offer_rows(true)),
            MenuRow::new(self.text(ICON_ROW), Some(&side_glyphs::ICON_ROW), insert(SideItem::Icons(Vec::new()))).separated(),
            MenuRow::new(self.text(DIVIDER), Some(&side_glyphs::DIVIDER), insert(SideItem::Divider)),
        ]
    }

    /// A cascade of the places or tools the panel does not hold; one Windows
    /// turned off shows, off, with its reason.
    fn offer_rows(&self, list: SideList) -> Vec<MenuRow> {
        let at = self.runs.commands.side.len();
        self.runs
            .commands
            .side_offers
            .iter()
            .filter(|offer| offer.list == list)
            .filter_map(|offer| {
                let face = self.side_face(&offer.target)?;
                let edit = SideEdit::Insert { at, item: SideItem::offered(offer.entry.clone()) };
                let landing = Some(SideLanding::Place(at));
                let row = MenuRow::new(&face.label, Some(face.glyph), MenuAction::Side { edit, landing });
                Some(match face.off {
                    true => MenuRow { note: Some(self.text(off_note(OffReason::TurnedOff)).to_owned()), ..row.off() },
                    false => row,
                })
            })
            .collect()
    }

    /// A cascade of the quick commands, or the routines, the panel does not
    /// hold, then a new one.
    pub(super) fn record_offer_rows(&self, routines: bool) -> Vec<MenuRow> {
        let at = self.runs.commands.side.len();
        let held = |target: &TileTarget| {
            let side = SideTarget::Command(target.clone());
            self.runs.commands.side.iter().any(|item| match item {
                SideSlot::Action(held) => *held == side,
                SideSlot::Icons(entries) => entries.contains(&side),
                SideSlot::Divider => false,
            })
        };
        let mut rows: Vec<MenuRow> = self
            .runs
            .commands
            .commands
            .iter()
            .filter(|command| (command.kind == CommandKind::Routine) == routines && !held(&command.target))
            .filter_map(|command| {
                let entry = match &command.target {
                    TileTarget::Command(id) => BandEntry::Command(id.clone()),
                    TileTarget::Routine(id) => BandEntry::Routine(id.clone()),
                    _ => return None,
                };
                let edit = SideEdit::Insert { at, item: SideItem::Action(entry) };
                let action = MenuAction::Side { edit, landing: Some(SideLanding::Place(at)) };
                Some(MenuRow::new(&command.name, Some(self.runs.commands.glyph(command)), action))
            })
            .collect();
        let (label, what) = match routines {
            true => (NEW_ROUTINE, Creation::Routine),
            false => (NEW_QUICK_COMMAND, Creation::QuickCommand),
        };
        let create = MenuAction::Request(StartAction::SidePanel(SideAction::New(what)));
        rows.push(MenuRow::new(self.text(label), Some(&glyph_edit::PLUS), create).separated());
        rows
    }

    /// Open "+ Add" up from its place on the foot line, or close it when it
    /// is open; opened by the keyboard, on its first row.
    pub(in crate::ui::start) fn open_side_add(&mut self, keyboard: bool) -> StartOutcome {
        let open = self.arrange.menu.as_ref().is_some_and(|menu| menu.opener == Some(Target::SideAdd));
        if open {
            self.close_menu();
            return StartOutcome::redraw(true);
        }
        let Some(bounds) = self.side_place(Target::SideAdd) else {
            return StartOutcome::unchanged();
        };
        let anchor = LogicalPoint { x: bounds.left, y: bounds.top - 8.0 };
        let outcome = self.open_menu_for(self.side_add_rows(), anchor, None);
        if let Some(menu) = self.arrange.menu.as_mut() {
            menu.opener = Some(Target::SideAdd);
            menu.selected = keyboard.then_some(0);
        }
        self.menu_enter_held = keyboard && self.enter_down;
        outcome
    }

    /// Open the focused item's menu by the keyboard, on its first row.
    pub(in crate::ui::start) fn open_side_item_menu(&mut self, control: Target) -> StartOutcome {
        let anchor = self.side_place(control).map_or(
            LogicalPoint { x: self.geometry().side.left, y: 64.0 },
            |bounds| LogicalPoint { x: bounds.left + 44.0, y: bounds.bottom },
        );
        let outcome = self.open_menu_on(Some(control), anchor);
        if let Some(menu) = self.arrange.menu.as_mut() {
            menu.opener = Some(control);
            menu.selected = Some(0);
        }
        self.menu_enter_held = self.enter_down;
        outcome
    }
}

/// An item's place, and its icon's in an icon row.
fn side_place(control: Target) -> (usize, Option<usize>) {
    match control {
        Target::SideIcon(index, entry) => (index, Some(entry)),
        Target::SideItem(index) => (index, None),
        _ => (usize::MAX, None),
    }
}
