//! The program a window button stands for, for "Open file location". A
//! button with a window stands for what pinning it would pin (`pin_target`):
//! a program's own path, or for an installed app its shortcut target, so the
//! bar opens the same folder as Start does, never the subfolder a helper or
//! a versioned updater runs from; the image its window runs (the hosted
//! app's, for a Store frame) is the fallback when no shortcut target names a
//! place. A pin with no window stands for what it shows as (`pin_identity`):
//! the listed app's shortcut target over the program stored when it was
//! pinned. The first candidate that names a place Explorer can show
//! (`location_of`) is the answer; a window that cannot be pinned, a frame host
//! and a packaged app's folder give none. Nothing here reads the disk.

// -- Crate Imports --
use super::app_lookup::AppLookup;
use super::model::WindowEntry;
use super::pin_identity::Shown;
use super::pin_target::pin_target_of;
use crate::config::{TileTarget, location_of};

/// The first candidate that names a place, as `location_of` gives it.
fn first_location<'path>(candidates: impl IntoIterator<Item = Option<&'path str>>) -> Option<String> {
    candidates.into_iter().flatten().find_map(location_of)
}

/// The program folder to show for `entry`'s app.
pub(in crate::app) fn running_location(entry: &WindowEntry, lookup: &AppLookup) -> Option<String> {
    let pinned = pin_target_of(entry, lookup).ok()?;
    match &pinned.target {
        TileTarget::Path(path) => first_location([Some(path.as_str())]),
        TileTarget::App(name) => {
            let linked = lookup.app_named(name).and_then(|app| app.link_target.as_deref());
            first_location([linked, pinned.target_path.as_deref()])
        }
        _ => None,
    }
}

/// The program folder to show for a pin with no window: `shown` is what its
/// `target` falling back to `target_path` shows as.
pub(in crate::app) fn pinned_location(
    target: &TileTarget,
    target_path: Option<&str>,
    shown: &Shown<'_>,
) -> Option<String> {
    match shown {
        Shown::App(app) | Shown::Rematched(app) => first_location([app.link_target.as_deref(), target_path]),
        Shown::Program(program) => first_location([Some(program.as_str())]),
        Shown::AsStored => match target {
            TileTarget::Path(path) => first_location([Some(path.as_str())]),
            TileTarget::App(_) => first_location([target_path]),
            _ => None,
        },
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{pinned_location, running_location};
    use crate::app::windows::app_lookup::AppLookup;
    use crate::app::windows::model::WindowEntry;
    use crate::app::windows::model_tests::entry_of;
    use crate::app::windows::pin_identity::Shown;
    use crate::config::TileTarget;
    use crate::platform::{InstalledApp, WindowIdentity};

    const HELPER: &str = r"C:\Steam\bin\cef\steamwebhelper.exe";
    const STEAM: &str = r"C:\Steam\steam.exe";
    const FRAME: &str = r"C:\Windows\System32\ApplicationFrameHost.exe";
    const PACKAGED: &str = r"C:\Program Files\WindowsApps\Pkg_1\app.exe";

    fn app(parsing_name: &str, link_target: Option<&str>) -> InstalledApp {
        InstalledApp {
            display_name: parsing_name.to_owned(),
            parsing_name: parsing_name.to_owned(),
            app_user_model_id: None,
            link_target: link_target.map(str::to_owned),
        }
    }

    fn with_identity(mut entry: WindowEntry, id: Option<&str>, relaunch: Option<&str>, hosted: Option<&str>) -> WindowEntry {
        entry.identity = Some(WindowIdentity {
            app_user_model_id: id.map(str::to_owned),
            relaunch_command: relaunch.map(str::to_owned),
            hosted_image_path: hosted.map(str::to_owned),
            ..WindowIdentity::default()
        });
        entry
    }

    #[test]
    fn a_helper_window_with_a_relaunch_command_gives_the_relaunch_program() {
        let helper = with_identity(entry_of(1, HELPER), Some("Valve.Steam.Client"), Some(STEAM), None);
        assert_eq!(running_location(&helper, &AppLookup::new(&[])).as_deref(), Some(STEAM));
    }

    #[test]
    fn a_plain_window_gives_its_image() {
        let window = entry_of(2, r"C:\Tools\a.exe");
        assert_eq!(running_location(&window, &AppLookup::new(&[])).as_deref(), Some(r"C:\Tools\a.exe"));
    }

    #[test]
    fn an_installed_apps_shortcut_wins_over_the_image_its_window_runs() {
        let lookup = AppLookup::new(&[app("Vendor.Tool", Some(r"C:\Tools\tool.exe"))]);
        let versioned = with_identity(entry_of(3, r"C:\Tools\app-1.2.3\tool.exe"), Some("Vendor.Tool"), None, None);
        assert_eq!(running_location(&versioned, &lookup).as_deref(), Some(r"C:\Tools\tool.exe"));
        let elevated = with_identity(entry_of(4, ""), Some("Vendor.Tool"), None, None);
        assert_eq!(running_location(&elevated, &lookup).as_deref(), Some(r"C:\Tools\tool.exe"));
    }

    #[test]
    fn the_image_answers_when_no_app_is_listed_or_its_shortcut_names_no_place() {
        let versioned = r"C:\Tools\app-1.2.3\tool.exe";
        let unlisted = with_identity(entry_of(10, versioned), Some("Vendor.Tool"), None, None);
        assert_eq!(running_location(&unlisted, &AppLookup::new(&[])).as_deref(), Some(versioned));
        for unusable in [None, Some("tool.exe"), Some(PACKAGED)] {
            let lookup = AppLookup::new(&[app("Vendor.Tool", unusable)]);
            let window = with_identity(entry_of(11, versioned), Some("Vendor.Tool"), None, None);
            assert_eq!(running_location(&window, &lookup).as_deref(), Some(versioned), "{unusable:?}");
        }
    }

    #[test]
    fn a_store_frame_gives_none() {
        let lookup = AppLookup::new(&[app("Pkg.App!App", None)]);
        let hosted = with_identity(entry_of(5, FRAME), Some("Pkg.App!App"), None, Some(PACKAGED));
        assert_eq!(running_location(&hosted, &lookup), None, "its image is in the packages folder");
        let bare = with_identity(entry_of(6, FRAME), Some("Pkg.App!App"), None, None);
        assert_eq!(running_location(&bare, &lookup), None, "the frame host is not the app");
        let unknown = entry_of(7, FRAME);
        assert_eq!(running_location(&unknown, &lookup), None, "nothing names a program");
    }

    #[test]
    fn a_window_that_cannot_be_pinned_gives_none() {
        let options = with_identity(entry_of(8, HELPER), Some("Web.App"), Some(r#""C:\Browser\proxy.exe" --app-id=abc"#), None);
        assert_eq!(running_location(&options, &AppLookup::new(&[])), None);
        assert_eq!(running_location(&entry_of(9, ""), &AppLookup::new(&[])), None);
    }

    #[test]
    fn a_pin_with_no_window_gives_the_listed_program_over_a_stale_one() {
        let listed = app("Vendor.Tool", Some(r"C:\New\tool.exe"));
        let target = TileTarget::App("Vendor.Tool".to_owned());
        let stale = Some(r"C:\Old\tool.exe");
        assert_eq!(pinned_location(&target, stale, &Shown::App(&listed)).as_deref(), Some(r"C:\New\tool.exe"));
        assert_eq!(pinned_location(&target, stale, &Shown::Rematched(&listed)).as_deref(), Some(r"C:\New\tool.exe"));
        let shortcutless = app("Vendor.Tool", None);
        assert_eq!(pinned_location(&target, stale, &Shown::App(&shortcutless)).as_deref(), stale);
    }

    #[test]
    fn a_gone_app_gives_its_program_while_there_is_one() {
        let target = TileTarget::App("Gone.App".to_owned());
        let program = Shown::Program(r"C:\Old\tool.exe".to_owned());
        assert_eq!(pinned_location(&target, Some(r"C:\Old\tool.exe"), &program).as_deref(), Some(r"C:\Old\tool.exe"));
        let before_the_list = Shown::AsStored;
        assert_eq!(pinned_location(&target, Some(r"C:\Old\tool.exe"), &before_the_list).as_deref(), Some(r"C:\Old\tool.exe"));
        assert_eq!(pinned_location(&target, None, &before_the_list), None, "no program was stored");
        assert_eq!(pinned_location(&target, Some(PACKAGED), &before_the_list), None, "a packaged program");
    }

    #[test]
    fn a_pin_that_stored_the_frame_host_gives_none() {
        let target = TileTarget::App("Pkg.App!App".to_owned());
        let listed = app("Pkg.App!App", None);
        for shown in [Shown::AsStored, Shown::Program(FRAME.to_owned()), Shown::App(&listed)] {
            assert_eq!(pinned_location(&target, Some(FRAME), &shown), None);
        }
    }

    #[test]
    fn a_path_pin_gives_its_path_and_other_targets_give_none() {
        let path = TileTarget::Path(r"C:\Tools\a.exe".to_owned());
        assert_eq!(pinned_location(&path, None, &Shown::AsStored).as_deref(), Some(r"C:\Tools\a.exe"));
        let url = TileTarget::Url("https://example.com".to_owned());
        assert_eq!(pinned_location(&url, None, &Shown::AsStored), None);
        let bare = TileTarget::Path("notepad.exe".to_owned());
        assert_eq!(pinned_location(&bare, None, &Shown::AsStored), None);
    }
}
