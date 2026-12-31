//! The run chip: where a running routine shows itself, beside the Start
//! button, in a window that takes clicks and never focus. It is status, never
//! a launcher: the routine's name, the step running, a station per step, how
//! far it is, and Stop. A failure turns it into the pause notice (Retry, Skip,
//! Stop, and the count down to the stop); the end of a run leaves one line
//! saying how it ended. Words too long for one line wrap. The application builds what it shows from the runner
//! (`RunChipView`) and draws it here; a click comes back as a `RunChipAction`.

// Submodules.
mod buttons;
mod chip;
mod draw;
mod layout;
mod marks;
#[cfg(test)]
mod words_tests;

pub use chip::RunChip;
pub(in crate::ui) use marks::{draw_critical_pip, draw_stations};

// -- Crate Imports --
use crate::config::Module;
use crate::locale::Catalog;
use crate::ui::copy::Phrase;

// ##########
// # States #
// ##########

/// One station of the strip: a step, by how far it got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationState {
    Pending,
    Running,
    Done,
    Failed,
}

/// What the chip says: phrases from the application, text once worded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunChipMode<Text = Phrase> {
    /// A step is under way: what it is doing.
    Running { line: Text },
    /// A step failed and the run waits: why, and the seconds until it stops.
    Paused { notice: Text, seconds_left: u32 },
    /// The run ended, or a line with no run: how. A line may offer one button:
    /// undo the change it names, keep Bluetooth off, or try turning it back
    /// on. A line about a colour wears its swatch first, and may carry a
    /// second line of its own under it.
    Ended { line: Text, failed: bool, offer: Option<LineOffer>, swatch: Option<(u8, u8, u8)>, note: Option<Text> },
}

/// What the chip says once worded.
pub(super) type WordedMode = RunChipMode<String>;

/// Everything the chip shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunChipView<Text = Phrase> {
    pub name: Text,
    pub stations: Vec<StationState>,
    /// The step shown, counted from 1.
    pub step: usize,
    pub mode: RunChipMode<Text>,
    /// A second start was refused while this run goes on.
    pub pulsing: bool,
}

impl RunChipView {
    /// The view in `catalog`'s language.
    fn worded(&self, catalog: &Catalog) -> RunChipView<String> {
        let mode: WordedMode = match &self.mode {
            RunChipMode::Running { line } => WordedMode::Running {
                line: line.render(catalog),
            },
            RunChipMode::Paused {
                notice,
                seconds_left,
            } => WordedMode::Paused {
                notice: notice.render(catalog),
                seconds_left: *seconds_left,
            },
            RunChipMode::Ended { line, failed, offer, swatch, note } => WordedMode::Ended {
                line: line.render(catalog),
                failed: *failed,
                offer: *offer,
                swatch: *swatch,
                note: note.as_ref().map(|note| note.render(catalog)),
            },
        };
        RunChipView {
            name: self.name.render(catalog),
            stations: self.stations.clone(),
            step: self.step,
            mode,
            pulsing: self.pulsing,
        }
    }
}

/// What a click on the chip asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunChipAction {
    Stop,
    Retry,
    Skip,
    Close,
    /// Undo what the line says was done.
    Undo,
    /// Keep Bluetooth off, as the line asks.
    KeepOff,
    /// Try again to turn Bluetooth back on.
    RetryBluetooth,
    /// Hide the Windows taskbar again, as the person asks after it came back.
    HideTaskbar,
    /// Bring forward the window the line is about.
    SwitchTo,
    /// Take the jump list item that could not open off its list.
    RemoveFromList,
    /// Open the colour history window, from a picked colour's line.
    ColourHistory,
    /// Open the modules' history, from a copied measurement's line.
    History,
    /// Open Settings on its Keyboard page, from a line about a shortcut.
    Keyboard,
    /// Open Settings at the card of the module the line says is not added.
    ModuleCard(Module),
}

/// The one button a line may offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineOffer {
    Undo,
    KeepOff,
    RetryBluetooth,
    /// After the Windows taskbar came back by itself.
    HideTaskbarAgain,
    /// After the Windows taskbar could not be hidden.
    RetryTaskbar,
    /// A watched window's title changed: it comes forward.
    SwitchTo,
    /// A jump list item could not open: it comes off its list.
    RemoveFromList,
    /// A colour was picked: the colour history window opens.
    ColourHistory,
    /// A measurement was copied: the modules' history opens.
    History,
    /// A shortcut changed hands: the Keyboard page opens.
    Keyboard,
    /// A module is not added: its card opens in Settings.
    ModuleCard(Module),
}

impl LineOffer {
    /// What a click on the button asks for.
    pub(super) fn action(self) -> RunChipAction {
        match self {
            LineOffer::ColourHistory => RunChipAction::ColourHistory,
            LineOffer::History => RunChipAction::History,
            LineOffer::Keyboard => RunChipAction::Keyboard,
            LineOffer::ModuleCard(module) => RunChipAction::ModuleCard(module),
            LineOffer::Undo => RunChipAction::Undo,
            LineOffer::KeepOff => RunChipAction::KeepOff,
            LineOffer::RetryBluetooth => RunChipAction::RetryBluetooth,
            LineOffer::HideTaskbarAgain | LineOffer::RetryTaskbar => RunChipAction::HideTaskbar,
            LineOffer::SwitchTo => RunChipAction::SwitchTo,
            LineOffer::RemoveFromList => RunChipAction::RemoveFromList,
        }
    }

    /// Whether the line keeps its close button. The guard's countdown has
    /// none: waiting it out is the safe answer, and closing it would only
    /// hide a change still to come.
    pub(super) fn closable(self) -> bool {
        self != LineOffer::KeepOff
    }
}

/// A routine's run as its tile in Start shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutineProgress {
    /// The routine, by id.
    pub routine: String,
    pub stations: Vec<StationState>,
    /// It stopped on a failure: the tile wears the critical pip until it runs
    /// again.
    pub failed: bool,
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LineOffer, RunChip, RunChipAction, RunChipMode, RunChipView};
    use crate::config::BarStyle;
    use crate::locale::{Catalog, PSEUDO_TAG};
    use crate::render::{LogicalPoint, LogicalRect, RenderDevice};
    use crate::ui::copy::Phrase;
    use crate::ui::settings_copy::REPLACE_KEPT_BADGES;

    #[test]
    fn only_the_plate_of_a_shown_chip_answers_a_right_click() {
        let mut chip = RunChip {
            plate: LogicalRect { left: 8.0, top: 8.0, right: 208.0, bottom: 40.0 },
            ..RunChip::default()
        };
        let on = LogicalPoint { x: 100.0, y: 20.0 };
        assert!(!chip.on_plate(on), "nothing shows");
        let view = RunChipView {
            name: Phrase::verbatim("Morning"),
            stations: Vec::new(),
            step: 1,
            mode: RunChipMode::Running { line: Phrase::default() },
            pulsing: false,
        };
        chip.set_view(Some(view), BarStyle::Premium, Catalog::english());
        assert!(chip.on_plate(on));
        assert!(!chip.on_plate(LogicalPoint { x: 4.0, y: 20.0 }), "the margin around it");
    }

    #[test]
    fn the_kept_badges_note_fits_one_line_on_a_small_screen_in_every_language() {
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let smallest_screen = 1024.0;
        for tag in crate::locale::offered_languages().chain([PSEUDO_TAG]) {
            let catalog = Catalog::bundled(tag).expect("bundled");
            let view = RunChipView {
                name: Phrase::default(),
                stations: Vec::new(),
                step: 0,
                mode: RunChipMode::Ended { line: Phrase::new(REPLACE_KEPT_BADGES), failed: false, offer: None, swatch: None, note: None },
                pulsing: false,
            };
            let mut chip = RunChip::default();
            chip.set_view(Some(view), BarStyle::Premium, catalog);
            let (needed, _) = chip.window_size(&measure, 100_000.0);
            let (shown, _) = chip.window_size(&measure, smallest_screen);
            assert_eq!(shown, needed, "{tag}: the note is cut at {smallest_screen} wide");
        }
    }

    #[test]
    fn a_colour_line_with_a_note_is_taller_and_a_swatch_widens_it() {
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let ended = |swatch, note: Option<&str>| RunChipView {
            name: Phrase::default(),
            stations: Vec::new(),
            step: 0,
            mode: RunChipMode::Ended {
                line: Phrase::verbatim("Copied #F28C28, a colour line long enough to clear the narrowest chip"),
                failed: false,
                offer: None,
                swatch,
                note: note.map(Phrase::verbatim),
            },
            pulsing: false,
        };
        let sized = |view| {
            let mut chip = RunChip::default();
            chip.set_view(Some(view), BarStyle::Premium, Catalog::english());
            chip.window_size(&measure, 100_000.0)
        };
        let (plain_width, plain_height) = sized(ended(None, None));
        let (swatch_width, swatch_height) = sized(ended(Some((242, 140, 40)), None));
        let (_, note_height) = sized(ended(Some((242, 140, 40)), Some("HDR screen: the value is the standard-range colour.")));
        assert_eq!(swatch_height, plain_height, "a swatch fits the one line");
        assert!(swatch_width >= plain_width + 24.0, "16 for the swatch and 8 before the words");
        assert_eq!(note_height - plain_height, 16.0, "a second line adds one line of Caption");
    }

    #[test]
    fn only_the_guards_countdown_goes_without_a_close_button() {
        assert!(!LineOffer::KeepOff.closable());
        assert!(LineOffer::Undo.closable() && LineOffer::RetryBluetooth.closable());
        assert_eq!(LineOffer::RetryBluetooth.action(), RunChipAction::RetryBluetooth);
        assert_eq!(LineOffer::KeepOff.action(), RunChipAction::KeepOff);
    }

    #[test]
    fn a_watch_lines_switch_to_brings_its_window_and_the_line_still_closes() {
        assert_eq!(LineOffer::SwitchTo.action(), RunChipAction::SwitchTo);
        assert!(LineOffer::SwitchTo.closable());
        assert_eq!(super::chip::offer_label(LineOffer::SwitchTo).key(), "run_chip.switch_to");
    }

    #[test]
    fn a_copied_measurements_line_offers_the_history_by_its_name_and_the_colour_s_keeps_its_own_route() {
        assert_eq!(LineOffer::History.action(), RunChipAction::History);
        assert_eq!(LineOffer::ColourHistory.action(), RunChipAction::ColourHistory, "the pick chip's route is unchanged");
        assert!(LineOffer::History.closable());
        assert_eq!(super::chip::offer_label(LineOffer::History), super::chip::offer_label(LineOffer::ColourHistory));
    }
}
