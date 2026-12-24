//! What launching from a window button runs: a new window of its running
//! app, as `relaunch_of` decides; else its pin, an installed app as itself
//! and a program (a `path:` pin, or the program an `app:` pin falls back to
//! when its app is gone) through the trust ask, which a pin made from
//! Hexway's own menu answered as it was made; else nothing.

// -- Crate Imports --
use crate::config::{PinRecord, TileTarget};

/// What a launch from a button runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum SlotLaunch {
    /// A new window of the running app; a packaged app is never elevated.
    Relaunch { target: TileTarget, packaged: bool },
    /// The pin's installed app, as itself.
    Pin(TileTarget),
    /// The pin's program, past its trust.
    PinThroughTrust(TileTarget),
    Nothing,
}

/// What launching from a button with windows or not (`has_windows`) runs:
/// `relaunch` is what its running app's window relaunches, `pin` its pin,
/// and `installed` whether an app by that name is installed.
pub(in crate::app) fn slot_launch(
    has_windows: bool,
    relaunch: Option<(TileTarget, bool)>,
    pin: Option<&PinRecord>,
    installed: &dyn Fn(&str) -> bool,
) -> SlotLaunch {
    if let Some((target, packaged)) = relaunch.filter(|_| has_windows) {
        return SlotLaunch::Relaunch { target, packaged };
    }
    let Some(pin) = pin else {
        return SlotLaunch::Nothing;
    };
    match running_target(&pin.target, pin.target_path.as_deref(), installed) {
        running @ TileTarget::Path(_) => SlotLaunch::PinThroughTrust(running),
        running => SlotLaunch::Pin(running),
    }
}

/// What launching `target` runs: an app while it is `installed`, else the
/// program `target_path` it falls back to; anything else as itself.
pub(in crate::app) fn running_target(
    target: &TileTarget,
    target_path: Option<&str>,
    installed: &dyn Fn(&str) -> bool,
) -> TileTarget {
    match (target, target_path) {
        (TileTarget::App(name), Some(path)) if !installed(name) => TileTarget::Path(path.to_owned()),
        _ => target.clone(),
    }
}

/// Whether `launch` stops on a question before it runs: an installed app
/// never does, a program pin as `asks` reads its target's trust, and what is
/// no pin's own launch counts as asking.
pub(in crate::app) fn launch_asks(launch: &SlotLaunch, asks: impl FnOnce(&TileTarget) -> bool) -> bool {
    match launch {
        SlotLaunch::Pin(_) => false,
        SlotLaunch::PinThroughTrust(target) => asks(target),
        SlotLaunch::Relaunch { .. } | SlotLaunch::Nothing => true,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SlotLaunch, launch_asks, slot_launch};

    #[test]
    fn only_a_program_pin_reads_its_trust_and_an_installed_app_never_asks() {
        let program = TileTarget::Path("C:\\Tools\\tool.exe".to_owned());
        assert!(!launch_asks(&SlotLaunch::Pin(TileTarget::App("Calc!App".to_owned())), |_| true));
        assert!(launch_asks(&SlotLaunch::PinThroughTrust(program.clone()), |target| *target == program));
        assert!(!launch_asks(&SlotLaunch::PinThroughTrust(program.clone()), |_| false), "trusted");
        assert!(launch_asks(&SlotLaunch::Nothing, |_| false));
        assert!(launch_asks(&SlotLaunch::Relaunch { target: program, packaged: false }, |_| false));
    }
    use crate::config::{TileTarget, TrustFile, made_pin_trust, store_from_text, untrusted_pin};

    const PINS: &str = "[pin.p]\norder = 1\ntarget = path:C:\\Tools\\tool.exe\n\
                        [pin.a]\norder = 2\ntarget = app:Calc!App\n\
                        [pin.s]\norder = 3\ntarget = app:Steam.Shortcut\ntarget_path = C:\\Steam\\steam.exe\n";

    #[test]
    fn a_running_app_relaunches_first_then_its_pin_then_nothing() {
        let store = store_from_text(PINS);
        let pins = store.pins();
        let installed = |name: &str| name == "Calc!App";
        let notepad = (TileTarget::Path("C:\\Windows\\notepad.exe".to_owned()), false);
        assert_eq!(
            slot_launch(true, Some(notepad.clone()), Some(&pins[0]), &installed),
            SlotLaunch::Relaunch { target: notepad.0.clone(), packaged: false }
        );
        assert_eq!(
            slot_launch(false, Some(notepad), Some(&pins[1]), &installed),
            SlotLaunch::Pin(TileTarget::App("Calc!App".to_owned())),
            "a pin with no window launches the pin"
        );
        assert_eq!(
            slot_launch(true, None, Some(&pins[2]), &installed),
            SlotLaunch::PinThroughTrust(TileTarget::Path("C:\\Steam\\steam.exe".to_owned())),
            "a helper's window opens through its pin's program"
        );
        assert_eq!(slot_launch(true, None, None, &installed), SlotLaunch::Nothing);
    }

    #[test]
    fn a_program_pin_goes_through_trust_which_a_pin_made_from_the_menu_already_has() {
        let store = store_from_text(PINS);
        let pins = store.pins();
        let SlotLaunch::PinThroughTrust(running) = slot_launch(false, None, Some(&pins[0]), &|_| false) else {
            panic!("a program pin is checked for trust");
        };
        let mut trust = TrustFile::default();
        assert!(untrusted_pin(pins, "p", &running, &|record, print| trust.trusts(record, print)).is_some(), "by hand: it asks");
        for (record, fingerprint) in made_pin_trust(pins, "p") {
            trust.trust(&record, &fingerprint);
        }
        assert!(untrusted_pin(pins, "p", &running, &|record, print| trust.trusts(record, print)).is_none(), "made from the menu: it runs");
    }
}
