//! The capture panel: "New hive from open windows", floating by the bar's
//! Start button. It lists the windows on its bar's screen first, the visible
//! ones ticked and the right-clicked one always, then the windows on other
//! screens under one row, folded unless the right-clicked one is there; a
//! window Hexway cannot arrange says why and cannot be ticked. Create makes a hive of the ticked windows,
//! front first, led by the window that was in front before the panel opened
//! and took the focus. Nothing moves.

// -- Crate Imports --
use super::AppState;
use super::hive_flyout_words::{
    CANCEL, CAPTURE_ADMINISTRATOR, CAPTURE_HEADING, CAPTURE_HUNG, CAPTURE_NOTE,
};
use super::hive_words::SUGGESTED_NAME;
use crate::app::windows::model::WindowEntry;
use crate::config::CapturedWindow;
use crate::platform::{ForeignWindow, WindowHandle, snapshot_windows};
use crate::ui::{FlyoutKind, FlyoutRow, IconOf, MenuAction, WindowButtonHit, WindowFlyout};

impl AppState {
    /// Open the capture panel over `hit` on `bar`, `right_clicked` ticked;
    /// `return_to` was in front before it and leads the hive.
    pub(super) fn open_capture_panel(
        &mut self,
        bar: WindowHandle,
        hit: WindowButtonHit,
        right_clicked: Option<isize>,
        return_to: Option<ForeignWindow>,
    ) {
        let screen = self
            .bars
            .iter()
            .find(|instance| instance.handle == bar)
            .map(|instance| instance.monitor_device_name.clone());
        let mut rows = vec![
            FlyoutRow::Heading {
                text: self.catalog().text(CAPTURE_HEADING).to_owned(),
                detail: String::new(),
            },
            FlyoutRow::name(self.catalog().text(SUGGESTED_NAME)),
        ];
        let mut here: Vec<FlyoutRow> = Vec::new();
        let mut elsewhere: Vec<FlyoutRow> = Vec::new();
        for entry in self
            .windows
            .model
            .entries()
            .iter()
            .filter(|entry| entry.is_listed())
        {
            let on_screen = entry.reading.screen == screen;
            let reason = if self.windows.refused.contains(&entry.window()) {
                Some(self.catalog().text(CAPTURE_ADMINISTRATOR).to_owned())
            } else if entry.reading.flags.hung {
                Some(self.catalog().text(CAPTURE_HUNG).to_owned())
            } else {
                None
            };
            let ticked = reason.is_none()
                && (Some(entry.bits()) == right_clicked
                    || (on_screen && !entry.reading.flags.minimized));
            let row = FlyoutRow::Check {
                id: entry.bits() as u64,
                icon: Some(IconOf::Window {
                    bits: entry.bits(),
                    process_id: entry.window().process_id(),
                }),
                initial: entry.reading.title.chars().next().unwrap_or('?'),
                title: entry.reading.title.clone(),
                ticked,
                reason,
            };
            if on_screen {
                here.push(row)
            } else {
                elsewhere.push(row)
            }
        }
        rows.extend(here);
        if !elsewhere.is_empty() {
            // Another screen's window shows at once only when it was the one
            // right-clicked, ticked.
            let open = elsewhere
                .iter()
                .any(|row| matches!(row, FlyoutRow::Check { ticked: true, .. }));
            let count = elsewhere.len();
            if open {
                rows.push(FlyoutRow::Section {
                    count,
                    open,
                    folded: Vec::new(),
                });
                rows.extend(elsewhere);
            } else {
                rows.push(FlyoutRow::Section {
                    count,
                    open,
                    folded: elsewhere,
                });
            }
        }
        rows.push(FlyoutRow::Note {
            text: self.catalog().text(CAPTURE_NOTE).to_owned(),
        });
        rows.push(FlyoutRow::Action {
            action: MenuAction::CreateHive,
            label: String::new(),
            note: None,
            separated: true,
            confirm: None,
            access: None,
        });
        rows.push(FlyoutRow::Action {
            action: MenuAction::Cancel,
            label: self.catalog().text(CANCEL).to_owned(),
            note: None,
            separated: false,
            confirm: None,
            access: None,
        });
        let style = self.settings.effective.look.start_style;
        let mut flyout =
            WindowFlyout::new(FlyoutKind::Capture, rows, style, Some(1), self.catalog());
        flyout.recount();
        // It floats by the bar's Start button, as Start does.
        self.flyout.anchor = self
            .bars
            .iter()
            .find(|instance| instance.handle == bar)
            .and_then(|instance| instance.bar.start_button_anchor())
            .map(|anchor| anchor.rect);
        self.open_flyout(bar, hit, flyout, return_to);
    }

    /// The capture panel's Create: a hive of the ticked windows, front
    /// first, led by the window in front before the panel opened.
    pub(super) fn create_hive_from_panel(&mut self, bar: WindowHandle) {
        let Some(flyout) = &self.flyout.flyout else {
            return;
        };
        let ticked = flyout.ticked();
        let name = flyout.form_name().unwrap_or_default();
        let lead_window = self.flyout.return_to;
        self.close_flyout(false);
        let screens = self.hive_screens();
        let snapshots = snapshot_windows();
        let order: Vec<ForeignWindow> = snapshots.iter().map(|seen| seen.window).collect();
        let mut entries: Vec<WindowEntry> = ticked
            .iter()
            .filter_map(|id| self.windows.model.entry(*id as isize).cloned())
            .collect();
        entries.sort_by_key(|entry| {
            order
                .iter()
                .position(|window| *window == entry.window())
                .unwrap_or(usize::MAX)
        });
        let captured: Vec<(ForeignWindow, CapturedWindow)> = entries
            .iter()
            .filter_map(|entry| {
                let window = self.captured_window(entry, &screens, &snapshots)?;
                Some((entry.window(), window))
            })
            .collect();
        if captured.is_empty() {
            return;
        }
        let lead = captured
            .iter()
            .position(|(window, _)| Some(*window) == lead_window)
            .unwrap_or(0);
        let windows = captured.into_iter().map(|(window, captured)| (window.bits(), captured)).collect();
        self.make_hive(bar, windows, lead, (name, None));
    }
}
