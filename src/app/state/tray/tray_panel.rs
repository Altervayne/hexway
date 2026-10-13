//! The hidden icons' face in the status window: opened by the chevron, or
//! from the keyboard (Start's "Tray icons" or Hexway's shortcut) with the
//! icons on the bar too and the focus on the first. It shows the main bar's
//! folded icons first, then the hidden ones, follows every hand-over while
//! it is open, and marks every balloon seen as it opens, so the chevron's
//! dot goes. A gesture on an icon closes it and goes to the icon's app.

// -- Crate Imports --
use super::super::AppState;
use super::super::status::StatusKind;
use crate::platform::{ForeignWindow, Key, KeyEvent, MouseButton, MouseEvent, PhysicalPoint, WindowHandle};
use crate::render::{DpiScale, LogicalPoint};
use crate::tray::TrayGesture;
use crate::ui::{PanelOutcome, StartAnchor, StatusPanel, TrayCellShown, TrayPanel};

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
        let ink = self.tray_bar().and_then(|index| self.bars.get(index)).map_or(0, |bar| bar.bar.tray_shown().ink);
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
        let ink = self.tray_bar().and_then(|index| self.bars.get(index)).map_or(0, |bar| bar.bar.tray_shown().ink);
        let changed = match self.status_flyout.panel.as_mut() {
            Some(StatusPanel::Tray(panel)) => panel.set_cells(cells, ink),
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
            self.request_pictures_of(index, wanted);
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

    /// The face asked for a gesture on the icon `id`.
    pub(in crate::app::state) fn on_tray_face_gesture(&mut self, id: u64, gesture: TrayGesture) {
        if matches!(gesture, TrayGesture::KeySelect | TrayGesture::KeyMenu) {
            self.tray.keyboard_menu = Some((id, std::time::Instant::now()));
        }
        let anchor = match gesture {
            TrayGesture::KeySelect | TrayGesture::KeyMenu => self.tray_keyboard_anchor(),
            _ => crate::platform::cursor_position().map(|point| (point.x, point.y)),
        };
        self.deliver_tray(id, gesture, anchor.unwrap_or_default());
    }
}
