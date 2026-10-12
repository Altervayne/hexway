//! What Quiet mode and Focus hold back, and the line that says what came in
//! when they end. A watch's line waits; a line about safety (the Bluetooth
//! guard, a change Start's reach depends on) is never held, since a guard
//! that waits silently would act without the person knowing. The apps that
//! asked for attention meanwhile are named once each on the end line, on
//! screen only. Nothing held is dropped: each line follows the end line.

// -- Crate Imports --
use super::quiet_state::{Calm, minutes_run};
use crate::ui::copy::{FOCUS_DONE, Phrase, QUIET_ENDED, SENTENCES, WANTED_YOU};

/// The most apps the end line names.
const MOST_NAMED: usize = 4;

/// What a line on the run chip is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum LineKind {
    /// A watched window did what it was watched for.
    Watch,
    /// The Bluetooth guard, or a change Start's reach depends on.
    Safety,
}

/// The lines held back and the apps that asked for attention while the bar
/// was calm.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) struct HeldLines {
    lines: Vec<Phrase>,
    wanted: Vec<String>,
}

impl HeldLines {
    /// `line` to say now, or `None` when the calm holds it until it ends.
    pub(in crate::app) fn offer(&mut self, kind: LineKind, line: Phrase, calm: Calm) -> Option<Phrase> {
        match kind {
            LineKind::Watch if calm.is_on() => {
                self.lines.push(line);
                None
            }
            LineKind::Watch | LineKind::Safety => Some(line),
        }
    }

    /// The app `name` asked for attention: kept, once, while the bar is calm.
    pub(in crate::app) fn wanted(&mut self, name: String, calm: Calm) {
        if calm.is_on() && !name.is_empty() && !self.wanted.contains(&name) {
            self.wanted.push(name);
        }
    }

    /// The calm `ended` ended at `now`, `remaining` calming the bar from
    /// now on: the line saying what came in, then every line held, in order.
    /// Quiet mode with nothing come in says nothing; Focus always says it is
    /// done, and while another calm remains the lines it held wait for that
    /// one to end.
    pub(in crate::app) fn ended(&mut self, ended: Calm, now: i64, remaining: Calm) -> Vec<Phrase> {
        if remaining.is_on() && !matches!(ended, Calm::Focus { .. }) {
            return Vec::new();
        }
        let lines = if remaining.is_on() { Vec::new() } else { std::mem::take(&mut self.lines) };
        let wanted = std::mem::take(&mut self.wanted);
        let opening = match ended {
            Calm::Off => return lines,
            Calm::Focus { started, until } => {
                Phrase::new(FOCUS_DONE).with("minutes", minutes_run(started, until, now).to_string())
            }
            Calm::Quiet(_) | Calm::Presenting if lines.is_empty() && wanted.is_empty() => return Vec::new(),
            Calm::Quiet(_) | Calm::Presenting => Phrase::new(QUIET_ENDED),
        };
        let summary = if wanted.is_empty() {
            opening
        } else {
            let names: Vec<String> = wanted.into_iter().take(MOST_NAMED).collect();
            let named = Phrase::new(WANTED_YOU).with("names", names.join(", "));
            Phrase::new(SENTENCES).with_phrase("first", opening).with_phrase("next", named)
        };
        std::iter::once(summary).chain(lines).collect()
    }
}
