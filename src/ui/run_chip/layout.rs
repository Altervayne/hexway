//! How large the chip is and where its words break. Running, it is 360 wide,
//! and a step's line with no room beside the routine's name wraps under it. A
//! pause notice or an end line is as wide as its words, up to the widest a
//! chip grows, and wraps past that (`chip_flow`). The window is sized and
//! drawn from the one layout.

// -- Crate Imports --
use super::WordedMode;
use super::chip::{BUTTON_PADDING, CLOSE_SIDE, GAP, PAUSE_BUTTONS, RunChip, SWATCH, offer_label};
use crate::render::TextStyle;
use crate::ui::controls::{CHIP_HEIGHT, CHIP_LINES, CHIP_TEXT_LINE, ChipFlow, chip_flow, wrap};
use crate::ui::copy::seconds_text;

const RUNNING_WIDTH: f32 = 360.0;
/// Where the routine's name, and a wrapped step's line, start.
pub(super) const RUNNING_LEFT: f32 = 36.0;
/// The narrowest a pause or an end line makes it.
const MINIMUM_WIDTH: f32 = 200.0;
/// The longest count down a pause shows, in milliseconds.
const LONGEST_COUNT_DOWN: u32 = 30_000;

/// The chip's own size, and its words laid out: a running step's only when
/// they wrap.
pub(super) struct RunLayout {
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) flow: Option<ChipFlow>,
}

impl RunChip {
    /// Lay the chip out at most `widest` wide.
    pub(super) fn layout(&self, measure: &dyn Fn(&str, TextStyle) -> f32, widest: f32) -> RunLayout {
        let catalog = self.catalog();
        let caption = |text: &str| measure(text, TextStyle::Caption);
        let plain = RunLayout { width: RUNNING_WIDTH.min(widest), height: CHIP_HEIGHT, flow: None };
        let Some(view) = self.view.as_ref() else {
            return plain;
        };
        let flow = match &view.mode {
            WordedMode::Running { line } => {
                let count = format!("{}/{}", view.step, view.stations.len());
                let name = measure(&view.name, TextStyle::BodyStrong).ceil().min(104.0);
                // From the chip's end: close, the count, the station strip.
                let beside = plain.width - 28.0 - GAP - caption(&count).ceil() - GAP - 64.0 - GAP;
                if caption(line) <= beside - (RUNNING_LEFT + name + GAP) {
                    return plain;
                }
                let lines: Vec<(usize, String)> = wrap(&caption, line, plain.width - RUNNING_LEFT - 12.0)
                    .into_iter()
                    .take(CHIP_LINES)
                    .map(|line| (0, line))
                    .collect();
                let height = CHIP_HEIGHT + lines.len() as f32 * CHIP_TEXT_LINE;
                let flow = ChipFlow { lines, width: plain.width, height, stacked: false };
                return RunLayout { height, flow: Some(flow), ..plain };
            }
            WordedMode::Paused { notice, .. } => {
                let buttons: f32 = PAUSE_BUTTONS
                    .iter()
                    .map(|(label, _)| caption(catalog.text(*label)).ceil() + BUTTON_PADDING * 2.0 + GAP)
                    .sum();
                let count_down = caption(&seconds_text(LONGEST_COUNT_DOWN, catalog)).ceil();
                chip_flow(&caption, &[notice], (12.0 + 10.0 + GAP, GAP + buttons + count_down + 12.0), widest)
            }
            WordedMode::Ended { line, failed, offer, swatch, note } => {
                let pip = if *failed { 10.0 + GAP } else { 0.0 };
                let swatch = if swatch.is_some() { SWATCH + GAP } else { 0.0 };
                let label = |offer| caption(catalog.text(offer_label(offer))).ceil() + BUTTON_PADDING * 2.0 + GAP;
                let button = offer.map_or(0.0, label);
                let words: Vec<&str> = [Some(line), note.as_ref()].into_iter().flatten().map(String::as_str).collect();
                chip_flow(&caption, &words, (12.0 + pip + swatch, GAP + button + CLOSE_SIDE + 4.0), widest)
            }
        };
        RunLayout { width: flow.width.max(MINIMUM_WIDTH).min(widest), height: flow.height, flow: Some(flow) }
    }
}
