//! The ask's layout: every step wrapped in full to the dialog's width, the
//! dialog sized to the rows it can show inside Start, and its buttons. When
//! there are more rows than fit, the list scrolls and only the rows in view
//! are drawn; nothing is ever cut off or dropped. Measuring is injected, so
//! the layout is tested without a device.

// -- Crate Imports --
use super::target::Target;
use super::{Start, run_dialog::AskRow};
use crate::render::LogicalRect;

/// The dialog's width, and its padding.
pub(super) const DIALOG_WIDTH: f32 = 440.0;
pub(super) const DIALOG_PADDING: f32 = 20.0;
/// One line of the step list.
pub(super) const LINE_HEIGHT: f32 = 20.0;
/// The dialog's height besides its list: the title, why it asks, the cue and
/// the buttons.
const CHROME_HEIGHT: f32 = 168.0;
/// Where the list starts below the dialog's top.
pub(super) const LIST_TOP: f32 = 82.0;

impl Start {
    /// Wrap the ask's steps, size and place the dialog centred on the panel,
    /// keep its scroll in range, and place its buttons. `measure` gives a
    /// caption's width.
    pub(super) fn lay_out_ask_with(&mut self, measure: &dyn Fn(&str) -> f32) {
        let width = self.size.width;
        let height_limit = self.size.height - 96.0;
        let enter_down = self.enter_down;
        let Some(dialog) = self.runs.ask.as_mut() else {
            return;
        };
        let text_width = DIALOG_WIDTH - DIALOG_PADDING * 2.0 - 32.0;
        let mut rows = Vec::new();
        for (index, line) in dialog.ask.lines.iter().enumerate() {
            for (part, text) in wrap(measure, &line.text, text_width).into_iter().enumerate() {
                rows.push(AskRow {
                    text,
                    critical: line.critical,
                    step: index + 1,
                    first: part == 0,
                });
            }
        }
        let fit = (((height_limit - CHROME_HEIGHT) / LINE_HEIGHT).floor() as usize).max(1);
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
        let height = CHROME_HEIGHT + dialog.shown_rows as f32 * LINE_HEIGHT;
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
                (Target::AskCancel, "Esc: Cancel"),
                (Target::AskTrust, "Trust"),
                (Target::AskRun, "Enter: Run once"),
            ]
        } else {
            vec![
                (Target::AskCancel, "Esc: Cancel"),
                (Target::AskRun, "Enter: Run all"),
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

/// `text` broken into lines no wider than `width`: at spaces where it can,
/// inside a word where a word alone is too wide, so nothing is cut off.
pub(super) fn wrap(measure: &dyn Fn(&str) -> f32, text: &str, width: f32) -> Vec<String> {
    let fits = |line: &str| measure(line) <= width;
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split(' ') {
        let candidate = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if fits(&candidate) {
            current = candidate;
            continue;
        }
        if !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }
        for character in word.chars() {
            current.push(character);
            if !fits(&current) && current.chars().count() > 1 {
                current.pop();
                lines.push(std::mem::take(&mut current));
                current.push(character);
            }
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}
