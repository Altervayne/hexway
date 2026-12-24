//! The hidden icons' face in the status window: opened by the chevron, or
//! from the keyboard (Start's "Tray icons" or Hexway's shortcut) with the
//! icons on the bar too and the focus on the first. It shows the main bar's
//! folded icons first, then the hidden ones, follows every hand-over while
//! it is open, and marks every balloon seen as it opens, so the chevron's
//! dot goes. A gesture on an icon goes to the icon's app, as Start's result
//! for an icon does; a click closes the face, and the app's menu keeps it
//! open while the menu shows (`face_menu_hold`).

// -- Crate Imports --
use super::super::AppState;
use super::super::start_close::StartClose;
use super::super::status::StatusKind;
use super::tray_pictures::tray_ink;
use crate::platform::{ForeignWindow, Key, KeyEvent, MouseButton, MouseEvent, PhysicalPoint, WindowHandle, trace_click};
use crate::render::{DpiScale, LogicalPoint, LogicalRect};
use crate::tray::TrayGesture;
use crate::ui::{CardContent, CardTarget, PanelOutcome, StartAnchor, StatusPanel, TrayCellShown, TrayPanel};

impl AppState {
    /// Whether the hidden icons' face is open.
    pub(in crate::app::state) fn tray_panel_open(&self) -> bool {
        self.status_flyout.visible && matches!(self.status_flyout.opened_for, Some((_, StatusKind::Tray)))
    }

    /// The face's cells: the icons on the main bar, and its folded icons
    /// then the hidden ones.
    fn tray_face_cells(&self) -> (Vec<TrayCellShown>, Vec<TrayCellShown>) {
        let Some(bar) = self.tray_bar().and_then(|index| self.bars.get(index)) else {
            return (Vec::new(), Vec::new());
        };
        let shown = bar.bar.tray_shown();
        let folded = bar.bar.tray_folded().min(shown.on_bar.len());
        let mut hidden = shown.on_bar[..folded].to_vec();
        hidden.extend(shown.hidden);
        (shown.on_bar, hidden)
    }

    /// Each tray icon's id and its name, the bar's first: Start finds them
    /// by it. An icon off is not among them.
    pub(in crate::app::state) fn tray_icon_names(&self) -> Vec<(u64, String)> {
        let (shown, _, _) = self.tray_shown();
        shown.on_bar.iter().chain(&shown.hidden).map(|cell| (cell.id, self.tray_icon_label(cell.id))).collect()
    }

    /// Open the face from the chevron of `bar`, or from the keyboard.
    pub(in crate::app::state) fn open_tray_panel(
        &mut self,
        bar: WindowHandle,
        anchor: StartAnchor,
        return_to: Option<ForeignWindow>,
        (in_place, keyboard): (bool, bool),
    ) {
        self.prune_tray();
        self.tray.seen_balloon = self.tray.live.icons.iter().filter_map(|icon| icon.balloon.as_ref().map(|note| note.serial)).max().unwrap_or(0).max(self.tray.seen_balloon);
        self.refresh_tray();
        let style = self.settings.effective.look.start_style;
        let ink = tray_ink(&self.settings.palette);
        let panel = TrayPanel::new(self.tray_face_cells(), keyboard, ink, self.catalog(), style);
        self.show_status_panel((bar, StatusKind::Tray), StatusPanel::Tray(Box::new(panel)), anchor, return_to, in_place);
        self.request_tray_face_pictures();
    }

    /// Open the face from the keyboard, on the main bar, focused.
    pub(in crate::app::state) fn open_tray_panel_by_keyboard(&mut self) {
        let Some(index) = self.tray_bar() else {
            return;
        };
        let (handle, anchor) = (self.bars[index].handle, self.bars[index].bar.tray_anchor());
        let Some(anchor) = anchor else {
            return;
        };
        let return_to = self.return_window(self.press_active_now().previous);
        self.open_tray_panel(handle, anchor, return_to, (false, true));
    }

    /// The icon the pointer is over on the open face, and its cell in the
    /// face's DIPs.
    pub(in crate::app::state) fn tray_face_hovered(&self) -> Option<(u64, LogicalRect)> {
        match self.status_flyout.panel.as_ref() {
            Some(StatusPanel::Tray(panel)) if self.tray_panel_open() => panel.hovered_icon(),
            _ => None,
        }
    }

    /// A tray element's card, as the main bar words it: a hidden icon's too.
    pub(in crate::app::state) fn tray_card_content(&self, target: CardTarget) -> Option<CardContent> {
        let bar = self.bars.get(self.tray_bar()?)?;
        bar.bar.card_content(target)
    }

    /// Close the face when it is open.
    pub(super) fn close_tray_panel(&mut self) {
        if self.tray_panel_open() {
            self.close_status_flyout(true);
        }
    }

    /// The tray changed while the face is open: it shows the change.
    pub(super) fn refresh_tray_panel(&mut self) {
        if !self.tray_panel_open() {
            return;
        }
        let cells = self.tray_face_cells();
        let bar = self.tray_bar().and_then(|index| self.bars.get(index));
        let (ink, folded) = (tray_ink(&self.settings.palette), bar.map_or(0, |bar| bar.bar.tray_folded()));
        let (shown, _, _) = self.tray_shown();
        let marker = self.drop_markers(&shown).1.map(|at| folded.min(shown.on_bar.len()) + at);
        let changed = match self.status_flyout.panel.as_mut() {
            Some(StatusPanel::Tray(panel)) => panel.set_cells(cells, ink) | panel.set_drop_at(marker),
            _ => false,
        };
        if changed {
            self.place_and_draw_status();
            self.request_tray_face_pictures();
        }
    }

    /// Put the face's focus on the icon `id`, when it shows it.
    pub(super) fn focus_tray_panel_on(&mut self, id: u64) {
        if let Some(StatusPanel::Tray(panel)) = self.status_flyout.panel.as_mut() {
            if panel.focus_on(id) {
                self.place_and_draw_status();
            }
        }
    }

    /// Ask for the pictures the face draws.
    fn request_tray_face_pictures(&mut self) {
        let Some(index) = self.tray_bar() else {
            return;
        };
        if let Some(StatusPanel::Tray(panel)) = self.status_flyout.panel.as_ref() {
            let wanted = panel.wanted_pictures(DpiScale::from_dots_per_inch(self.status_flyout.handle.dpi()));
            let palette = self.settings.palette;
            self.request_pictures_of(index, wanted, &palette);
        }
    }

    /// The right button on the face: its icon's app's menu. `None` for
    /// anything else, or another face.
    pub(in crate::app::state) fn tray_face_mouse(
        &mut self,
        event: MouseEvent,
        local: &dyn Fn(PhysicalPoint) -> LogicalPoint,
    ) -> Option<PanelOutcome> {
        let Some(StatusPanel::Tray(panel)) = self.status_flyout.panel.as_mut() else {
            return None;
        };
        match event {
            MouseEvent::Pressed { button: MouseButton::Right, position, .. } => Some(panel.on_secondary(local(position), false)),
            MouseEvent::Released { button: MouseButton::Right, position, .. } => Some(panel.on_secondary(local(position), true)),
            _ => None,
        }
    }

    /// What the face takes from the keyboard beyond the shared keys: typing
    /// to find an icon, Backspace, and Shift+F10 or the menu key for the
    /// focused icon's menu. `None` for anything else, or another face.
    pub(in crate::app::state) fn tray_face_key(&mut self, event: KeyEvent) -> Option<PanelOutcome> {
        let Some(StatusPanel::Tray(panel)) = self.status_flyout.panel.as_mut() else {
            return None;
        };
        match event {
            KeyEvent::Character(character) => Some(panel.on_typed(Some(character))),
            KeyEvent::Pressed { key: Key::Backspace, .. } => Some(panel.on_typed(None)),
            KeyEvent::Pressed { key: Key::Apps, .. } => Some(panel.on_menu_key()),
            KeyEvent::Pressed { key: Key::F10, modifiers, .. } if modifiers.shift => Some(panel.on_menu_key()),
            _ => None,
        }
    }

    /// Start's result for the tray icon `id`: Start goes, then the icon's
    /// app hears the keyboard's select at the tray, with the foreground.
    pub(in crate::app::state) fn select_tray_icon_from_start(&mut self, id: u64) {
        self.close_start(StartClose::HandOver);
        self.on_tray_face_gesture(id, TrayGesture::KeySelect);
    }

    /// The face asked for a gesture on the icon `id`; for the app's menu, the
    /// face stays open under it, and for a click until the app takes the
    /// foreground, so a second click can make a double.
    pub(in crate::app::state) fn on_tray_face_gesture(&mut self, id: u64, gesture: TrayGesture) {
        if matches!(gesture, TrayGesture::ContextClick | TrayGesture::KeyMenu) {
            self.hold_face_for_menu(id);
        }
        if matches!(gesture, TrayGesture::KeySelect | TrayGesture::KeyMenu) {
            self.tray.keyboard_menu = Some((id, std::time::Instant::now()));
        }
        let anchor = match gesture {
            TrayGesture::KeySelect | TrayGesture::KeyMenu => self.tray_keyboard_anchor(),
            _ => crate::platform::cursor_position().map(|point| (point.x, point.y)),
        };
        // A left click shares the bar's history, so a second soon after is a
        // double click; the face stays until the app takes the foreground.
        let gesture = match gesture {
            TrayGesture::Click => self.left_click_gesture(id),
            other => other,
        };
        trace_click(|| format!("face icon {id}: {gesture:?} forwarded"));
        self.deliver_tray(id, gesture, anchor.unwrap_or_default());
    }
}
