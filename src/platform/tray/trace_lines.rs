//! The shell trace's pure half: the line each traced message becomes, and
//! the limiter that lets at most 50 lines through a second and counts the
//! rest, said as one line when the next second opens.

// -- Crate Imports --
use super::shared_section::SectionFailure;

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

/// The most distinct process image names an ask line lists.
const MOST_IMAGES: usize = 12;
/// `InSendMessageEx`'s flags: the message was sent, notified or called back.
const SENT_FLAG: u32 = 1;
const NOTIFIED_FLAG: u32 = 2;
const CALLBACK_FLAG: u32 = 4;

/// The file name at the end of a process image `path`, when it has one.
pub(super) fn image_file_name(path: &str) -> Option<&str> {
    path.rsplit(['\\', '/']).next().filter(|name| !name.is_empty())
}

/// How the message being handled reached this thread, from the flags
/// `InSendMessageEx` answers: a message not sent to it was posted.
pub(super) fn delivery_word(flags: u32) -> &'static str {
    if flags & SENT_FLAG != 0 {
        "sent"
    } else if flags & NOTIFIED_FLAG != 0 {
        "notified"
    } else if flags & CALLBACK_FLAG != 0 {
        "callback"
    } else {
        "posted"
    }
}

/// The line for one overlay or progress call as it arrived: the message, the
/// app's window, its class, process and the process's image file name (never
/// its title or path), how it was delivered when known (`delivery`), and what
/// the call does (`change`: "overlay set", "overlay cleared", and so on).
pub(super) fn badge_received_line(
    message: u32,
    window: isize,
    class: &str,
    process: Option<u32>,
    image: Option<&str>,
    delivery: Option<&str>,
    change: &str,
) -> String {
    let process = process.map_or_else(|| "none".to_owned(), |id| id.to_string());
    let image = image.map_or_else(|| "unknown".to_owned(), |name| format!("\"{name}\""));
    let delivery = delivery.map_or_else(String::new, |word| format!(" ({word})"));
    format!(
        "hexway: trace: badge: received 0x{message:04X} window 0x{:X} class \"{class}\" pid {process} image {image}{delivery} {change}",
        window as usize
    )
}

/// The line for a call taken: `shown` says whether the window is shown now.
pub(super) fn badge_admitted_line(message: u32, window: isize, shown: bool) -> String {
    let state = if shown { "shown" } else { "hidden" };
    format!("hexway: trace: badge: admitted 0x{message:04X} window 0x{:X} ({state})", window as usize)
}

/// The line for a call refused, and why.
pub(super) fn badge_refused_line(message: u32, window: isize, reason: &str) -> String {
    format!("hexway: trace: badge: refused 0x{message:04X} window 0x{:X}: {reason}", window as usize)
}

/// The process of a window asked: its image file name (`None` when it could
/// not be read) and when it started relative to Hexway's process, in ms
/// (negative: before Hexway; `None` when unknown).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct AskedProcess {
    pub(super) image: Option<String>,
    pub(super) started_ms: Option<i64>,
}

/// The line for `TaskbarButtonCreated` asked of `count` windows; `why` is
/// "take", "show" or "give back". `asked` holds the process of each window
/// asked: the distinct images follow, at most 12 and then how many more, each
/// with the start of its earliest process relative to Hexway's when known.
pub(super) fn button_created_line(count: usize, why: &str, asked: &[AskedProcess]) -> String {
    let mut line = format!("hexway: trace: badge: asked {count} windows for TaskbarButtonCreated ({why})");
    let mut names: Vec<(&str, Option<i64>)> = Vec::new();
    for process in asked {
        let name = process.image.as_deref().unwrap_or("unknown");
        match names.iter_mut().find(|(known, _)| *known == name) {
            Some((_, earliest)) => {
                *earliest = match (*earliest, process.started_ms) {
                    (Some(known), Some(other)) => Some(known.min(other)),
                    (known, other) => known.or(other),
                };
            }
            None => names.push((name, process.started_ms)),
        }
    }
    if names.is_empty() {
        return line;
    }
    let shown: Vec<String> = names
        .iter()
        .take(MOST_IMAGES)
        .map(|(name, started)| started.map_or_else(|| (*name).to_owned(), |ms| format!("{name} ({ms:+} ms)")))
        .collect();
    line.push_str(" images ");
    line.push_str(&shown.join(", "));
    if names.len() > MOST_IMAGES {
        line.push_str(&format!(", +{} more", names.len() - MOST_IMAGES));
    }
    line
}

/// The step that failed when an overlay description's section was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DescriptionFailure {
    /// The section could not be mapped or read.
    Section(SectionFailure),
    /// The region of this many bytes held no readable text: no NUL within the
    /// bound, a short region, a half unit, or text past the cap.
    NoEnd(usize),
}

/// The line for an overlay description refused at its section: the window,
/// the section's handle value, how the call was delivered, and the step that
/// failed (never the text).
pub(super) fn description_refused_line(
    message: u32,
    window: isize,
    section: isize,
    delivery: &str,
    failure: DescriptionFailure,
) -> String {
    let step = match failure {
        DescriptionFailure::Section(SectionFailure::Empty) => "the section value is zero".to_owned(),
        DescriptionFailure::Section(SectionFailure::Map(error)) => format!("map failed, win32 error {error}"),
        DescriptionFailure::Section(SectionFailure::Region) => "mapped, but no readable committed region".to_owned(),
        DescriptionFailure::NoEnd(region) => format!("unreadable text in the {region} byte region"),
    };
    format!(
        "hexway: trace: badge: refused 0x{message:04X} window 0x{:X}: section 0x{:X} ({delivery}): {step}",
        window as usize, section as usize
    )
}

/// The line for `count` windows left unasked for `TaskbarButtonCreated`
/// because `cap` were already waiting.
pub(super) fn asks_dropped_line(count: usize, cap: usize) -> String {
    format!("hexway: trace: badge: {count} windows not asked for TaskbarButtonCreated ({cap} already waiting)")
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
        Admission, AskedProcess, CopyHeader, DescriptionFailure, LINES_PER_SECOND, TraceLimiter, TraceWindow, TracedMessage, asks_dropped_line,
        badge_admitted_line, badge_received_line, badge_refused_line, button_created_line, delivery_word,
        description_refused_line, held_back_line, image_file_name, is_registered_message, known_kind_line, message_line,
        SectionFailure,
    };

    #[test]
    fn the_badge_lines_name_the_call_the_window_and_its_process_and_never_a_title() {
        assert_eq!(
            badge_received_line(0x44F, 0xB0398, "Chrome_WidgetWin_1", Some(4242), Some("Discord.exe"), Some("sent"), "overlay set"),
            "hexway: trace: badge: received 0x044F window 0xB0398 class \"Chrome_WidgetWin_1\" pid 4242 image \"Discord.exe\" (sent) overlay set"
        );
        assert_eq!(
            badge_received_line(0x44F, 0xB0398, "Chrome_WidgetWin_1", Some(4242), None, Some("posted"), "overlay set"),
            "hexway: trace: badge: received 0x044F window 0xB0398 class \"Chrome_WidgetWin_1\" pid 4242 image unknown (posted) overlay set"
        );
        assert_eq!(
            badge_received_line(0x441, 0x10, "", None, None, None, "progress cleared"),
            "hexway: trace: badge: received 0x0441 window 0x10 class \"\" pid none image unknown progress cleared"
        );
        assert_eq!(badge_admitted_line(0x44F, 0xB0398, false), "hexway: trace: badge: admitted 0x044F window 0xB0398 (hidden)");
        assert_eq!(badge_admitted_line(0x440, 0xB0398, true), "hexway: trace: badge: admitted 0x0440 window 0xB0398 (shown)");
        assert_eq!(
            badge_refused_line(0x44F, 0xB0398, "child window"),
            "hexway: trace: badge: refused 0x044F window 0xB0398: child window"
        );
        assert_eq!(
            button_created_line(3, "take", &[]),
            "hexway: trace: badge: asked 3 windows for TaskbarButtonCreated (take)"
        );
        assert_eq!(
            asks_dropped_line(2, 64),
            "hexway: trace: badge: 2 windows not asked for TaskbarButtonCreated (64 already waiting)"
        );
    }

    fn images(names: &[&str]) -> Vec<AskedProcess> {
        names
            .iter()
            .map(|name| AskedProcess { image: (!name.is_empty()).then(|| (*name).to_owned()), started_ms: None })
            .collect()
    }

    fn started(image: &str, started_ms: Option<i64>) -> AskedProcess {
        AskedProcess { image: Some(image.to_owned()), started_ms }
    }

    #[test]
    fn the_ask_line_gives_each_image_its_earliest_start_against_hexways_signed() {
        let asked = [
            started("Discord.exe", Some(-4200)),
            started("chrome.exe", Some(120)),
            started("Discord.exe", Some(-9100)),
            started("chrome.exe", Some(-30)),
            started("Slack.exe", None),
            started("Discord.exe", None),
            AskedProcess { image: None, started_ms: Some(0) },
        ];
        assert_eq!(
            button_created_line(7, "take", &asked),
            concat!(
                "hexway: trace: badge: asked 7 windows for TaskbarButtonCreated (take)",
                " images Discord.exe (-9100 ms), chrome.exe (-30 ms), Slack.exe, unknown (+0 ms)"
            )
        );
        let after = [started("Discord.exe", Some(1500)), started("Discord.exe", None)];
        assert_eq!(
            button_created_line(2, "take", &after),
            "hexway: trace: badge: asked 2 windows for TaskbarButtonCreated (take) images Discord.exe (+1500 ms)"
        );
    }

    #[test]
    fn the_ask_line_says_zero_and_lists_the_distinct_images_cut_at_twelve() {
        assert_eq!(
            button_created_line(0, "take", &[]),
            "hexway: trace: badge: asked 0 windows for TaskbarButtonCreated (take)"
        );
        let few = images(&["Discord.exe", "chrome.exe", "Discord.exe", "", "chrome.exe", ""]);
        assert_eq!(
            button_created_line(6, "take", &few),
            "hexway: trace: badge: asked 6 windows for TaskbarButtonCreated (take) images Discord.exe, chrome.exe, unknown"
        );
        let names: Vec<String> = (1..=12).map(|index| format!("app{index}.exe")).collect();
        let twelve: Vec<&str> = names.iter().map(String::as_str).collect();
        let line = button_created_line(12, "show", &images(&twelve));
        assert!(line.ends_with("app11.exe, app12.exe"), "{line}");
        let mut more = twelve.clone();
        more.extend(["extra1.exe", "app3.exe", "extra2.exe", "extra3.exe"]);
        let line = button_created_line(16, "take", &images(&more));
        assert!(line.ends_with("app12.exe, +3 more"), "{line}");
        assert!(!line.contains("extra"), "{line}");
    }

    #[test]
    fn an_image_is_the_file_name_of_its_path_and_a_call_is_sent_posted_notified_or_a_callback() {
        assert_eq!(image_file_name("C:\\Users\\a\\AppData\\Local\\Discord\\app-1\\Discord.exe"), Some("Discord.exe"));
        assert_eq!(image_file_name("Discord.exe"), Some("Discord.exe"));
        assert_eq!(image_file_name("C:/x/y.exe"), Some("y.exe"));
        assert_eq!((image_file_name(""), image_file_name("C:\\dir\\")), (None, None));
        assert_eq!(delivery_word(0), "posted");
        assert_eq!(delivery_word(1), "sent");
        assert_eq!(delivery_word(2), "notified");
        assert_eq!(delivery_word(4), "callback");
    }

    #[test]
    fn a_refused_description_names_the_step_that_failed_the_section_and_how_it_arrived() {
        let line = |delivery: &str, failure: DescriptionFailure| description_refused_line(0x455, 0xB0398, 0x1A4, delivery, failure);
        assert_eq!(
            line("sent", DescriptionFailure::Section(SectionFailure::Map(6))),
            "hexway: trace: badge: refused 0x0455 window 0xB0398: section 0x1A4 (sent): map failed, win32 error 6"
        );
        assert_eq!(
            line("posted", DescriptionFailure::NoEnd(4096)),
            "hexway: trace: badge: refused 0x0455 window 0xB0398: section 0x1A4 (posted): unreadable text in the 4096 byte region"
        );
        assert_eq!(
            line("sent", DescriptionFailure::Section(SectionFailure::Region)),
            "hexway: trace: badge: refused 0x0455 window 0xB0398: section 0x1A4 (sent): mapped, but no readable committed region"
        );
        assert_eq!(
            line("sent", DescriptionFailure::Section(SectionFailure::Empty)),
            "hexway: trace: badge: refused 0x0455 window 0xB0398: section 0x1A4 (sent): the section value is zero"
        );
    }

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
