//! The installed apps as the window list finds them, built once per list of
//! apps rather than at every change. A window is an installed app's when its
//! AppUserModelID is the app's; for a window with none, only when exactly one
//! shortcut targets its program and that shortcut is named for the program,
//! so a shortcut that runs the program with arguments (Developer PowerShell,
//! IDLE over pythonw) never claims a plain window of it. The same rule says
//! which Start targets open a window and which windows a bar pin holds. A
//! window's app is launched again only by its own AppUserModelID or its own
//! program, never by a shortcut found by target. A Squirrel program in its
//! versioned folder belongs to the app whose shortcut runs the folder's stub.
//! What a window is called is told here too, in Windows' language: File
//! Explorer's entry in Start leads to a shell folder and its windows carry no
//! AppUserModelID, so it only gives them its name; nothing else takes them for
//! that entry's.

// -- Std Imports --
use std::collections::HashMap;

// -- Crate Imports --
use super::bar_place;
use super::identity::{
    EXPLORER, EXPLORER_ID, app_user_model_id, is_program_window, normalized_path, program_path,
    relaunch_program, runs_as_program,
};
use super::model::WindowEntry;
use super::squirrel::squirrel_stub;
use crate::config::{PinRecord, TileTarget, same_target_text};
use crate::platform::{InstalledApp, expand_environment_variables};

/// The installed apps, found by AppUserModelID or AppsFolder name, and by
/// the program a shortcut targets when that is unambiguous.
#[derive(Debug, Default)]
pub(in crate::app) struct AppLookup {
    apps: Vec<InstalledApp>,
    by_id: HashMap<String, usize>,
    /// Each target with the one shortcut that may claim its windows, or none
    /// when several target it or it is not named for its program.
    by_target: HashMap<String, Option<usize>>,
    /// The same, by the lower-case file name of the target, for a program
    /// known by its file name alone.
    by_file: HashMap<String, Option<usize>>,
}

/// The program that hosts Store apps' frames, which never stands for an app.
pub(super) const FRAME_HOST: &str = "applicationframehost.exe";

/// The last part of a path: `Code.exe` for `C:\Code\Code.exe`.
fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// A file name's stem, lower case: `Code` for `C:\Code\Code.exe` and for
/// `{guid}\Code.lnk`.
fn stem(path: &str) -> String {
    let file = file_name(path);
    file.rsplit_once('.')
        .map_or(file, |(stem, _)| stem)
        .to_lowercase()
}

/// Records that shortcut `index` targets `key`: it may claim the key's
/// windows when it is the first and `named_for_it`, and nobody may once a
/// second one targets it.
fn claim(claims: &mut HashMap<String, Option<usize>>, key: String, index: usize, named_for_it: bool) {
    let claimed = if claims.contains_key(&key) { None } else { named_for_it.then_some(index) };
    claims.insert(key, claimed);
}

impl AppLookup {
    pub(in crate::app) fn new(apps: &[InstalledApp]) -> AppLookup {
        let mut lookup = AppLookup {
            apps: apps.to_vec(),
            ..AppLookup::default()
        };
        for (index, app) in apps.iter().enumerate() {
            lookup.by_id.insert(app.parsing_name.to_lowercase(), index);
            if let Some(id) = &app.app_user_model_id {
                lookup.by_id.entry(id.to_lowercase()).or_insert(index);
            }
            let Some(target) = &app.link_target else {
                continue;
            };
            let named_for_it = stem(&app.parsing_name) == stem(target)
                || app.display_name.to_lowercase() == stem(target);
            claim(&mut lookup.by_target, normalized_path(target), index, named_for_it);
            claim(&mut lookup.by_file, file_name(target).to_lowercase(), index, named_for_it);
        }
        lookup
    }

    /// The installed app with this AppsFolder name or AppUserModelID, its
    /// `%VAR%` expanded, as a setup file writes a name in the profile folder.
    pub(in crate::app) fn app_named(&self, name: &str) -> Option<&InstalledApp> {
        self.by_id
            .get(&expand_environment_variables(name).to_lowercase())
            .map(|index| &self.apps[*index])
    }

    /// The installed app a window belongs to, if it is surely one.
    pub(in crate::app) fn app_of(&self, entry: &WindowEntry) -> Option<&InstalledApp> {
        if let Some(id) = app_user_model_id(entry) {
            return self.app_named(id);
        }
        let path = program_path(entry);
        self.app_of_program(path).or_else(|| self.app_of_squirrel(path))
    }

    /// The installed app whose shortcut runs the stub of the Squirrel program
    /// at `path`, a versioned `app-<version>` folder's.
    pub(in crate::app) fn app_of_squirrel(&self, path: &str) -> Option<&InstalledApp> {
        self.app_of_program(&squirrel_stub(path)?)
    }

    /// The installed app whose one shortcut runs the program at `path`.
    pub(in crate::app) fn app_of_program(&self, path: &str) -> Option<&InstalledApp> {
        self.by_target
            .get(&normalized_path(path))
            .copied()
            .flatten()
            .map(|index| &self.apps[index])
    }

    /// The installed app whose one shortcut runs a program with this file
    /// name, case-insensitive: none when two shortcuts do, or the one is not
    /// named for its program.
    pub(in crate::app) fn app_of_file_name(&self, name: &str) -> Option<&InstalledApp> {
        self.by_file
            .get(&name.to_lowercase())
            .copied()
            .flatten()
            .map(|index| &self.apps[index])
    }

    /// The name the list of apps gives a window: its app's, or File
    /// Explorer's for a window of its own.
    pub(in crate::app) fn listed_name(&self, entry: &WindowEntry) -> Option<&str> {
        let path = program_path(entry);
        let explorer = || self.explorer_at(path).filter(|_| runs_as_program(entry, &normalized_path(path)));
        self.app_of(entry).or_else(explorer).map(|app| app.display_name.as_str())
    }

    /// What a window's app is called: its name in the list, else its program's
    /// file name; empty when its program is not known.
    pub(in crate::app) fn window_name(&self, entry: &WindowEntry) -> String {
        self.listed_name(entry).map_or_else(|| bar_place::program_name(program_path(entry)), str::to_owned)
    }

    /// What the program at `path` is called when no app is known to run it:
    /// File Explorer's name in the list for its program, else the file's.
    pub(in crate::app) fn program_name(&self, path: &str) -> String {
        let path = expand_environment_variables(path);
        self.explorer_at(&path).map_or_else(|| bar_place::program_name(&path), |app| app.display_name.clone())
    }

    /// File Explorer's entry, when the program at `path` is File Explorer.
    fn explorer_at(&self, path: &str) -> Option<&InstalledApp> {
        normalized_path(path).ends_with(EXPLORER).then(|| self.app_named(EXPLORER_ID)).flatten()
    }

    /// Whether a Start target opens the app or program a window is of.
    pub(in crate::app) fn opens(&self, target: &TileTarget, entry: &WindowEntry) -> bool {
        match target {
            TileTarget::App(name) => self
                .app_of(entry)
                .is_some_and(|app| app.parsing_name.eq_ignore_ascii_case(&expand_environment_variables(name))),
            TileTarget::Path(path) => is_program_window(entry, &expand_environment_variables(path)),
            _ => false,
        }
    }
}

/// What launching `entry`'s app again runs, and whether it is packaged: the
/// window's own AppUserModelID when it is an installed app's, else the
/// window's own running image path; both with no arguments. A window whose
/// AppUserModelID names no installed app is not launched again by "New
/// window", since its program alone may be another app (a browser behind a
/// web app), and the Store frame host never is. Pinning such a window still
/// pins something (`pin_target`): its relaunch command's program, else its
/// own program, which the person chose to keep and its pin's trust covers.
pub(in crate::app) fn relaunch_of(
    entry: &WindowEntry,
    lookup: &AppLookup,
) -> Option<(TileTarget, bool)> {
    if let Some(id) = app_user_model_id(entry) {
        lookup.app_named(id)?;
        return Some((TileTarget::App(id.to_owned()), id.contains('!')));
    }
    let path = program_path(entry);
    let is_host = normalized_path(path).ends_with(FRAME_HOST);
    (!path.is_empty() && !is_host).then(|| (TileTarget::Path(path.to_owned()), false))
}

/// Where a jump list's ID came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum IdSource {
    /// The window's own AppUserModelID.
    Window,
    /// The ID of the packaged app its process runs.
    Process,
    /// The Start app's `System.AppUserModel.ID`.
    StartApp,
    /// The Start app's AppsFolder name, when it has no ID of its own.
    AppsFolder,
    /// File Explorer's own, for its program.
    Explorer,
}

/// The ID an app's jump list is kept under, and where it came from: the
/// window's own AppUserModelID, else its Start app's, which for a program is
/// the ID Windows gives it by its path; for a pin with no window, its app's.
/// `None` when no app is known, and such a button has no jump list.
pub(in crate::app) fn jump_list_id(
    entry: Option<&WindowEntry>,
    pin: Option<&PinRecord>,
    lookup: &AppLookup,
) -> Option<(String, IdSource)> {
    if let Some(id) = entry.and_then(app_user_model_id) {
        let from_process = entry.and_then(|entry| entry.identity.as_ref()).is_some_and(|identity| identity.app_id_from_process);
        return Some((id.to_owned(), if from_process { IdSource::Process } else { IdSource::Window }));
    }
    let pinned = |pin: &PinRecord| match &pin.target {
        TileTarget::App(name) => lookup.app_named(name),
        TileTarget::Path(path) => lookup.app_of_program(&expand_environment_variables(path)),
        _ => None,
    };
    let app = entry.and_then(|entry| lookup.app_of(entry)).or_else(|| pin.and_then(pinned));
    let Some(app) = app else {
        // File Explorer's windows and pins name no Start app, yet Windows
        // keeps its lists under its own ID.
        let pinned_path = pin.and_then(|pin| match &pin.target {
            TileTarget::Path(path) => Some(expand_environment_variables(path)),
            _ => None,
        });
        let program = entry.map(|entry| program_path(entry).to_owned()).or(pinned_path)?;
        return normalized_path(&program).ends_with(EXPLORER).then(|| (EXPLORER_ID.to_owned(), IdSource::Explorer));
    };
    Some(start_app_jump_list_id(app))
}

/// The ID a Start app's jump list is kept under: its own AppUserModelID,
/// else its AppsFolder name.
pub(in crate::app) fn start_app_jump_list_id(app: &InstalledApp) -> (String, IdSource) {
    match &app.app_user_model_id {
        Some(id) => (id.clone(), IdSource::StartApp),
        None => (app.parsing_name.clone(), IdSource::AppsFolder),
    }
}

/// Whether two pin targets are one: programs by their paths, `%VAR%`
/// expanded and normalized as `pin_holds` reads them, anything else by its
/// text.
pub(in crate::app) fn same_pin_target(first: &TileTarget, second: &TileTarget) -> bool {
    let program = |path: &str| normalized_path(&expand_environment_variables(path));
    match (first, second) {
        (TileTarget::Path(first), TileTarget::Path(second)) => {
            !program(first).is_empty() && program(first) == program(second)
        }
        _ => same_target_text(first, second),
    }
}

/// Whether a pin holds a window: the same rule as a Start target, or the
/// program an `app:` pin falls back to; and a window whose relaunch command
/// runs the pin's program, as a helper process's window does.
pub(in crate::app) fn pin_holds(pin: &PinRecord, entry: &WindowEntry, lookup: &AppLookup) -> bool {
    let program = match &pin.target {
        TileTarget::Path(path) => Some(path.as_str()),
        TileTarget::App(_) => pin.target_path.as_deref(),
        _ => None,
    }
    .map(|path| normalized_path(&expand_environment_variables(path)));
    let relaunches = relaunch_program(entry).is_some_and(|relaunch| {
        let relaunch = normalized_path(&expand_environment_variables(relaunch));
        program.as_deref() == Some(relaunch.as_str()) && runs_as_program(entry, &relaunch)
    });
    lookup.opens(&pin.target, entry)
        || relaunches
        || matches!(pin.target, TileTarget::App(_))
            && pin
                .target_path
                .as_deref()
                .is_some_and(|path| is_program_window(entry, &expand_environment_variables(path)))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AppLookup, relaunch_of};
    use crate::app::windows::model_tests::entry_of;
    use crate::config::TileTarget;
    use crate::platform::{InstalledApp, WindowIdentity};

    const POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";

    fn app(display: &str, parsing: &str, target: Option<&str>) -> InstalledApp {
        InstalledApp {
            display_name: display.to_owned(),
            parsing_name: parsing.to_owned(),
            app_user_model_id: None,
            link_target: target.map(str::to_owned),
        }
    }

    #[test]
    fn a_window_without_an_app_id_never_maps_to_a_shortcut_that_carries_arguments() {
        let apps = vec![
            app(
                "Developer PowerShell for VS 2022",
                r"{0139D44E}\Visual Studio 2022\Developer PowerShell.lnk",
                Some(POWERSHELL),
            ),
            app(
                "Windows PowerShell",
                r"{1AC14E77}\WindowsPowerShell\v1.0\powershell.exe",
                Some(POWERSHELL),
            ),
        ];
        let lookup = AppLookup::new(&apps);
        let console = entry_of(4, POWERSHELL);
        let found = lookup.app_of(&console).map(|app| app.display_name.as_str());
        assert_ne!(found, Some("Developer PowerShell for VS 2022"));
        assert_eq!(found, None, "two shortcuts share the target");
        let developer = TileTarget::App(apps[0].parsing_name.clone());
        assert!(!lookup.opens(&developer, &console));
    }

    #[test]
    fn a_lone_shortcut_named_for_another_program_never_claims_its_windows() {
        let apps = vec![app(
            "IDLE (Python 3.12)",
            r"{6D809377}\Python 3.12\IDLE (Python 3.12).lnk",
            Some(r"C:\Python312\pythonw.exe"),
        )];
        let lookup = AppLookup::new(&apps);
        let script = entry_of(5, r"C:\Python312\pythonw.exe");
        assert!(lookup.app_of(&script).is_none());
    }

    #[test]
    fn a_shortcut_named_for_its_program_and_an_app_id_both_match() {
        let apps = vec![
            app(
                "Code",
                r"{6D809377}\Microsoft VS Code\Code.lnk",
                Some(r"C:\Code\Code.exe"),
            ),
            app("Calculator", "Calc!App", None),
        ];
        let lookup = AppLookup::new(&apps);
        let editor = entry_of(6, r"C:\CODE\code.exe");
        assert_eq!(
            lookup.app_of(&editor).map(|app| app.display_name.as_str()),
            Some("Code")
        );
        let mut calculator = entry_of(7, r"C:\Windows\System32\ApplicationFrameHost.exe");
        calculator.identity = Some(WindowIdentity {
            app_user_model_id: Some("calc!app".to_owned()),
            ..WindowIdentity::default()
        });
        assert!(lookup.opens(&TileTarget::App("Calc!App".to_owned()), &calculator));
        assert!(lookup.opens(&TileTarget::Path(r"c:\code\CODE.exe".to_owned()), &editor));
    }

    #[test]
    fn two_shortcuts_named_for_one_program_leave_its_windows_unclaimed() {
        let apps = vec![
            app("Code", r"{A}\Code.lnk", Some(r"C:\Code\Code.exe")),
            app("Code", r"{B}\Code.lnk", Some(r"C:\Code\Code.exe")),
        ];
        let lookup = AppLookup::new(&apps);
        assert!(lookup.app_of(&entry_of(6, r"C:\Code\Code.exe")).is_none());
    }

    #[test]
    fn a_packaged_app_s_id_from_its_process_groups_finds_its_icon_relaunches_and_keeps_an_old_path_pin() {
        use crate::app::windows::identity::app_key;
        use crate::app::windows::pin_target::pin_target_of;
        use crate::config::store_from_text;
        const PHOTOS: &str = "Microsoft.Windows.Photos_8wekyb3d8bbwe!App";
        const EXE: &str = r"C:\Program Files\WindowsApps\Microsoft.Windows.Photos_8wekyb3d8bbwe\Photos.exe";
        let photos = InstalledApp {
            app_user_model_id: Some(PHOTOS.to_owned()),
            ..app("Photos", PHOTOS, None)
        };
        let lookup = AppLookup::new(&[photos]);
        let mut window = entry_of(9, EXE);
        // The window sets no id; the facts worker read its package's.
        window.identity = Some(WindowIdentity {
            app_user_model_id: Some(PHOTOS.to_owned()),
            ..WindowIdentity::default()
        });
        assert_eq!(app_key(&window), format!("id:{}", PHOTOS.to_lowercase()), "grouped as its app");
        assert_eq!(
            lookup.app_of(&window).map(|app| app.parsing_name.as_str()),
            Some(PHOTOS),
            "its icon and name are the app's, not the exe's"
        );
        assert_eq!(relaunch_of(&window, &lookup), Some((TileTarget::App(PHOTOS.to_owned()), true)));
        let pinned = pin_target_of(&window, &lookup).expect("pinnable");
        assert_eq!(pinned.target, TileTarget::App(PHOTOS.to_owned()), "a new pin is the app");
        let old = store_from_text(&format!("[pin.p]\norder = 1\ntarget = path:{EXE}\n"));
        assert!(super::pin_holds(&old.pins()[0], &window, &lookup), "an old path pin still holds it");
    }

    #[test]
    fn a_jump_list_is_the_window_s_own_app_id_s_else_its_start_app_s() {
        use super::{IdSource, jump_list_id};
        use crate::config::store_from_text;
        let id = |text: &str, source| Some((text.to_owned(), source));
        const CODE: &str = r"{6D809377-6AF0-444B-8957-A3773F02200E}\Microsoft VS Code\Code.exe";
        const NOTEPAD: &str = r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\notepad.exe";
        let code = InstalledApp { app_user_model_id: Some("Microsoft.VisualStudioCode".to_owned()), ..app("Code", CODE, Some(r"C:\Code\Code.exe")) };
        let notepad = app("Notepad", NOTEPAD, Some(r"C:\Windows\notepad.exe"));
        let lookup = AppLookup::new(&[code, notepad]);
        let mut explicit = entry_of(3, r"C:\Code\Code.exe");
        explicit.identity = Some(WindowIdentity { app_user_model_id: Some("Own.Id".to_owned()), ..WindowIdentity::default() });
        assert_eq!(jump_list_id(Some(&explicit), None, &lookup), id("Own.Id", IdSource::Window), "the window's own");
        explicit.identity.as_mut().expect("set").app_id_from_process = true;
        assert_eq!(jump_list_id(Some(&explicit), None, &lookup), id("Own.Id", IdSource::Process), "its package's");
        let editor = entry_of(4, r"C:\Code\Code.exe");
        let code_id = id("Microsoft.VisualStudioCode", IdSource::StartApp);
        assert_eq!(jump_list_id(Some(&editor), None, &lookup), code_id);
        let pad = entry_of(5, r"C:\Windows\notepad.exe");
        assert_eq!(jump_list_id(Some(&pad), None, &lookup), id(NOTEPAD, IdSource::AppsFolder), "the AppsFolder name");
        let pins = store_from_text(&format!("[pin.p]\norder = 1\ntarget = app:{CODE}\n"));
        assert_eq!(jump_list_id(None, Some(&pins.pins()[0]), &lookup), code_id, "a pin with no window");
        assert_eq!(jump_list_id(Some(&entry_of(6, r"C:\Tools\tool.exe")), None, &lookup), None, "no app known");
        let explorer = id("Microsoft.Windows.Explorer", IdSource::Explorer);
        assert_eq!(jump_list_id(Some(&entry_of(7, r"C:\WINDOWS\explorer.exe")), None, &lookup), explorer, "its window");
        let pinned = store_from_text("[pin.e]\norder = 1\ntarget = path:C:\\Windows\\explorer.exe\n");
        assert_eq!(jump_list_id(None, Some(&pinned.pins()[0]), &lookup), explorer, "its pin");
    }

    #[test]
    fn an_explorer_pin_holds_only_explorer_s_windows_and_a_generic_host_holds_all_it_runs() {
        use super::pin_holds;
        use crate::config::store_from_text;
        let with_id = |bits: isize, path: &str, id: Option<&str>| {
            let mut entry = entry_of(bits, path);
            entry.identity = id.map(|id| WindowIdentity {
                app_user_model_id: Some(id.to_owned()),
                ..WindowIdentity::default()
            });
            entry
        };
        let lookup = AppLookup::new(&[]);
        let by_path = store_from_text("[pin.e]\norder = 1\ntarget = path:C:\\Windows\\explorer.exe\n");
        let by_app = store_from_text(
            "[pin.e]\norder = 1\ntarget = app:Contoso.Files\ntarget_path = C:\\Windows\\explorer.exe\n",
        );
        let java = store_from_text("[pin.j]\norder = 1\ntarget = path:C:\\Java\\javaw.exe\n");
        let explorer = r"C:\WINDOWS\explorer.exe";
        let panel = with_id(1, explorer, Some("Microsoft.Windows.ControlPanel"));
        let folder = with_id(2, explorer, Some("microsoft.windows.explorer"));
        let unread = with_id(3, explorer, None);
        for pin in [&by_path.pins()[0], &by_app.pins()[0]] {
            assert!(!pin_holds(pin, &panel, &lookup), "Control Panel is not Explorer's window");
            assert!(pin_holds(pin, &folder, &lookup), "Explorer's own ID");
            assert!(pin_holds(pin, &unread, &lookup), "no ID read yet");
        }
        let tool = with_id(4, r"C:\Java\javaw.exe", Some("Some.Other.Id"));
        assert!(pin_holds(&java.pins()[0], &tool, &lookup), "a generic host holds every window it runs");
        let target = TileTarget::Path(explorer.to_owned());
        assert!(!lookup.opens(&target, &panel) && lookup.opens(&target, &folder));
    }

    #[test]
    fn explorer_s_rule_follows_a_relaunch_command_and_belongs_to_its_own_folder_only() {
        use super::pin_holds;
        use crate::config::store_from_text;
        let relaunching = |bits: isize, process: &str, relaunch: &str, id: &str| {
            let mut entry = entry_of(bits, process);
            entry.identity = Some(WindowIdentity {
                app_user_model_id: Some(id.to_owned()),
                relaunch_command: Some(format!("\"{relaunch}\"")),
                ..WindowIdentity::default()
            });
            entry
        };
        let lookup = AppLookup::new(&[]);
        let pin = store_from_text("[pin.e]\norder = 1\ntarget = path:C:\\Windows\\explorer.exe\n");
        let host = r"C:\Windows\System32\ApplicationFrameHost.exe";
        let foreign = relaunching(1, host, r"C:\Windows\explorer.exe", "Microsoft.Windows.ControlPanel");
        assert!(!pin_holds(&pin.pins()[0], &foreign, &lookup), "a foreign app that relaunches through explorer.exe");
        let own = relaunching(2, host, r"C:\Windows\explorer.exe", "Microsoft.Windows.Explorer");
        assert!(pin_holds(&pin.pins()[0], &own, &lookup), "Explorer's own ID");
        let elsewhere = store_from_text("[pin.t]\norder = 1\ntarget = path:C:\\Tools\\explorer.exe\n");
        let tool = relaunching(3, r"C:\Tools\explorer.exe", r"C:\Tools\explorer.exe", "Some.Other.Id");
        assert!(pin_holds(&elsewhere.pins()[0], &tool, &lookup), "an explorer.exe outside the Windows folder is a generic host");
        let helper = relaunching(4, host, r"C:\Tools\explorer.exe", "Some.Other.Id");
        assert!(pin_holds(&elsewhere.pins()[0], &helper, &lookup), "and so is its relaunch");
    }

    #[test]
    fn a_start_app_s_jump_list_is_its_own_app_id_s_else_its_apps_folder_name() {
        use super::{IdSource, start_app_jump_list_id};
        let packaged = InstalledApp { app_user_model_id: Some("Contoso.Mail".to_owned()), ..app("Mail", "Contoso.Mail_8x!App", None) };
        let program = app("Tool", r"{6D809377-6AF0-444B-8957-A3773F02200E}\Tool\tool.exe", Some(r"C:\Tool\tool.exe"));
        assert_eq!(start_app_jump_list_id(&packaged), ("Contoso.Mail".to_owned(), IdSource::StartApp));
        let expected = (r"{6D809377-6AF0-444B-8957-A3773F02200E}\Tool\tool.exe".to_owned(), IdSource::AppsFolder);
        assert_eq!(start_app_jump_list_id(&program), expected, "the AppsFolder name");
    }

    #[test]
    fn a_new_window_runs_only_the_windows_own_app_id_or_program() {
        let apps = vec![
            app("Calculator", "Calc!App", None),
            app(
                "Developer PowerShell for VS 2022",
                r"{0139D44E}\Developer PowerShell.lnk",
                Some(POWERSHELL),
            ),
        ];
        let lookup = AppLookup::new(&apps);
        let console = entry_of(4, POWERSHELL);
        assert_eq!(
            relaunch_of(&console, &lookup),
            Some((TileTarget::Path(POWERSHELL.to_owned()), false))
        );
        let with_id = |id: &str| {
            let mut entry = entry_of(7, r"C:\Windows\System32\ApplicationFrameHost.exe");
            entry.identity = Some(WindowIdentity {
                app_user_model_id: Some(id.to_owned()),
                ..WindowIdentity::default()
            });
            entry
        };
        assert_eq!(
            relaunch_of(&with_id("Calc!App"), &lookup),
            Some((TileTarget::App("Calc!App".to_owned()), true))
        );
        assert_eq!(relaunch_of(&with_id("Browser.WebApp.1"), &lookup), None);
        let frame = entry_of(8, r"C:\Windows\System32\ApplicationFrameHost.exe");
        assert_eq!(relaunch_of(&frame, &lookup), None);
    }

    #[test]
    fn a_program_s_file_name_finds_its_one_shortcut_named_for_it_whatever_the_case() {
        let apps = vec![
            app("ArtCraft", "ArtCraft.Desktop.2", Some(r"C:\Tools\ArtCraft\artcraft.exe")),
            app("IDLE (Python 3.12)", r"{A}\IDLE (Python 3.12).lnk", Some(r"C:\Python312\pythonw.exe")),
            app("Code", r"{B}\Code.lnk", Some(r"C:\Code\Code.exe")),
            app("Code", r"{C}\Code.lnk", Some(r"D:\Other\code.exe")),
        ];
        let lookup = AppLookup::new(&apps);
        let found = |name: &str| lookup.app_of_file_name(name).map(|app| app.parsing_name.as_str());
        assert_eq!(found("ARTCRAFT.exe"), Some("ArtCraft.Desktop.2"));
        assert_eq!(found("pythonw.exe"), None, "the one shortcut is not named for its program");
        assert_eq!(found("code.exe"), None, "two shortcuts run that file name");
        assert_eq!(found("missing.exe"), None);
    }

    const EXPLORER_EXE: &str = r"C:\Windows\explorer.exe";

    /// The list as Windows gives it in French: File Explorer's entry leads to
    /// a shell folder, and another app's shortcut runs its program.
    fn french_list() -> AppLookup {
        let explorer = InstalledApp {
            app_user_model_id: Some("Microsoft.Windows.Explorer".to_owned()),
            ..app("Explorateur de fichiers", "Microsoft.Windows.Explorer", Some("::{52205FD8-5DFB-447D-801A-D0B52F2E83E1}"))
        };
        AppLookup::new(&[explorer, app("Kit", "Kit.Docs", Some(EXPLORER_EXE)), app("Code", r"{B}\Code.lnk", Some(r"C:\Code\Code.exe"))])
    }

    #[test]
    fn file_explorer_goes_by_the_name_windows_gives_it_wherever_it_is_named() {
        let lookup = french_list();
        let folder = entry_of(1, r"C:\WINDOWS\Explorer.EXE");
        assert_eq!(lookup.window_name(&folder), "Explorateur de fichiers");
        assert_eq!(lookup.listed_name(&folder), Some("Explorateur de fichiers"));
        assert_eq!(lookup.program_name(EXPLORER_EXE), "Explorateur de fichiers");
        assert_eq!(lookup.program_name(r"%SystemRoot%\explorer.exe"), "Explorateur de fichiers", "as a pin writes it");
        assert_eq!(AppLookup::new(&[]).window_name(&folder), "Explorer", "until the list arrives");
    }

    #[test]
    fn only_file_explorer_s_own_windows_take_its_name() {
        let lookup = french_list();
        let mut panel = entry_of(2, EXPLORER_EXE);
        panel.identity = Some(WindowIdentity { app_user_model_id: Some("Some.Panel".to_owned()), ..WindowIdentity::default() });
        assert_eq!((lookup.listed_name(&panel), lookup.window_name(&panel).as_str()), (None, "explorer"));
        assert_eq!(lookup.window_name(&entry_of(3, r"D:\Tools\explorer.exe")), "explorer", "another program of that name");
        assert_eq!(lookup.window_name(&entry_of(4, r"C:\Code\Code.exe")), "Code");
        assert_eq!(lookup.window_name(&entry_of(5, r"C:\Tools\Paint.NET.exe")), "Paint.NET");
    }

    #[test]
    fn its_name_changes_nothing_of_what_file_explorer_s_windows_open_or_match() {
        let lookup = french_list();
        let folder = entry_of(6, EXPLORER_EXE);
        assert!(lookup.app_of(&folder).is_none(), "its icon, pins and tiles go by its program");
        assert_eq!(relaunch_of(&folder, &lookup), Some((TileTarget::Path(EXPLORER_EXE.to_owned()), false)));
        assert!(lookup.opens(&TileTarget::Path(r"%SystemRoot%\explorer.exe".to_owned()), &folder));
        assert!(!lookup.opens(&TileTarget::App("Microsoft.Windows.Explorer".to_owned()), &folder));
    }
}
