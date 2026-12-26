//! A submenu beside a menu, as Windows' own "Shut down or sign out": a
//! surface of its own, opened from one row of the menu (its opener) by
//! Right, Enter, the row's key, a click, or the pointer resting on the row.
//! While it is open the menu keeps the foreground and every key goes to the
//! submenu: its letters answer, the arrows and Enter act in it, and Left or
//! Esc closes it alone (Esc closes only its confirm while one is open). The
//! pointer over the menu leaves the mark on the opener, and a press on the
//! menu away from the opener closes the submenu. Where the pointer rests
//! decides the rest, by `hover_step`.

// -- Std Imports --
use std::rc::Rc;
use std::time::Instant;

// -- Crate Imports --
use super::flyout::WindowFlyout;
use super::flyout_events::{FlyoutKey, FlyoutOutcome, FlyoutPointer};
use super::flyout_kind::FlyoutKind;
use super::menu_action::MenuAction;
use super::rows::FlyoutRow;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::start::StartKey;

/// Where the pointer rests, as a submenu reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverAt {
    /// The menu's row that opens the submenu.
    Opener,
    /// Another row of an app's own menu that opens one, while one is open.
    OtherOpener,
    /// Any other of the menu's rows.
    OtherRow,
    Child,
    /// Off the menu and the submenu, or between rows.
    Outside,
}

/// What a rest of the pointer does to the submenu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverStep {
    Open,
    Close,
    Keep,
}

/// What the pointer resting at `at` for the menu delay does, with a submenu
/// `open` or not: on the opener it opens one, on another of the menu's rows
/// it closes the open one, and another opener opens its own in its place; on
/// the submenu itself or off both it changes
/// nothing, so a slanted trip to the submenu across other rows keeps it.
pub fn hover_step(open: bool, at: HoverAt) -> HoverStep {
    match (open, at) {
        (false, HoverAt::Opener) | (true, HoverAt::OtherOpener) => HoverStep::Open,
        (true, HoverAt::OtherRow) => HoverStep::Close,
        _ => HoverStep::Keep,
    }
}

impl WindowFlyout {
    /// Fold one key into the surface: into its submenu while one is open.
    pub fn on_key(&mut self, key: FlyoutKey) -> FlyoutOutcome {
        let Some(child) = self.child.as_mut() else {
            // Right on a row that opens a submenu chooses it, as Enter does.
            if let FlyoutKey::Field { key: StartKey::Right, .. } = key {
                if let Some(index) = self.selected.filter(|index| self.opens_submenu_at(*index)) {
                    return self.choose(index, false, Instant::now(), false);
                }
            }
            return self.own_key(key);
        };
        // Right on a row of the submenu that opens another level goes to it.
        if let (FlyoutKey::Field { key: StartKey::Right, .. }, Some(index)) = (key, child.selected.filter(|index| child.opens_submenu_at(*index))) {
            return child.choose(index, false, Instant::now(), false);
        }
        let closes = match key {
            FlyoutKey::Escape => child.confirm.is_none(),
            FlyoutKey::Field { key: StartKey::Left, .. } => true,
            _ => false,
        };
        if !closes {
            return child.own_key(key);
        }
        // A submenu showing a deeper level steps back to its own rows first.
        if !child.go_back() {
            self.close_child();
        }
        FlyoutOutcome {
            redraw: true,
            ..FlyoutOutcome::default()
        }
    }

    /// Fold one pointer event on the surface itself: while a submenu is open
    /// the pointer leaves the mark on its opener, and a press away from the
    /// opener closes the submenu before it presses there.
    pub fn on_pointer(&mut self, event: FlyoutPointer) -> FlyoutOutcome {
        let mut closed = false;
        if self.child.is_some() {
            match event {
                FlyoutPointer::Moved(_) => return FlyoutOutcome::default(),
                FlyoutPointer::Pressed(position) if self.hovered_row(position) != self.opener => {
                    closed = self.close_child();
                }
                _ => {}
            }
        }
        let mut outcome = self.own_pointer(event);
        outcome.redraw |= closed;
        outcome
    }

    /// Fold one pointer event on the submenu, in its window's DIPs.
    pub fn on_child_pointer(&mut self, event: FlyoutPointer) -> FlyoutOutcome {
        match self.child.as_mut() {
            Some(child) => child.own_pointer(event),
            None => FlyoutOutcome::default(),
        }
    }

    /// Open `rows` as a submenu beside the row at `opener`. Opened by the
    /// keyboard, its first row is marked; by the pointer, none is.
    pub fn open_child(&mut self, rows: Vec<FlyoutRow>, opener: usize, by_keyboard: bool) {
        let mut child = WindowFlyout::new(self.kind, rows, self.style, None, self.catalog);
        if !by_keyboard {
            child = child.without_mark();
        }
        child.access_cues = self.access_cues;
        child.jump_rows = self.jump_rows;
        child.jump_icons = self.jump_icons.clone();
        child.app_lines = Rc::clone(&self.app_lines);
        child.room = self.room;
        child.shift = self.shift;
        self.selected = Some(opener);
        self.opener = Some(opener);
        self.child = Some(Box::new(child));
    }

    /// Open `rows` as a submenu that is all the app's well, as a jump list's
    /// rest behind its "more" row is.
    pub fn open_well_child(&mut self, rows: Vec<FlyoutRow>, opener: usize, by_keyboard: bool) {
        self.open_child(rows, opener, by_keyboard);
        if let Some(child) = self.child.as_deref_mut() {
            child.well = true;
        }
    }

    /// Close the submenu. Returns whether one was open.
    pub fn close_child(&mut self) -> bool {
        self.opener = None;
        self.child.take().is_some()
    }

    pub fn child(&self) -> Option<&WindowFlyout> {
        self.child.as_deref()
    }

    pub fn child_mut(&mut self) -> Option<&mut WindowFlyout> {
        self.child.as_deref_mut()
    }

    /// The row the open submenu was opened from.
    pub fn opener(&self) -> Option<usize> {
        self.opener.filter(|_| self.child.is_some())
    }

    /// The index of the row of `action`.
    pub fn row_of(&self, action: MenuAction) -> Option<usize> {
        self.rows
            .iter()
            .position(|row| matches!(row, FlyoutRow::Action { action: own, .. } if *own == action))
    }

    /// Where the row of `action` shows, in window DIPs; none while it is
    /// scrolled out of sight.
    pub fn row_rect(&self, action: MenuAction) -> Option<LogicalRect> {
        let index = self.row_of(action)?;
        self.boxes().into_iter().find(|(row, _)| *row == index).map(|(_, rect)| rect)
    }

    /// The top of its first shown row, in window DIPs.
    pub fn first_row_top(&self) -> Option<f32> {
        self.boxes().first().map(|(_, rect)| rect.top)
    }

    /// The row under `position`, in window DIPs.
    pub fn hovered_row(&self, position: LogicalPoint) -> Option<usize> {
        self.hit(position).map(|(index, _)| index)
    }

    /// What the pointer at `position` on the surface rests on.
    pub fn hover_at(&self, position: LogicalPoint) -> HoverAt {
        let row = self.hovered_row(position);
        let another = |index| self.kind == FlyoutKind::AppMenu && self.opener().is_some_and(|opener| opener != index);
        match row {
            Some(index) if self.opens_submenu_at(index) && another(index) => HoverAt::OtherOpener,
            // An item's own cascade counts its item as its opener.
            Some(index) if self.opens_submenu_at(index) || self.opener() == Some(index) => HoverAt::Opener,
            Some(_) => HoverAt::OtherRow,
            None => HoverAt::Outside,
        }
    }

    /// Whether the row at `index` opens a submenu and can.
    pub(super) fn opens_submenu_at(&self, index: usize) -> bool {
        matches!(self.rows.get(index), Some(FlyoutRow::Action { action, note: None, .. }) if action.opens_submenu())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::flyout::{FlyoutKind, WindowFlyout};
    use super::super::flyout_events::{FlyoutChoice, FlyoutKey, FlyoutPointer};
    use super::super::menu_action::MenuAction;
    use super::super::quick_link::{QuickLinkFacts, QuickLinkItem, QuickLinkScope, quick_link_rows};
    use super::{HoverAt, HoverStep, hover_step};
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::render::LogicalPoint;
    use crate::ui::copy::Access;
    use crate::ui::start::{StartKey, StartModifiers};

    const OPENER: MenuAction = MenuAction::QuickLink(QuickLinkItem::ShutDownOrSignOut);

    fn item(item: QuickLinkItem) -> Option<FlyoutChoice> {
        Some(FlyoutChoice::Action(MenuAction::QuickLink(item)))
    }

    fn menu() -> WindowFlyout {
        let rows = quick_link_rows(QuickLinkScope::Top, &QuickLinkFacts::default(), Catalog::english());
        WindowFlyout::new(FlyoutKind::QuickLink, rows, BarStyle::Premium, None, Catalog::english()).without_mark()
    }

    /// The menu with its submenu open, as the application opens it.
    fn opened(by_keyboard: bool) -> WindowFlyout {
        let mut menu = menu();
        let rows = quick_link_rows(QuickLinkScope::Power, &QuickLinkFacts::default(), Catalog::english());
        let opener = menu.row_of(OPENER).expect("the opener");
        menu.open_child(rows, opener, by_keyboard);
        menu
    }

    fn arrow(key: StartKey) -> FlyoutKey {
        FlyoutKey::Field { key, modifiers: StartModifiers::default() }
    }

    fn middle_of(menu: &WindowFlyout, action: MenuAction) -> LogicalPoint {
        let rect = menu.row_rect(action).expect("shown");
        LogicalPoint { x: (rect.left + rect.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 }
    }

    #[test]
    fn the_pointer_s_rest_opens_on_the_opener_closes_on_another_row_and_keeps_elsewhere() {
        let table = [
            (false, HoverAt::Opener, HoverStep::Open),
            (false, HoverAt::OtherRow, HoverStep::Keep),
            (false, HoverAt::Child, HoverStep::Keep),
            (false, HoverAt::Outside, HoverStep::Keep),
            (true, HoverAt::Opener, HoverStep::Keep),
            (true, HoverAt::OtherRow, HoverStep::Close),
            (true, HoverAt::Child, HoverStep::Keep),
            (true, HoverAt::Outside, HoverStep::Keep),
        ];
        for (open, at, step) in table {
            assert_eq!(hover_step(open, at), step, "{open} {at:?}");
        }
    }

    #[test]
    fn the_opener_s_key_enter_and_right_choose_it_and_only_the_keyboard_marks_a_row() {
        let mut by_letter = menu();
        assert_eq!(by_letter.on_key(FlyoutKey::Character('u')).choice, Some(FlyoutChoice::Action(OPENER)));
        let mut by_right = menu();
        by_right.selected = by_right.row_of(OPENER);
        assert_eq!(by_right.on_key(arrow(StartKey::Right)).choice, Some(FlyoutChoice::Action(OPENER)));
        let keyed = opened(true);
        assert_eq!(keyed.child().and_then(|child| child.selected), Some(0), "the first row");
        assert_eq!(keyed.selected, keyed.row_of(OPENER), "the opener keeps its plate");
        assert_eq!(opened(false).child().and_then(|child| child.selected), None, "a pointer open marks nothing");
    }

    #[test]
    fn the_submenu_takes_every_key_and_left_or_esc_closes_it_alone() {
        let mut menu = opened(true);
        assert_eq!(menu.on_key(FlyoutKey::Character('s')).choice, item(QuickLinkItem::Sleep), "Sleep, not Search");
        let mut menu = opened(true);
        menu.on_key(FlyoutKey::Down);
        assert_eq!(menu.child().and_then(|child| child.selected), Some(1), "the arrows act in the submenu");
        assert_eq!(menu.selected, menu.row_of(OPENER));
        assert_eq!(menu.on_key(FlyoutKey::Enter { repeat: false }).choice, item(QuickLinkItem::Sleep));
        let left = menu.on_key(arrow(StartKey::Left));
        assert!(left.redraw && !left.dismiss && menu.child().is_none(), "Left closes the submenu alone");
        let mut menu = opened(true);
        let escape = menu.on_key(FlyoutKey::Escape);
        assert!(!escape.dismiss && menu.child().is_none(), "Esc closes the submenu, not the menu");
        assert!(menu.on_key(FlyoutKey::Escape).dismiss, "then the menu");
    }

    #[test]
    fn u_u_enter_reaches_shut_down_and_esc_on_its_confirm_closes_only_the_confirm() {
        let mut menu = opened(true);
        assert!(menu.on_key(FlyoutKey::Character('u')).choice.is_none());
        let asked = |menu: &WindowFlyout| menu.child().is_some_and(|child| child.confirm.is_some());
        assert!(asked(&menu), "Shut down asks first");
        menu.on_key(FlyoutKey::Escape);
        assert!(!asked(&menu) && menu.child().is_some(), "the confirm closes, the submenu stays");
        menu.on_key(FlyoutKey::Character('u'));
        std::thread::sleep(Duration::from_millis(350));
        assert_eq!(menu.on_key(FlyoutKey::Enter { repeat: false }).choice, item(QuickLinkItem::ShutDown));
    }

    #[test]
    fn in_french_win_x_d_a_reaches_shut_down_and_accented_keys_stand_apart() {
        let french = Catalog::bundled("fr").expect("bundled");
        let facts = QuickLinkFacts::default();
        let rows = quick_link_rows(QuickLinkScope::Top, &facts, french);
        let mut menu = WindowFlyout::new(FlyoutKind::QuickLink, rows, BarStyle::Premium, None, french).without_mark();
        assert_eq!(menu.on_key(FlyoutKey::Character('d')).choice, Some(FlyoutChoice::Action(OPENER)));
        let opener = menu.row_of(OPENER).expect("the opener");
        menu.open_child(quick_link_rows(QuickLinkScope::Power, &facts, french), opener, true);
        assert!(menu.on_key(FlyoutKey::Character('a')).choice.is_none());
        let asked = menu.child().and_then(|child| child.confirm.as_ref()).map(|confirm| confirm.question.clone());
        assert_eq!(asked.as_deref(), Some("Arr\u{ea}ter le PC\u{a0}?"), "Shut down asks first");
        let mut top = WindowFlyout::new(FlyoutKind::QuickLink, quick_link_rows(QuickLinkScope::Top, &facts, french), BarStyle::Premium, None, french);
        assert_eq!(top.on_key(FlyoutKey::Character('\u{e2}')).choice, item(QuickLinkItem::TaskManager), "a^: Task Manager");
        assert_eq!(top.on_key(FlyoutKey::Character('t')).choice, item(QuickLinkItem::DiskManagement), "t: Disk Management");
        assert_eq!(top.on_key(FlyoutKey::Character('\u{c9}')).choice, item(QuickLinkItem::Run), "E': Run");
        assert_eq!(top.on_key(FlyoutKey::Character('e')).choice, item(QuickLinkItem::FileExplorer), "e: File Explorer");
    }

    #[test]
    fn shift_reaches_the_submenu_by_its_key_and_by_a_click() {
        let shifted = |menu: &WindowFlyout| {
            menu.child()
                .and_then(|child| child.confirm.as_ref())
                .map(|confirm| (confirm.shifted, confirm.question.clone()))
        };
        let full = Some((true, "Shut down completely?".to_owned()));
        let mut keyed = opened(true);
        keyed.set_shift(true);
        keyed.on_key(FlyoutKey::Character('u'));
        assert_eq!(shifted(&keyed), full, "Shift+U");
        let mut clicked = opened(false);
        let shut_down = middle_of(clicked.child().expect("open"), MenuAction::QuickLink(QuickLinkItem::ShutDown));
        clicked.set_shift(true);
        clicked.on_child_pointer(FlyoutPointer::Pressed(shut_down));
        clicked.on_child_pointer(FlyoutPointer::Released(shut_down));
        assert_eq!(shifted(&clicked), full, "a Shift-click");
    }

    #[test]
    fn a_press_on_the_menu_away_from_the_opener_closes_the_submenu() {
        let mut menu = opened(false);
        let opener = middle_of(&menu, OPENER);
        let run = middle_of(&menu, MenuAction::QuickLink(QuickLinkItem::Run));
        menu.on_pointer(FlyoutPointer::Moved(run));
        assert_eq!(menu.selected, menu.row_of(OPENER), "hovering another row leaves the opener's plate");
        assert_eq!(menu.hover_at(run), HoverAt::OtherRow);
        assert_eq!(menu.hover_at(opener), HoverAt::Opener);
        menu.on_pointer(FlyoutPointer::Pressed(opener));
        assert!(menu.child().is_some(), "a press on the opener keeps it");
        let pressed = menu.on_pointer(FlyoutPointer::Pressed(run));
        assert!(pressed.redraw && menu.child().is_none() && menu.opener().is_none());
        assert_eq!(menu.on_pointer(FlyoutPointer::Released(run)).choice, item(QuickLinkItem::Run), "and presses there");
    }

    #[test]
    fn with_access_keys_not_underlined_no_line_draws_and_the_key_still_chooses() {
        let key = Some(Access { letter: 'R', at: Some(0) });
        let mut plain = menu().with_access_cues(false);
        assert_eq!(plain.underline_at(key), None);
        assert_eq!(plain.on_key(FlyoutKey::Character('r')).choice, item(QuickLinkItem::Run));
        let underlined = menu().with_access_cues(true);
        assert_eq!(underlined.underline_at(key), Some(0));
        let mut cued = opened(true);
        cued.access_cues = true;
        cued.close_child();
        cued.open_child(Vec::new(), 0, false);
        assert!(cued.child().is_some_and(|child| child.access_cues), "a submenu underlines as its menu does");
    }
}
