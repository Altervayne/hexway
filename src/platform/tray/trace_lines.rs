//! The shell trace's pure half: the line each traced message becomes, and
//! the limiter that lets at most 50 lines through a second and counts the
//! rest, said as one line when the next second opens.

/// The most lines written in one second; the rest are counted.
pub(super) const LINES_PER_SECOND: u32 = 50;
/// How many of a copy's first bytes a line shows.
pub(super) const SHOWN_BYTES: usize = 16;
/// The first registered message; `RegisterWindowMessage` hands out ids from
/// here to `0xFFFF`.
const FIRST_REGISTERED_MESSAGE: u32 = 0xC000;
const SECOND: u64 = 1000;

/// Whether `message` is in the registered-message range.
pub(super) fn is_registered_message(message: u32) -> bool {
    (FIRST_REGISTERED_MESSAGE..=0xFFFF).contains(&message)
}

/// Which of Hexway's windows heard the message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TraceWindow {
    /// The `Shell_TrayWnd`.
    Tray,
    /// Its `TrayNotifyWnd` child.
    Notify,
    /// A bar.
    Bar,
}

impl TraceWindow {
    fn label(self) -> &'static str {
        match self {
            TraceWindow::Tray => "tray",
            TraceWindow::Notify => "notify",
            TraceWindow::Bar => "bar",
        }
    }
}

/// A `WM_COPYDATA`'s kind, its length, and at most its first 16 bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct CopyHeader {
    pub(super) kind: usize,
    pub(super) length: u32,
    pub(super) first_bytes: Vec<u8>,
}

/// One message as the trace says it.
#[derive(Clone, Copy, Debug)]
pub(super) struct TracedMessage<'a> {
    pub(super) window: TraceWindow,
    pub(super) message: u32,
    /// The registered name, for a message in the registered range.
    pub(super) name: Option<&'a str>,
    pub(super) wparam: usize,
    pub(super) lparam: isize,
    pub(super) copy: Option<&'a CopyHeader>,
}

/// The line for one message: the window, the message, its registered name
/// quoted, both parameters in hex, then a copy's header and first bytes.
pub(super) fn message_line(traced: &TracedMessage<'_>) -> String {
    let mut line = format!("hexway: trace: {} 0x{:04X}", traced.window.label(), traced.message);
    if let Some(name) = traced.name {
        line.push_str(&format!(" \"{name}\""));
    }
    line.push_str(&format!(" wparam 0x{:X} lparam 0x{:X}", traced.wparam, traced.lparam as usize));
    if let Some(copy) = traced.copy {
        line.push_str(&format!(" copydata dwData 0x{:X} cbData {}", copy.kind, copy.length));
        if !copy.first_bytes.is_empty() {
            line.push_str(" bytes");
            for byte in copy.first_bytes.iter().take(SHOWN_BYTES) {
                line.push_str(&format!(" {byte:02X}"));
            }
        }
    }
    line
}

/// The line said the first time a known copy kind arrives at `window`.
pub(super) fn known_kind_line(window: TraceWindow, kind: usize) -> String {
    format!("hexway: trace: {} copydata dwData 0x{kind:X} is a known kind (said once)", window.label())
}

/// The line that counts the lines the last full second held back.
pub(super) fn held_back_line(count: u32) -> String {
    format!("hexway: trace: {count} more lines held back")
}

/// What the limiter lets through for one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Admission {
    /// Whether this line is written.
    pub(super) write: bool,
    /// Lines the last second held back, to be said before this one.
    pub(super) held_back: Option<u32>,
}

/// Counts lines in one-second windows, each opened by the first line after
/// the last one ended.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct TraceLimiter {
    second_began: Option<u64>,
    written: u32,
    held_back: u32,
}

impl TraceLimiter {
    /// Whether a line at `now` (milliseconds) is written, and the count the
    /// second before it held back, said once when a new second opens.
    pub(super) fn admit(&mut self, now: u64) -> Admission {
        let mut held_back = None;
        let ended = self.second_began.is_none_or(|began| now.saturating_sub(began) >= SECOND);
        if ended {
            if self.held_back > 0 {
                held_back = Some(self.held_back);
            }
            *self = TraceLimiter { second_began: Some(now), written: 0, held_back: 0 };
        }
        if self.written < LINES_PER_SECOND {
            self.written += 1;
            Admission { write: true, held_back }
        } else {
            self.held_back += 1;
            Admission { write: false, held_back }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        Admission, CopyHeader, LINES_PER_SECOND, TraceLimiter, TraceWindow, TracedMessage, held_back_line,
        is_registered_message, known_kind_line, message_line,
    };

    #[test]
    fn fifty_lines_pass_in_a_second_and_the_rest_are_counted_once_the_next_opens() {
        let mut limiter = TraceLimiter::default();
        for index in 0..LINES_PER_SECOND {
            assert_eq!(limiter.admit(u64::from(index)), Admission { write: true, held_back: None });
        }
        for _ in 0..7 {
            assert_eq!(limiter.admit(999), Admission { write: false, held_back: None });
        }
        assert_eq!(limiter.admit(1000), Admission { write: true, held_back: Some(7) });
        // The count is said once, and a second that held nothing back says nothing.
        assert_eq!(limiter.admit(1001), Admission { write: true, held_back: None });
        assert_eq!(limiter.admit(5000), Admission { write: true, held_back: None });
    }

    #[test]
    fn a_second_opens_at_its_first_line_not_on_a_fixed_grid() {
        let mut limiter = TraceLimiter::default();
        assert!(limiter.admit(900).write);
        for _ in 1..LINES_PER_SECOND {
            assert!(limiter.admit(1500).write);
        }
        assert!(!limiter.admit(1899).write);
        assert_eq!(limiter.admit(1900), Admission { write: true, held_back: Some(1) });
    }

    #[test]
    fn a_registered_message_line_carries_its_name_and_both_parameters_in_hex() {
        let traced = TracedMessage {
            window: TraceWindow::Tray,
            message: 0xC0A1,
            name: Some("TaskbarButtonCreated"),
            wparam: 0x2A,
            lparam: -1,
            copy: None,
        };
        assert_eq!(
            message_line(&traced),
            "hexway: trace: tray 0xC0A1 \"TaskbarButtonCreated\" wparam 0x2A lparam 0xFFFFFFFFFFFFFFFF"
        );
        let plain = TracedMessage { window: TraceWindow::Notify, message: 0x46, name: None, wparam: 0, lparam: 0x10, ..traced };
        assert_eq!(message_line(&plain), "hexway: trace: notify 0x0046 wparam 0x0 lparam 0x10");
    }

    #[test]
    fn a_copy_line_shows_its_kind_length_and_at_most_sixteen_bytes() {
        let copy = CopyHeader { kind: 7, length: 520, first_bytes: (0..20).collect() };
        let traced = TracedMessage {
            window: TraceWindow::Tray,
            message: 0x4A,
            name: None,
            wparam: 0x30A2C,
            lparam: 0x5F00,
            copy: Some(&copy),
        };
        assert_eq!(
            message_line(&traced),
            concat!(
                "hexway: trace: tray 0x004A wparam 0x30A2C lparam 0x5F00 copydata dwData 0x7 cbData 520",
                " bytes 00 01 02 03 04 05 06 07 08 09 0A 0B 0C 0D 0E 0F"
            )
        );
        let empty = CopyHeader { kind: 9, length: 0, first_bytes: Vec::new() };
        let traced = TracedMessage { copy: Some(&empty), ..traced };
        assert!(message_line(&traced).ends_with("copydata dwData 0x9 cbData 0"));
    }

    #[test]
    fn the_known_kind_and_held_back_lines_and_the_registered_range() {
        assert_eq!(
            known_kind_line(TraceWindow::Tray, 1),
            "hexway: trace: tray copydata dwData 0x1 is a known kind (said once)"
        );
        assert_eq!(held_back_line(12), "hexway: trace: 12 more lines held back");
        let bar = TracedMessage { window: TraceWindow::Bar, message: 0xFFFF, name: None, wparam: 0, lparam: 0, copy: None };
        assert_eq!(message_line(&bar), "hexway: trace: bar 0xFFFF wparam 0x0 lparam 0x0");
        assert!(is_registered_message(0xC000) && is_registered_message(0xFFFF));
        assert!(!is_registered_message(0xBFFF) && !is_registered_message(0x1_0000));
    }
}
