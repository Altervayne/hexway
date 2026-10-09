//! The ask's layout: the title with the name trimmed until it fits, why it
//! asks on at most two lines, every step wrapped in full to the dialog's
//! width, the dialog sized to the rows it can show inside Start, and its
//! buttons. When there are more rows than fit, the list scrolls and only the
//! rows in view are drawn; nothing is ever cut off or dropped. Measuring is
//! injected, so the layout is tested without a device.

// -- Crate Imports --
use super::start_copy::{ASK_CANCEL, ASK_RUN_ALL, ASK_RUN_ONCE, ASK_TITLE, ASK_TRUST};
use super::target::Target;
use super::{Start, run_dialog::AskRow};
use crate::render::{LogicalRect, TextStyle};
use crate::ui::controls::wrap;
use crate::ui::copy::fit_value;

/// The dialog's width, and its padding.
pub(super) const DIALOG_WIDTH: f32 = 440.0;
pub(super) const DIALOG_PADDING: f32 = 20.0;
/// One line of the step list.
pub(super) const LINE_HEIGHT: f32 = 20.0;
/// The dialog's height besides its list: the title, why it asks, the cue and
/// the buttons.
const CHROME_HEIGHT: f32 = 168.0;
/// Where the list starts below the dialog's top, under a one-line intro.
pub(super) const LIST_TOP: f32 = 82.0;
/// The most lines why it asks takes.
const INTRO_LINES: usize = 2;

impl Start {
    /// Wrap the ask's steps, size and place the dialog centred on the panel,
    /// keep its scroll in range, and place its buttons. `measure` gives a
    /// text's width in a style.
    pub(super) fn lay_out_ask_with(&mut self, measure: &dyn Fn(&str, TextStyle) -> f32) {
        let width = self.size.width;
        let height_limit = self.size.height - 96.0;
        let enter_down = self.enter_down;
        let catalog = self.catalog;
        let Some(dialog) = self.runs.ask.as_mut() else {
            return;
        };
        let room = DIALOG_WIDTH - DIALOG_PADDING * 2.0;
        dialog.title = fit_value(
            &dialog.ask.name,
            room,
            |name| catalog.fill(ASK_TITLE, [name]),
            |text| measure(text, TextStyle::BodyStrong),
        );
        let body = |text: &str| measure(text, TextStyle::Body);
        let mut intro = wrap(&body, &dialog.ask.intro, room);
        if intro.len() > INTRO_LINES {
            let kept = intro[INTRO_LINES - 1..].join(" ");
            intro.truncate(INTRO_LINES - 1);
            intro.push(fit_value(&kept, room, str::to_owned, body));
        }
        dialog.intro_lines = intro;
        let extra = dialog.intro_extra();
        let measure = |text: &str| measure(text, TextStyle::Caption);
        let text_width = DIALOG_WIDTH - DIALOG_PADDING * 2.0 - 32.0;
        let mut rows = Vec::new();
        for (index, line) in dialog.ask.lines.iter().enumerate() {
            for (part, text) in wrap(&measure, &line.text, text_width).into_iter().enumerate() {
                rows.push(AskRow {
                    text,
                    critical: line.critical,
                    step: index + 1,
                    first: part == 0,
                });
            }
        }
        let fit = (((height_limit - CHROME_HEIGHT - extra) / LINE_HEIGHT).floor() as usize).max(1);
        dialog.shown_rows = rows.len().min(fit).max(1);
        dialog.rows = rows;
        dialog.scroll = dialog.scroll.min(dialog.last_scroll());
        dialog.note_seen();
        if dialog.arming.is_none() {
            dialog.arming = Some(super::confirm::Arming::begin(
                std::time::Instant::now(),
                enter_down,
            ));
        }
        let height = CHROME_HEIGHT + extra + dialog.shown_rows as f32 * LINE_HEIGHT;
        let left = ((width - DIALOG_WIDTH) / 2.0).round();
        let top = (self.size.height / 2.0 - 14.0 - height / 2.0).max(77.0).round();
        dialog.bounds = LogicalRect {
            left,
            top,
            right: left + DIALOG_WIDTH,
            bottom: top + height,
        };
        let labels: Vec<(Target, &'static str)> = if dialog.ask.offers_trust {
            vec![
                (Target::AskCancel, catalog.text(ASK_CANCEL)),
                (Target::AskTrust, catalog.text(ASK_TRUST)),
                (Target::AskRun, catalog.text(ASK_RUN_ONCE)),
            ]
        } else {
            vec![
                (Target::AskCancel, catalog.text(ASK_CANCEL)),
                (Target::AskRun, catalog.text(ASK_RUN_ALL)),
            ]
        };
        let mut right = dialog.bounds.right - DIALOG_PADDING;
        let bottom = dialog.bounds.bottom - DIALOG_PADDING;
        dialog.buttons = labels
            .into_iter()
            .map(|(target, label)| {
                let width = measure(label).ceil() + 16.0;
                let bounds = LogicalRect {
                    left: right - width,
                    top: bottom - 28.0,
                    right,
                    bottom,
                };
                right = bounds.left - 8.0;
                (bounds, target, label)
            })
            .collect();
    }
}

