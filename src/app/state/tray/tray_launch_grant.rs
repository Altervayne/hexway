//! A pin's click lets the tray apps that run its program take the foreground.
//! The click is Hexway's own input, so the right is spent here, on the UI
//! thread, before the launch is posted; the launched process is granted on
//! the launcher after the shell returns. A single-instance app running in the
//! tray with no window brings its window forward when the new process tells
//! it to, but only if it was granted. It reads the icons Hexway already holds.

// -- Crate Imports --
use super::super::AppState;
use super::tray_view::program_of;
use crate::app::windows::tray_grant::grant_targets;
use crate::config::{PinRecord, TileTarget};
use crate::platform::grant_icon_owner;

impl AppState {
    /// Let the owner of each live tray icon that runs the program `target`
    /// launches (else the one `pin` falls back to) take the foreground.
    pub(in crate::app::state) fn allow_running_tray_apps(&self, target: &TileTarget, pin: Option<&PinRecord>) {
        let Some(program) = pin_program(target, pin) else {
            return;
        };
        let programs: Vec<Option<String>> = self.tray.live.icons.iter().map(program_of).collect();
        let icons: Vec<_> = self
            .tray
            .live
            .icons
            .iter()
            .zip(&programs)
            .map(|(icon, program)| (icon.owner, icon.process, program.as_deref()))
            .collect();
        for (owner, process) in grant_targets(program, &icons) {
            grant_icon_owner(owner, process, program);
        }
    }
}

/// The program a pin's launch runs: the path `target` names, else the program
/// an `app:` pin falls back to.
fn pin_program<'a>(target: &'a TileTarget, pin: Option<&'a PinRecord>) -> Option<&'a str> {
    match (target, pin) {
        (TileTarget::Path(path), _) => Some(path.as_str()),
        (_, Some(pin)) => pin.target_path.as_deref(),
        _ => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::pin_program;
    use crate::app::windows::tray_grant::grant_targets;
    use crate::config::{TileTarget, store_from_text};
    use crate::tray::ProcessStamp;

    const STUB: &str = r"%LOCALAPPDATA%\Discord\Discord.exe";

    #[test]
    fn an_app_pin_falls_back_to_its_program_and_a_pin_without_one_has_none() {
        let store = store_from_text(&format!(
            "[pin.d]\norder = 1\ntarget = app:Discord.Shortcut\ntarget_path = {STUB}\n\
             [pin.c]\norder = 2\ntarget = app:Calc!App\n"
        ));
        let app = |name: &str| TileTarget::App(name.to_owned());
        assert_eq!(pin_program(&app("Discord.Shortcut"), Some(&store.pins()[0])), Some(STUB));
        assert_eq!(pin_program(&app("Calc!App"), Some(&store.pins()[1])), None);
        assert_eq!(pin_program(&app("Calc!App"), None), None);
        let path = TileTarget::Path(r"C:\Tools\tool.exe".to_owned());
        assert_eq!(pin_program(&path, Some(&store.pins()[0])), Some(r"C:\Tools\tool.exe"));
    }

    #[test]
    fn a_variable_in_the_fallback_program_still_finds_the_versioned_icon() {
        let Some(local) = std::env::var_os("LOCALAPPDATA").and_then(|value| value.into_string().ok()) else {
            return;
        };
        let running = format!(r"{local}\Discord\app-1.0.9266\Discord.exe");
        let icons = [(1, ProcessStamp { id: 10, started: 1 }, Some(running.as_str()))];
        assert_eq!(grant_targets(STUB, &icons).len(), 1);
    }
}
