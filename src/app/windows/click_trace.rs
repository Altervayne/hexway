//! The click trace's lines for a window button: what the button held, how
//! each of its windows showed at the click, and what the click did or why it
//! did nothing; what a launch from the button ran; and what the check after
//! a pinned click (`click_net`) decided. A window is named by its handle and
//! program file, never its title.

// -- Std Imports --
use std::fmt;

// -- Crate Imports --
use super::click_net::{Arming, NetEvent};
use super::clicks::{ButtonState, ClickAct, ClickButton, ClickInput};
use super::slot_launch::SlotLaunch;
use crate::config::TileTarget;
use crate::platform::WindowPresence;

/// One window a button holds, as the trace shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct TracedWindow<'line> {
    pub(in crate::app) bits: isize,
    /// Its program's file name.
    pub(in crate::app) file: &'line str,
    /// `None` for a handle that names no window now.
    pub(in crate::app) presence: Option<WindowPresence>,
    pub(in crate::app) asked_off: bool,
    pub(in crate::app) held: bool,
}

/// Why a click on a window button did nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Idle {
    /// The second click of a double-click after a switch or a minimize.
    DoubleClick,
    /// The second click of a double-click after a launch.
    JustLaunched,
    /// The open picker only closes.
    PickerCloses,
}

/// What a click on a window button did, as the trace names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum TracedAct {
    Activate(isize),
    /// Brought back a minimized window.
    Restore(isize),
    /// Ctrl: the next window of the app.
    Cycle(isize),
    Minimize(isize),
    Launch { new_window: bool, elevated: bool },
    Picker,
    Nothing(Idle),
}

/// The trace's name for `act`, decided for the button `button` with `input`;
/// `minimized` says whether a window is minimized now.
pub(in crate::app) fn traced_act(
    act: ClickAct,
    input: ClickInput,
    button: &ButtonState<'_>,
    minimized: impl Fn(isize) -> bool,
) -> TracedAct {
    match act {
        ClickAct::Launch { elevated } => TracedAct::Launch {
            new_window: input.button == ClickButton::Middle || input.shift,
            elevated,
        },
        ClickAct::Activate(bits) if input.control => TracedAct::Cycle(bits),
        ClickAct::Activate(bits) if minimized(bits) => TracedAct::Restore(bits),
        ClickAct::Activate(bits) => TracedAct::Activate(bits),
        ClickAct::Minimize(bits) => TracedAct::Minimize(bits),
        ClickAct::OpenPicker => TracedAct::Picker,
        ClickAct::Nothing if button.windows.is_empty() => TracedAct::Nothing(Idle::JustLaunched),
        ClickAct::Nothing if button.just_activated => TracedAct::Nothing(Idle::DoubleClick),
        ClickAct::Nothing => TracedAct::Nothing(Idle::PickerCloses),
    }
}

/// The line for one click on the button `key`: its pin's id and what the pin
/// opens, its windows, the guards it met, the window in front at the press,
/// and what it did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct SlotClickLine<'line> {
    pub(in crate::app) key: u64,
    /// The pin's id and its target (`target_file`).
    pub(in crate::app) pin: Option<(&'line str, &'line str)>,
    pub(in crate::app) windows: Vec<TracedWindow<'line>>,
    pub(in crate::app) launched: bool,
    pub(in crate::app) guard: bool,
    pub(in crate::app) picker: bool,
    pub(in crate::app) front: Option<isize>,
    pub(in crate::app) act: TracedAct,
}

impl fmt::Display for SlotClickLine<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (key, count) = (self.key, self.windows.len());
        match self.pin {
            Some((id, target)) => write!(formatter, "slot {key:x} pin {id} ({target}): windows {count}")?,
            None => write!(formatter, "slot {key:x} pin -: windows {count}")?,
        }
        for window in &self.windows {
            write!(formatter, " {window}")?;
        }
        let (launched, guard, picker) = (self.launched, self.guard, self.picker);
        write!(formatter, ", launched {launched}, guard {guard}, picker {picker}, front ")?;
        match self.front {
            Some(bits) => write!(formatter, "{bits:x}: {}", self.act),
            None => write!(formatter, "-: {}", self.act),
        }
    }
}

impl fmt::Display for TracedWindow<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (bits, file, asked_off, held) = (self.bits, self.file, self.asked_off, self.held);
        let Some(presence) = self.presence else {
            return write!(formatter, "[{bits:x} {file} gone asked_off {asked_off} held {held}]");
        };
        let WindowPresence { visible, cloaked, minimized, on_screen, width, height, layered_transparent } = presence;
        write!(formatter, "[{bits:x} {file} visible {visible} cloaked {cloaked} minimized {minimized} on_screen {on_screen} size {width}x{height} transparent {layered_transparent} asked_off {asked_off} held {held}]")
    }
}

impl fmt::Display for TracedAct {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            TracedAct::Activate(bits) => write!(formatter, "activate {bits:x}"),
            TracedAct::Restore(bits) => write!(formatter, "restore {bits:x}"),
            TracedAct::Cycle(bits) => write!(formatter, "cycle to {bits:x}"),
            TracedAct::Minimize(bits) => write!(formatter, "minimize {bits:x}"),
            TracedAct::Launch { new_window: false, elevated } => write!(formatter, "launch, elevated {elevated}"),
            TracedAct::Launch { new_window: true, elevated } => write!(formatter, "launch a new window, elevated {elevated}"),
            TracedAct::Picker => write!(formatter, "open the picker"),
            TracedAct::Nothing(Idle::DoubleClick) => write!(formatter, "nothing: a double-click's second after a switch"),
            TracedAct::Nothing(Idle::JustLaunched) => write!(formatter, "nothing: a double-click's second after a launch"),
            TracedAct::Nothing(Idle::PickerCloses) => write!(formatter, "nothing: the open picker closes"),
        }
    }
}

/// Why a click on a window button never reached its click table, or what
/// held its act.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ClickExit {
    /// The bar no longer shows a button under the key.
    NotOnThisBar,
    Hive,
    OwnPane,
    /// A plain launch held while the button's fallback launch starts.
    FallbackStarting,
}

/// The line for a click on the button `key` that left at `exit`.
pub(in crate::app) fn exit_line(key: u64, exit: ClickExit) -> String {
    ExitLine { key, exit }.to_string()
}

struct ExitLine {
    key: u64,
    exit: ClickExit,
}

impl fmt::Display for ExitLine {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let key = self.key;
        match self.exit {
            ClickExit::NotOnThisBar => write!(formatter, "slot {key:x}: not on this bar"),
            ClickExit::Hive => write!(formatter, "slot {key:x}: hive"),
            ClickExit::OwnPane => write!(formatter, "slot {key:x}: own pane"),
            ClickExit::FallbackStarting => write!(formatter, "slot {key:x}: nothing, its fallback launch is starting"),
        }
    }
}

/// The line for a launch from the button `key`: what it runs, and the file
/// or app it names.
pub(in crate::app) fn launch_line(key: u64, launch: &SlotLaunch) -> String {
    LaunchLine { key, launch }.to_string()
}

struct LaunchLine<'line> {
    key: u64,
    launch: &'line SlotLaunch,
}

impl fmt::Display for LaunchLine<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let key = self.key;
        match self.launch {
            SlotLaunch::Relaunch { target, packaged } => {
                write!(formatter, "slot {key:x} launches: Relaunch, packaged {packaged} ({})", target_file(target))
            }
            SlotLaunch::Pin(target) => write!(formatter, "slot {key:x} launches: Pin ({})", target_file(target)),
            SlotLaunch::PinThroughTrust(target) => {
                write!(formatter, "slot {key:x} launches: PinThroughTrust ({})", target_file(target))
            }
            SlotLaunch::Nothing => write!(formatter, "slot {key:x} launches: Nothing"),
        }
    }
}

/// What the trace says a target opens: a program's or an app's file name,
/// without its folder; only the kind of a URL or a launcher, never its text.
pub(in crate::app) fn target_file(target: &TileTarget) -> &str {
    match target {
        TileTarget::Path(name) | TileTarget::App(name) => name.rsplit(['\\', '/']).next().unwrap_or(name),
        TileTarget::Url(_) => "url",
        TileTarget::Launcher(_) => "launcher",
        TileTarget::Builtin(_) | TileTarget::Command(_) | TileTarget::Routine(_) => "-",
    }
}

// ###############
// # Check lines #
// ###############

/// One line of the check's trace (`click_net`), never a title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum NetLine<'line> {
    Armed { bits: isize, pin: &'line str },
    NotArmed { bits: isize, arming: Arming },
    Cleared(NetEvent),
    Showed { bits: isize },
    PinGone,
    Fired { pin: &'line str },
    Ghost { bits: isize },
    Unghosted { bits: isize },
}

impl fmt::Display for NetLine<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            NetLine::Armed { bits, pin } => write!(formatter, "click check: armed on {bits:x} for pin {pin}"),
            NetLine::NotArmed { bits, arming } => write!(formatter, "click check: not armed on {bits:x}: {arming}"),
            NetLine::Cleared(event) => write!(formatter, "click check: cleared by {event}"),
            NetLine::Showed { bits } => write!(formatter, "click check: {bits:x} or its app showed in time, nothing launched"),
            NetLine::PinGone => write!(formatter, "click check: the pin left the bar, nothing launched"),
            NetLine::Fired { pin } => write!(formatter, "click check: fired: launching pin {pin}: launched as a fallback: the window it switched to never showed"),
            NetLine::Ghost { bits } => write!(formatter, "click check: {bits:x} kept off the bars until it shows"),
            NetLine::Unghosted { bits } => write!(formatter, "click check: {bits:x} back on the bars"),
        }
    }
}

impl fmt::Display for Arming {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Arming::Armed => write!(formatter, "armed"),
            Arming::Shows => write!(formatter, "the window shows"),
            Arming::Minimized => write!(formatter, "the window is minimized, its restore is under way"),
            Arming::Starting => write!(formatter, "the pin's fallback launch is starting"),
            Arming::Asks => write!(formatter, "the pin asks before it runs"),
        }
    }
}

impl fmt::Display for NetEvent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetEvent::CameForward { .. } => write!(formatter, "a window of the app coming forward"),
            NetEvent::Flashed { .. } => write!(formatter, "a flash of the button's window"),
            NetEvent::BarPress { .. } => write!(formatter, "a bar press"),
            NetEvent::OtherClick => write!(formatter, "another click"),
            NetEvent::StartOpened => write!(formatter, "Start opening"),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        ClickExit, Idle, SlotClickLine, TracedAct, TracedWindow, exit_line, launch_line, target_file, traced_act,
    };
    use crate::app::windows::clicks::{ButtonState, ClickAct, ClickButton, ClickInput};
    use crate::app::windows::slot_launch::SlotLaunch;
    use crate::config::TileTarget;
    use crate::platform::WindowPresence;

    const PLAIN: ClickInput = ClickInput {
        button: ClickButton::Primary,
        control: false,
        shift: false,
    };

    fn button(windows: &[isize]) -> ButtonState<'_> {
        ButtonState { windows, just_launched: false, just_activated: false, picker_open: false }
    }

    #[test]
    fn each_act_reads_as_named() {
        let shown = |_: isize| false;
        let pairs = [
            (traced_act(ClickAct::Activate(0x1f), PLAIN, &button(&[0x1f]), shown), "activate 1f"),
            (traced_act(ClickAct::Activate(0x1f), PLAIN, &button(&[0x1f]), |_| true), "restore 1f"),
            (traced_act(ClickAct::Activate(2), ClickInput { control: true, ..PLAIN }, &button(&[1, 2]), shown), "cycle to 2"),
            (traced_act(ClickAct::Minimize(3), PLAIN, &button(&[3]), shown), "minimize 3"),
            (traced_act(ClickAct::Launch { elevated: false }, PLAIN, &button(&[]), shown), "launch, elevated false"),
            (
                traced_act(ClickAct::Launch { elevated: true }, ClickInput { control: true, shift: true, ..PLAIN }, &button(&[3]), shown),
                "launch a new window, elevated true",
            ),
            (traced_act(ClickAct::OpenPicker, PLAIN, &button(&[1, 2]), shown), "open the picker"),
        ];
        for (act, words) in pairs {
            assert_eq!(act.to_string(), words);
        }
    }

    #[test]
    fn a_click_that_does_nothing_says_why() {
        let guarded = ButtonState { just_activated: true, ..button(&[7]) };
        assert_eq!(traced_act(ClickAct::Nothing, PLAIN, &guarded, |_| false), TracedAct::Nothing(Idle::DoubleClick));
        let starting = ButtonState { just_launched: true, ..button(&[]) };
        assert_eq!(traced_act(ClickAct::Nothing, PLAIN, &starting, |_| false), TracedAct::Nothing(Idle::JustLaunched));
        let open = ButtonState { picker_open: true, ..button(&[1, 2]) };
        assert_eq!(traced_act(ClickAct::Nothing, PLAIN, &open, |_| false), TracedAct::Nothing(Idle::PickerCloses));
        assert_eq!(TracedAct::Nothing(Idle::PickerCloses).to_string(), "nothing: the open picker closes");
    }

    #[test]
    fn each_exit_reads_as_named() {
        assert_eq!(exit_line(0xab, ClickExit::NotOnThisBar), "slot ab: not on this bar");
        assert_eq!(exit_line(0xab, ClickExit::Hive), "slot ab: hive");
        assert_eq!(exit_line(0xab, ClickExit::OwnPane), "slot ab: own pane");
        assert_eq!(exit_line(0xab, ClickExit::FallbackStarting), "slot ab: nothing, its fallback launch is starting");
    }

    #[test]
    fn a_hidden_window_off_every_screen_shows_in_the_line_with_no_title() {
        let ghost = WindowPresence {
            visible: true,
            cloaked: false,
            minimized: false,
            on_screen: false,
            width: 0,
            height: 0,
            layered_transparent: false,
        };
        let line = SlotClickLine {
            key: 0xbeef,
            pin: Some(("discord", "Discord.exe")),
            windows: vec![TracedWindow { bits: 0x30a2, file: "Discord.exe", presence: Some(ghost), asked_off: false, held: false }],
            launched: false,
            guard: false,
            picker: false,
            front: None,
            act: TracedAct::Activate(0x30a2),
        }
        .to_string();
        assert_eq!(
            line,
            "slot beef pin discord (Discord.exe): windows 1 [30a2 Discord.exe visible true cloaked false minimized false \
             on_screen false size 0x0 transparent false asked_off false held false], launched false, guard false, \
             picker false, front -: activate 30a2"
        );
        let gone = TracedWindow { bits: 0x5, file: "a.exe", presence: None, asked_off: true, held: false };
        assert_eq!(gone.to_string(), "[5 a.exe gone asked_off true held false]");
    }

    #[test]
    fn a_launch_line_names_the_file_without_its_folder() {
        let path = TileTarget::Path(r"C:\Users\a\AppData\Local\Discord\app-1.0.9266\Discord.exe".to_owned());
        assert_eq!(launch_line(0x2a, &SlotLaunch::PinThroughTrust(path)), "slot 2a launches: PinThroughTrust (Discord.exe)");
        let app = TileTarget::App("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".to_owned());
        assert_eq!(launch_line(0x2a, &SlotLaunch::Pin(app)), "slot 2a launches: Pin (Microsoft.WindowsCalculator_8wekyb3d8bbwe!App)");
        assert_eq!(launch_line(0x2a, &SlotLaunch::Nothing), "slot 2a launches: Nothing");
        let url = TileTarget::Url("https://example.com/private?token=1".to_owned());
        assert_eq!(launch_line(0x2a, &SlotLaunch::Pin(url)), "slot 2a launches: Pin (url)");
        assert_eq!(target_file(&TileTarget::Launcher("work vpn".to_owned())), "launcher");
    }
}
