//! Two things a popped-out bar says by itself. The first time ever it pops
//! out on a screen, it starts out shown, and a line on it tells how to bring
//! it back ("Rest the pointer on the edge, or press" Start's hotkey); the
//! line goes when the pointer first leaves the bar, and that screen never
//! says it again: every later launch or rebuild starts the bar hidden. And when an app
//! newly asks for attention, or newly fails or pauses, and the person asked
//! for it, a hidden bar shows for a few seconds, unless the pointer is
//! already near that edge; a call sent again after a restart shows nothing.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use super::super::screens::NoticeWindow;
use super::HIDE_TIMER;
use crate::config::StateFile;
use crate::platform::{HotkeyRegistration, cursor_position};
use crate::render::DpiScale;
use crate::ui::NoticeChip;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

/// How long an app's call for attention shows the bar, and how near its
/// edge, in DIPs, the pointer keeps it from showing.
const ATTENTION_SHOW: Duration = Duration::from_secs(3);
const ATTENTION_REACH: f32 = 48.0;

impl AppState {
    /// The notice name the first line goes under for the bar at `index`:
    /// its screen's record, when the screen has one.
    fn first_line_notice(&self, index: usize) -> Option<String> {
        let device = &self.bars[index].monitor_device_name;
        let record = self
            .settings
            .screens
            .iter()
            .find(|screen| screen.monitor.device_name.eq_ignore_ascii_case(device))?
            .record
            .clone()?;
        Some(format!("pop_out.{record}"))
    }

    /// Whether the bar at `index` popped out on its screen before: its first
    /// line was answered, or its screen has no record to remember it by. Only
    /// the very first time does a bar start out shown.
    pub(super) fn pop_out_seen(&self, index: usize) -> bool {
        seen(self.first_line_notice(index), &self.screens.state)
    }

    /// Say on the bar at `index`, just popped out, how to bring it back,
    /// unless its screen said so before.
    pub(super) fn offer_pop_out_line(&mut self, index: usize) {
        let Some(notice) = self.first_line_notice(index) else {
            return;
        };
        let device = &self.bars[index].monitor_device_name;
        if self.screens.state.dismissed(&notice)
            || self.render_device_lost
            || self.screens.guard_on(device)
        {
            return;
        }
        let words = match self.hotkey.as_ref().map(HotkeyRegistration::chord) {
            Some(chord) => Phrase::new(copy::POP_OUT_LINE_HOTKEY).with_chord("chord", chord),
            None => Phrase::new(copy::POP_OUT_LINE),
        };
        let chip = NoticeChip::new(
            words.render(self.catalog()),
            Vec::new(),
            self.settings.effective.look.bar_style,
        );
        let bar = &self.bars[index];
        let shown = NoticeWindow::new(&self.render_device, chip, bar, self.motion_scale).and_then(|mut line| {
            line.place_and_draw(&self.render_device, &self.settings.palette, bar)?;
            Ok(line)
        });
        match shown {
            Ok(line) => self.screens.pop_out_line = Some(line),
            Err(error) => self.note_render_failure("pop out line failed", &error),
        }
    }

    /// The first line follows its bar: it moves with the bar to another
    /// edge, and goes, unsaid, with the bar, when the bar no longer pops out,
    /// or while a change waiting to be kept shows its chip there: one notice
    /// to a bar.
    pub(in crate::app::state) fn follow_pop_out_line(&mut self) {
        let Some(line) = self.screens.pop_out_line.as_ref() else {
            return;
        };
        let index = self.bars.iter().position(|bar| {
            bar.handle == line.bar
                && bar.pop.is_some()
                && !self.screens.guard_on(&bar.monitor_device_name)
        });
        let Some(index) = index else {
            self.screens.pop_out_line = None;
            return;
        };
        let bar = &self.bars[index];
        if let Some(line) = self.screens.pop_out_line.as_mut()
            && let Err(error) =
                line.place_and_draw(&self.render_device, &self.settings.palette, bar)
        {
            self.note_render_failure("pop out line failed", &error);
        }
    }

    /// The pointer left the bar at `index` for the first time since it
    /// popped out: its line goes for good.
    pub(super) fn end_pop_out_line(&mut self, index: usize) {
        let handle = self.bars[index].handle;
        let said = self
            .screens
            .pop_out_line
            .as_ref()
            .is_some_and(|line| line.bar == handle);
        if !said {
            return;
        }
        let gone = self.screens.pop_out_line.take();
        self.let_notice_go(gone);
        if let Some(notice) = self.first_line_notice(index) {
            self.dismiss_notice(notice);
        }
    }

    /// A new call reached the bar at `index` with the last list (`called`):
    /// shown for a few seconds when asked for and hidden, unless the pointer
    /// is near its edge. A call that only came back, sent again after a
    /// restart, rings nothing.
    pub(super) fn show_for_attention(&mut self, index: usize, called: bool) {
        let Some(pop) = self.bars[index].pop.as_ref() else {
            return;
        };
        if !reveals(called, pop.aside, pop.settings.attention_reveal, self.status.quiet.calm.is_on()) {
            return;
        }
        let (layered, shown) = (pop.layered, pop.shown);
        // The island of the first button that calls for the person, when the
        // islands show one by one; it shows unless it is out already.
        let bar = &self.bars[index].bar;
        let island = bar
            .call_beads()
            .first()
            .and_then(|(centre, _)| bar.island_at(*centre));
        let hidden = match island {
            Some(island) if layered => self.hiding_islands(index).contains(&island),
            _ => !shown,
        };
        if !hidden || self.start_over_dock(index) || self.pointer_near_edge(index) {
            return;
        }
        self.show_popped_at(index, island);
        let instance = &mut self.bars[index];
        if let Some(pop) = instance.pop.as_mut() {
            pop.staying = false;
            pop.hide_armed = true;
        }
        if instance
            .handle
            .start_interval_timer(HIDE_TIMER, ATTENTION_SHOW)
            .is_err()
        {
            self.on_hide_due(index);
        }
    }

    /// Whether the pointer is within reach of the bar's screen edge, along
    /// the bar.
    fn pointer_near_edge(&self, index: usize) -> bool {
        let instance = &self.bars[index];
        let bar = instance.band();
        let reach = DpiScale::from_dots_per_inch(instance.dpi).logical_to_physical(ATTENTION_REACH);
        let Some(point) = cursor_position() else {
            return false;
        };
        let along = if instance.spec.edge.is_horizontal() {
            point.x >= bar.left && point.x < bar.right
        } else {
            point.y >= bar.top && point.y < bar.bottom
        };
        let near = match instance.spec.edge {
            crate::config::DockEdge::Bottom => point.y >= bar.bottom - reach,
            crate::config::DockEdge::Top => point.y < bar.top + reach,
            crate::config::DockEdge::Left => point.x < bar.left + reach,
            crate::config::DockEdge::Right => point.x >= bar.right - reach,
        };
        along && near
    }
}

/// Whether a bar shows for a call: one new with the last list (`called`),
/// the bar not stepped aside, the person asked for it (`asked`), and nothing
/// calms the bar.
fn reveals(called: bool, aside: bool, asked: bool, calm: bool) -> bool {
    called && !aside && asked && !calm
}

/// Whether a bar whose first line goes under `notice` popped out before:
/// that line was answered, or there is no record to remember it by.
fn seen(notice: Option<String>, state: &StateFile) -> bool {
    notice.is_none_or(|notice| state.dismissed(&notice))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{reveals, seen};
    use crate::config::StateFile;

    #[test]
    fn a_bar_starts_shown_only_the_first_time_on_a_screen_with_a_record() {
        let mut state = StateFile::default();
        assert!(
            !seen(Some("pop_out.aa".to_owned()), &state),
            "the very first time"
        );
        assert!(seen(None, &state), "no record to remember it by");
        state.dismiss("pop_out.aa");
        assert!(seen(Some("pop_out.aa".to_owned()), &state));
        assert!(
            !seen(Some("pop_out.bb".to_owned()), &state),
            "another screen"
        );
    }

    #[test]
    fn only_a_new_call_reveals_the_bar_and_never_a_replayed_one() {
        assert!(reveals(true, false, true, false));
        assert!(!reveals(false, false, true, false), "sent again after a restart: no reveal, switch on or not");
        assert!(!reveals(true, true, true, false), "stepped aside for a fullscreen app");
        assert!(!reveals(true, false, false, false), "attention_reveal off");
        assert!(!reveals(true, false, true, true), "calm");
    }
}
