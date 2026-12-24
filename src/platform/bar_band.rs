//! Whether a bar really stands in the top-most band, read from the z-order
//! rather than from its style: a bar can keep `WS_EX_TOPMOST` and still sit
//! below ordinary windows, whose shadows then fall on it. A bar not stepped
//! aside that is found below a shown ordinary window goes back into the band,
//! just under the lowest shown top-most window above the highest such
//! ordinary window, of any program, or at the band's top when none shows.
//! Every always-on-top window and every Hexway surface above it (Start, its
//! shadow, a flyout, a chip, an overlay) so stays above it. It never
//! activates. When the same window still stands above the bar once it is put
//! back, that window is of a band above the top-most one and is left there;
//! when another does, the bar leaves the band and enters it again once.

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{HWND_NOTOPMOST, HWND_TOPMOST, IsWindowVisible};

// -- Crate Imports --
use super::bar_band_reading::{AboveBar, has_topmost_style, note_above_band, read_above, stack_after};
use super::foreign::traced_window;
use super::window::WindowHandle;
use super::window_roles::WindowRole;
use super::window_state::{hexway_role, window_state_mut};

/// What started a check of a bar's place in the z-order, as its line says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandCause {
    WindowsChanged,
    FullscreenChanged,
    BarsLaidOut,
    StartOpening,
    StartClosed,
    ScreenToolClosed,
    MarkedFullscreen,
    ShellRestarted,
}

impl BandCause {
    fn phrase(self) -> &'static str {
        match self {
            BandCause::WindowsChanged => "a change of windows",
            BandCause::FullscreenChanged => "a fullscreen window opening or closing",
            BandCause::BarsLaidOut => "the bars' layout",
            BandCause::StartOpening => "Start opening",
            BandCause::StartClosed => "Start closing",
            BandCause::ScreenToolClosed => "a screen tool closing",
            BandCause::MarkedFullscreen => "a change of the windows marked fullscreen",
            BandCause::ShellRestarted => "an Explorer restart",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BandVerdict {
    InBand,
    /// Below a shown ordinary window: the lowest one above the bar.
    Buried { first_normal: isize },
}

/// Where a buried bar goes back into the band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BandEntry {
    Keep,
    /// Just under the window with these bits.
    Beneath(isize),
    Top,
}

/// What the first placement of a buried bar leaves to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FirstTry {
    Back,
    /// The window the bar was below still stands above it: it is of a band
    /// above the top-most one.
    AboveBand,
    /// Leave the band and enter it again.
    Again,
}

/// What putting a buried bar back did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Repair {
    Back,
    /// Back only once it left the band first.
    BackAfterLeaving,
    AboveBand,
    /// Still buried, with the error of the move that failed, if one did.
    StayedBelow(Option<u32>),
}

/// Check that `bar` stands in the top-most band and put it back when it does
/// not, saying so once each time it is found buried after standing in the
/// band. A bar stepped aside for a fullscreen window, or hidden, is left
/// where it is. The caller skips this while a screen tool holds the bars.
pub fn check_bar_band(bar: WindowHandle, cause: BandCause) {
    let raw = bar.hwnd();
    let Some(stepped_aside) = window_state_mut(raw).map(|state| state.stepped_aside) else {
        return;
    };
    // SAFETY: a plain read of a window owned by this thread.
    let checked = checks_band(stepped_aside, unsafe { IsWindowVisible(raw) }.as_bool());
    let above = if checked { read_above(raw) } else { Vec::new() };
    let verdict = band_verdict(&above);
    let mut says = false;
    if let Some(state) = window_state_mut(raw) {
        let buried = verdict != BandVerdict::InBand;
        (says, state.band_buried_said) = band_said(state.band_buried_said, checked, buried);
    }
    let BandVerdict::Buried { first_normal } = verdict else {
        return;
    };
    let topmost_style = has_topmost_style(raw);
    let repair = put_back(raw, first_normal, band_entry(&above, verdict));
    if says {
        let window = HWND(first_normal as *mut core::ffi::c_void);
        let named = hexway_role(window).map_or_else(|| traced_window(window), |role| format!("Hexway's {}", role_name(role)));
        eprintln!("{}", buried_line(cause.phrase(), &named, topmost_style, repair));
    }
}

/// Whether a bar's place is checked: one in the band by Hexway's own
/// account, and shown.
fn checks_band(stepped_aside: bool, bar_shown: bool) -> bool {
    !stepped_aside && bar_shown
}

/// Whether a check says the bar is buried, and the flag it leaves: said once
/// each time it is found buried after a check found it in the band. A check
/// skipped, as while the bar is stepped aside, leaves the flag as it was.
fn band_said(said_before: bool, checked: bool, buried: bool) -> (bool, bool) {
    if !checked {
        return (false, said_before);
    }
    (buried && !said_before, buried)
}

/// Whether the windows above a bar, lowest first, leave it in the band: none
/// of them is a shown ordinary window.
fn band_verdict(above: &[AboveBar]) -> BandVerdict {
    above
        .iter()
        .find(|window| window.is_ordinary())
        .map_or(BandVerdict::InBand, |window| BandVerdict::Buried { first_normal: window.bits })
}

/// Where a buried bar enters the band: under the lowest shown top-most
/// window above the highest ordinary one, or at the band's top.
fn band_entry(above: &[AboveBar], verdict: BandVerdict) -> BandEntry {
    if verdict == BandVerdict::InBand {
        return BandEntry::Keep;
    }
    let band_start = above.iter().rposition(|window| window.is_ordinary()).map_or(0, |index| index + 1);
    above[band_start..]
        .iter()
        .find(|window| window.shown && window.topmost)
        .map_or(BandEntry::Top, |window| BandEntry::Beneath(window.bits))
}

/// What is left to do once the first placement (`placed`) of a bar that sat
/// below `first_normal` reads `after`.
fn after_first_try(placed: bool, first_normal: isize, after: BandVerdict) -> FirstTry {
    match after {
        BandVerdict::InBand => FirstTry::Back,
        BandVerdict::Buried { first_normal: still } if placed && still == first_normal => FirstTry::AboveBand,
        BandVerdict::Buried { .. } => FirstTry::Again,
    }
}

/// Whether a bar that `left` the band and failed to enter it again
/// (`entered`) is put at the band's top, so it never ends out of the band.
fn rescues(left: bool, entered: bool) -> bool {
    left && !entered
}

/// Put a bar buried below `first_normal` back at `entry`, then read whether
/// it took.
fn put_back(bar: HWND, first_normal: isize, entry: BandEntry) -> Repair {
    let insert_after = match entry {
        BandEntry::Keep => return Repair::Back,
        BandEntry::Beneath(bits) => HWND(bits as *mut core::ffi::c_void),
        BandEntry::Top => HWND_TOPMOST,
    };
    let first = stack_after(bar, insert_after);
    match after_first_try(first.is_ok(), first_normal, band_verdict(&read_above(bar))) {
        FirstTry::Back => return Repair::Back,
        FirstTry::AboveBand => {
            note_above_band(first_normal);
            return Repair::AboveBand;
        }
        FirstTry::Again => {}
    }
    let left = stack_after(bar, HWND_NOTOPMOST);
    let mut entered = left.and_then(|()| stack_after(bar, insert_after));
    if rescues(left.is_ok(), entered.is_ok()) {
        entered = stack_after(bar, HWND_TOPMOST);
    }
    if entered.is_ok() && band_verdict(&read_above(bar)) == BandVerdict::InBand {
        return Repair::BackAfterLeaving;
    }
    Repair::StayedBelow(entered.err().or(first.err()))
}

/// What a Hexway window of `role` is called in a line.
fn role_name(role: WindowRole) -> &'static str {
    match role {
        WindowRole::Bar => "bar",
        WindowRole::Popup => "Start",
        WindowRole::Shadow => "Start shadow",
        WindowRole::Drag => "dragged tile",
        WindowRole::Chip => "chip",
        WindowRole::Flyout => "flyout",
        WindowRole::Outline => "outline",
        WindowRole::Mark => "recording mark",
        WindowRole::Host => "host window",
        WindowRole::Settings => "settings window",
        WindowRole::Overlay => "screen tool overlay",
        WindowRole::Ring => "quick ring",
    }
}

/// The line a buried bar's check says.
fn buried_line(cause: &str, named: &str, topmost_style: bool, repair: Repair) -> String {
    let style = if topmost_style { "set" } else { "clear" };
    let outcome = match repair {
        Repair::Back => "; put back in the top-most band".to_owned(),
        Repair::BackAfterLeaving => "; put back in the top-most band once it left it".to_owned(),
        Repair::AboveBand => "; that window stands above the top-most band, so it is left there".to_owned(),
        Repair::StayedBelow(Some(code)) => format!("; it stayed below (error 0x{code:08X})"),
        Repair::StayedBelow(None) => "; it stayed below".to_owned(),
    };
    format!("hexway: after {cause}, a bar not stepped aside sat below {named}, its top-most style {style}{outcome}")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        AboveBar, BandCause, BandEntry, BandVerdict, FirstTry, Repair, WindowRole, after_first_try, band_entry,
        band_said, band_verdict, buried_line, checks_band, rescues, role_name,
    };

    fn normal(bits: isize) -> AboveBar {
        AboveBar { bits, shown: true, topmost: false, above_band: false }
    }

    fn hidden(bits: isize) -> AboveBar {
        AboveBar { bits, shown: false, topmost: false, above_band: false }
    }

    fn topmost(bits: isize) -> AboveBar {
        AboveBar { bits, shown: true, topmost: true, above_band: false }
    }

    fn shell(bits: isize) -> AboveBar {
        AboveBar { bits, shown: true, topmost: false, above_band: true }
    }

    #[test]
    fn only_a_shown_ordinary_window_above_buries_a_bar() {
        assert_eq!(band_verdict(&[]), BandVerdict::InBand, "nothing above");
        assert_eq!(band_verdict(&[topmost(1), topmost(2)]), BandVerdict::InBand, "all top-most");
        assert_eq!(band_verdict(&[hidden(1), topmost(2)]), BandVerdict::InBand, "hidden, cloaked or minimized");
        assert_eq!(band_verdict(&[topmost(1), shell(2)]), BandVerdict::InBand, "quick settings above the band");
        assert_eq!(band_verdict(&[normal(1)]), BandVerdict::Buried { first_normal: 1 }, "a shown ordinary window");
        assert_eq!(
            band_verdict(&[hidden(1), shell(9), normal(2), normal(3), topmost(4)]),
            BandVerdict::Buried { first_normal: 2 },
            "the lowest shown ordinary window is named"
        );
    }

    #[test]
    fn a_bar_is_checked_only_in_the_band_and_shown() {
        assert!(checks_band(false, true));
        assert!(!checks_band(true, true), "stepped aside for a fullscreen window");
        assert!(!checks_band(false, false), "hidden");
        assert!(!checks_band(true, false));
    }

    #[test]
    fn a_buried_bar_is_said_once_until_it_is_found_in_the_band_again() {
        let mut said = false;
        let mut lines = Vec::new();
        for buried in [true, true, true, false, false, true, true] {
            let says;
            (says, said) = band_said(said, true, buried);
            lines.push(says);
        }
        assert_eq!(lines, [true, false, false, false, false, true, false]);
    }

    #[test]
    fn a_step_aside_neither_ends_nor_starts_an_episode() {
        // (checked, buried): buried, stepped aside, back and still buried,
        // then in the band, aside again, and buried once more.
        let steps = [(true, true), (false, false), (true, true), (true, false), (false, false), (true, true)];
        let mut said = false;
        let mut lines = Vec::new();
        for (checked, buried) in steps {
            let says;
            (says, said) = band_said(said, checked, buried);
            lines.push(says);
        }
        assert_eq!(lines, [true, false, false, false, false, true]);
    }

    #[test]
    fn a_buried_bar_enters_the_band_under_the_lowest_top_most_window_above_it() {
        let buried = |above: &[AboveBar]| band_entry(above, band_verdict(above));
        assert_eq!(buried(&[normal(1), topmost(10)]), BandEntry::Beneath(10), "Start");
        assert_eq!(buried(&[normal(1), topmost(20), topmost(10)]), BandEntry::Beneath(20), "a flyout under Start");
        assert_eq!(
            buried(&[normal(1), topmost(30), topmost(10)]),
            BandEntry::Beneath(30),
            "a picture-in-picture or Task Manager window stays above"
        );
        assert_eq!(buried(&[normal(1), hidden(2), topmost(40)]), BandEntry::Beneath(40), "a tooltip stays above");
        assert_eq!(buried(&[normal(1)]), BandEntry::Top, "nothing top-most above");
        assert_eq!(buried(&[normal(1), normal(6), shell(7)]), BandEntry::Top, "the settings window, then quick settings");
        assert_eq!(buried(&[normal(1), normal(30), normal(8)]), BandEntry::Top, "a panel held out of the band");
        assert_eq!(buried(&[topmost(40), normal(1), normal(2)]), BandEntry::Top, "a top-most window below an ordinary one");
        assert_eq!(band_entry(&[topmost(2)], BandVerdict::InBand), BandEntry::Keep, "in the band");
    }

    #[test]
    fn the_same_window_still_above_after_a_placement_is_of_a_higher_band() {
        let buried = |bits| BandVerdict::Buried { first_normal: bits };
        assert_eq!(after_first_try(true, 7, BandVerdict::InBand), FirstTry::Back);
        assert_eq!(after_first_try(true, 7, buried(7)), FirstTry::AboveBand);
        assert_eq!(after_first_try(true, 7, buried(8)), FirstTry::Again, "another window above");
        assert_eq!(after_first_try(false, 7, buried(7)), FirstTry::Again, "the placement failed");
    }

    #[test]
    fn a_bar_that_left_the_band_and_could_not_enter_it_again_goes_to_its_top() {
        assert!(rescues(true, false));
        assert!(!rescues(true, true), "entered again");
        assert!(!rescues(false, false), "never left");
        assert!(!rescues(false, true));
    }

    #[test]
    fn each_cause_has_its_own_ascii_phrase() {
        let causes = [
            BandCause::WindowsChanged,
            BandCause::FullscreenChanged,
            BandCause::BarsLaidOut,
            BandCause::StartOpening,
            BandCause::StartClosed,
            BandCause::ScreenToolClosed,
            BandCause::MarkedFullscreen,
            BandCause::ShellRestarted,
        ];
        for (index, cause) in causes.iter().enumerate() {
            let phrase = cause.phrase();
            assert!(!phrase.is_empty() && phrase.is_ascii(), "{cause:?}");
            assert!(causes[index + 1..].iter().all(|other| other.phrase() != phrase), "{cause:?}");
        }
    }

    #[test]
    fn a_hexway_window_is_named_by_its_role() {
        assert_eq!(role_name(WindowRole::Settings), "settings window");
        assert_eq!(role_name(WindowRole::Popup), "Start");
        assert!(buried_line("x", &format!("Hexway's {}", role_name(WindowRole::Flyout)), true, Repair::Back)
            .contains("sat below Hexway's flyout, "));
    }

    #[test]
    fn the_line_names_the_cause_the_window_the_style_and_the_outcome() {
        assert_eq!(
            buried_line("a change of windows", "Chrome_WidgetWin_1/claude.exe", true, Repair::Back),
            "hexway: after a change of windows, a bar not stepped aside sat below Chrome_WidgetWin_1/claude.exe, \
             its top-most style set; put back in the top-most band"
        );
        assert_eq!(
            buried_line("Start closing", "A/b.exe", false, Repair::BackAfterLeaving),
            "hexway: after Start closing, a bar not stepped aside sat below A/b.exe, its top-most style clear; \
             put back in the top-most band once it left it"
        );
        assert!(buried_line("x", "A/b.exe", true, Repair::AboveBand)
            .ends_with("; that window stands above the top-most band, so it is left there"));
        assert!(buried_line("x", "A/b.exe", true, Repair::StayedBelow(Some(5))).ends_with("; it stayed below (error 0x00000005)"));
        assert!(buried_line("x", "A/b.exe", true, Repair::StayedBelow(None)).ends_with("; it stayed below"));
    }
}
