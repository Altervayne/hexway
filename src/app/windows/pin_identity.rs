//! What a bar pin, a Start tile or a quick ring item of an installed app
//! shows, derived each time it is drawn and never written. An updater can
//! make its Start shortcut again under a new AppsFolder name or AppUserModelID while its
//! program stays where it was: the stored name then leaves the list, though
//! the pin still launches through its program. It shows the stored app while
//! the list holds it; else, from a complete list, the one listed app whose
//! shortcut runs the stored program, by the rule that never guesses
//! (`app_of_program`); else the program itself while it is there; else what
//! the stored target says, as it always does before the first complete list.
//! A re-matched pin or tile may be updated to that app, unless one of that
//! app is there already.

// -- Crate Imports --
use super::app_lookup::{AppLookup, same_pin_target};
use super::bar_place::target_icon;
use crate::config::{PinRecord, StartLayout, StartTile, TileTarget};
use crate::platform::{InstalledApp, ProgramStrings, expand_environment_variables};
use crate::ui::{IconOf, TileIdentity};

/// What a stored target shows as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum Shown<'lookup> {
    /// The stored app, which the list holds.
    App(&'lookup InstalledApp),
    /// The stored app is gone, and this listed app's one shortcut runs the
    /// stored program.
    Rematched(&'lookup InstalledApp),
    /// No listed app runs the stored program, which is there: its path as
    /// stored.
    Program(String),
    /// What the stored target says.
    AsStored,
}

/// What `target`, falling back to `target_path`, shows as. `apps_known`
/// says a complete list of the installed apps arrived; `program_exists`
/// says whether a program is there, as the last look found it.
pub(in crate::app) fn shown_identity<'lookup>(
    target: &TileTarget,
    target_path: Option<&str>,
    lookup: &'lookup AppLookup,
    apps_known: bool,
    program_exists: &dyn Fn(&str) -> bool,
) -> Shown<'lookup> {
    let TileTarget::App(name) = target else {
        return Shown::AsStored;
    };
    if !apps_known {
        return Shown::AsStored;
    }
    if let Some(app) = lookup.app_named(name) {
        return Shown::App(app);
    }
    let Some(program) = target_path else {
        return Shown::AsStored;
    };
    if let Some(app) = lookup.app_of_program(&expand_environment_variables(program)) {
        return Shown::Rematched(app);
    }
    if program_exists(program) {
        return Shown::Program(program.to_owned());
    }
    Shown::AsStored
}

/// The name a program's version resource gives it: its file description,
/// else its product name, each trimmed; `None` when both are empty.
pub(in crate::app) fn program_name(strings: &ProgramStrings) -> Option<String> {
    [&strings.description, &strings.product]
        .into_iter()
        .flatten()
        .map(|text| text.trim())
        .find(|text| !text.is_empty())
        .map(str::to_owned)
}

/// The name shown: the person's `label`, else the listed app's, else the
/// name the program gives itself in `strings`, else `derived`, the name the
/// stored target gives.
pub(in crate::app) fn shown_name(
    label: Option<&str>,
    shown: &Shown<'_>,
    strings: Option<&ProgramStrings>,
    derived: impl FnOnce() -> String,
) -> String {
    if let Some(label) = label {
        return label.to_owned();
    }
    match shown {
        Shown::App(app) | Shown::Rematched(app) => app.display_name.clone(),
        Shown::Program(_) => strings.and_then(program_name).unwrap_or_else(derived),
        Shown::AsStored => derived(),
    }
}

/// The icon shown, `stored` being the stored target's: that one while the
/// person `chosen` an icon for it, else the listed app's, else the
/// program's own; the stored one otherwise, whose initial stands in when
/// the shell has no icon for it.
pub(in crate::app) fn shown_icon(stored: IconOf, shown: &Shown<'_>, chosen: bool) -> IconOf {
    if chosen {
        return stored;
    }
    match shown {
        Shown::App(app) | Shown::Rematched(app) => IconOf::App(app.parsing_name.clone()),
        Shown::Program(path) => IconOf::Path(path.clone()),
        Shown::AsStored => stored,
    }
}

/// The name and icon a bar pin on a button with no window or a quick ring
/// item shows, as `shown`, its own `label` first; `chosen` says the person
/// chose an icon for its stored `target`; `derived` names it when nothing
/// else does.
pub(in crate::app) fn stored_shown(
    (label, target): (Option<&str>, &TileTarget),
    shown: &Shown<'_>,
    strings: Option<&ProgramStrings>,
    chosen: bool,
    derived: impl FnOnce() -> String,
) -> (String, IconOf) {
    let name = shown_name(label, shown, strings, derived);
    (name, shown_icon(target_icon(target), shown, chosen))
}

/// What a button shows for its app, name and icon: the app of its windows;
/// else, for a button holding only its pin, the pin as `pin` gives it; none
/// when neither names an app.
pub(in crate::app) fn button_app(
    window_app: Option<&InstalledApp>,
    has_windows: bool,
    pin: impl FnOnce() -> Option<(String, IconOf)>,
) -> Option<(String, IconOf)> {
    if let Some(app) = window_app {
        return Some((app.display_name.clone(), IconOf::App(app.parsing_name.clone())));
    }
    if has_windows {
        return None;
    }
    pin()
}

/// What a Start tile of the app `parsing_name`, falling back to
/// `target_path`, shows in place of its app, as `shown`: none while the list
/// holds its app or nothing stands in for it. It can be updated to the app
/// now listed unless `layout` holds a tile of that app already.
pub(in crate::app) fn tile_identity(
    (parsing_name, target_path): (&str, Option<&str>),
    shown: &Shown<'_>,
    (strings, chosen): (Option<&ProgramStrings>, bool),
    layout: &StartLayout,
) -> Option<TileIdentity> {
    if matches!(shown, Shown::App(_) | Shown::AsStored) {
        return None;
    }
    let name = shown_name(None, shown, strings, String::new);
    Some(TileIdentity {
        parsing_name: parsing_name.to_owned(),
        target_path: target_path.map(str::to_owned),
        name: Some(name).filter(|name| !name.is_empty()),
        icon: shown_icon(IconOf::App(parsing_name.to_owned()), shown, chosen),
        app: match shown {
            Shown::Rematched(app) => Some(app.parsing_name.clone()),
            Shown::App(_) | Shown::Program(_) | Shown::AsStored => None,
        },
        update_to: tile_update(layout, shown).map(|app| app.parsing_name.clone()),
    })
}

/// The app a pin shown as `shown` can be updated to: the one now listed for
/// its program, unless one of `pins` opens it already, since a second pin of
/// one app is hidden.
pub(in crate::app) fn pin_update<'lookup>(pins: &[PinRecord], shown: &Shown<'lookup>) -> Option<&'lookup InstalledApp> {
    let Shown::Rematched(app) = shown else {
        return None;
    };
    let target = TileTarget::App(app.parsing_name.clone());
    (!pins.iter().any(|pin| same_pin_target(&pin.target, &target))).then_some(*app)
}

/// The app a tile shown as `shown` can be updated to: the one now listed for
/// its program, unless `layout` holds a tile of it already.
pub(in crate::app) fn tile_update<'lookup>(layout: &StartLayout, shown: &Shown<'lookup>) -> Option<&'lookup InstalledApp> {
    let Shown::Rematched(app) = shown else {
        return None;
    };
    let opens = |tile: &StartTile| matches!(&tile.target, Some(TileTarget::App(name)) if name.eq_ignore_ascii_case(&app.parsing_name));
    layout.tile_address(opens).is_none().then_some(*app)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Shown, program_name, shown_icon, shown_identity, shown_name};
    use crate::app::windows::app_lookup::AppLookup;
    use crate::config::TileTarget;
    use crate::platform::{InstalledApp, ProgramStrings};
    use crate::ui::IconOf;

    const OLD: &str = r"{6D809377-6AF0-444B-8957-A3773F02200E}\ArtCraft\ArtCraft.exe";
    const NEW: &str = "ArtCraft.Desktop.2";
    const PROGRAM: &str = r"C:\Tools\ArtCraft\artcraft.exe";

    fn app(display: &str, parsing: &str, target: Option<&str>) -> InstalledApp {
        InstalledApp {
            display_name: display.to_owned(),
            parsing_name: parsing.to_owned(),
            app_user_model_id: None,
            link_target: target.map(str::to_owned),
        }
    }

    fn stale() -> TileTarget {
        TileTarget::App(OLD.to_owned())
    }

    fn there(_: &str) -> bool {
        true
    }

    fn gone(_: &str) -> bool {
        false
    }

    #[test]
    fn a_listed_app_shows_as_itself_and_a_gone_one_as_the_one_app_running_its_program() {
        let listed = AppLookup::new(&[app("ArtCraft", OLD, Some(PROGRAM))]);
        let shown = shown_identity(&stale(), Some(PROGRAM), &listed, true, &gone);
        assert!(matches!(shown, Shown::App(found) if found.parsing_name == OLD));
        let moved = AppLookup::new(&[app("ArtCraft", NEW, Some(r"c:\tools\ARTCRAFT\ArtCraft.exe"))]);
        let shown = shown_identity(&stale(), Some(PROGRAM), &moved, true, &gone);
        assert!(matches!(shown, Shown::Rematched(found) if found.parsing_name == NEW), "{shown:?}");
    }

    #[test]
    fn a_program_no_app_runs_shows_while_it_is_there_and_the_stored_target_otherwise() {
        let empty = AppLookup::new(&[]);
        assert_eq!(shown_identity(&stale(), Some(PROGRAM), &empty, true, &there), Shown::Program(PROGRAM.to_owned()));
        assert_eq!(shown_identity(&stale(), Some(PROGRAM), &empty, true, &gone), Shown::AsStored, "the program is gone");
        assert_eq!(shown_identity(&stale(), None, &empty, true, &there), Shown::AsStored, "no program stored");
        let path = TileTarget::Path(PROGRAM.to_owned());
        assert_eq!(shown_identity(&path, Some(PROGRAM), &empty, true, &there), Shown::AsStored, "a path pin is itself");
    }

    #[test]
    fn before_the_first_complete_list_everything_shows_as_stored() {
        let listed = AppLookup::new(&[app("ArtCraft", OLD, Some(PROGRAM))]);
        assert_eq!(shown_identity(&stale(), Some(PROGRAM), &listed, false, &there), Shown::AsStored);
        let moved = AppLookup::new(&[app("ArtCraft", NEW, Some(PROGRAM))]);
        assert_eq!(shown_identity(&stale(), Some(PROGRAM), &moved, false, &there), Shown::AsStored);
    }

    #[test]
    fn a_re_match_never_guesses() {
        let two = AppLookup::new(&[
            app("ArtCraft", NEW, Some(PROGRAM)),
            app("ArtCraft (safe mode)", "ArtCraft.Safe", Some(PROGRAM)),
        ]);
        assert_eq!(shown_identity(&stale(), Some(PROGRAM), &two, true, &gone), Shown::AsStored, "two shortcuts run it");
        let other = AppLookup::new(&[app("Paint Studio", r"{A}\Paint Studio.lnk", Some(PROGRAM))]);
        let shown = shown_identity(&stale(), Some(PROGRAM), &other, true, &there);
        assert_eq!(shown, Shown::Program(PROGRAM.to_owned()), "a shortcut not named for the program");
        let named_alike = AppLookup::new(&[app("ArtCraft", NEW, Some(r"C:\Tools\ArtCraft 2\artcraft.exe"))]);
        let shown = shown_identity(&stale(), Some(PROGRAM), &named_alike, true, &gone);
        assert_eq!(shown, Shown::AsStored, "never by its name or a versioned folder");
    }

    #[test]
    fn the_name_is_the_label_then_the_app_s_then_the_program_s_then_the_stored_one() {
        let moved = app("ArtCraft", NEW, Some(PROGRAM));
        let derived = || "ArtCraft.exe".to_owned();
        let strings = ProgramStrings { description: Some("  ".to_owned()), product: Some(" ArtCraft Studio ".to_owned()) };
        let rematched = Shown::Rematched(&moved);
        assert_eq!(shown_name(Some("Mine"), &rematched, None, derived), "Mine");
        assert_eq!(shown_name(None, &rematched, None, derived), "ArtCraft");
        let program = Shown::Program(PROGRAM.to_owned());
        assert_eq!(shown_name(None, &program, Some(&strings), derived), "ArtCraft Studio", "an empty description is skipped");
        assert_eq!(shown_name(None, &program, None, derived), "ArtCraft.exe");
        assert_eq!(shown_name(None, &Shown::AsStored, Some(&strings), derived), "ArtCraft.exe");
        let described = ProgramStrings { description: Some("ArtCraft Editor".to_owned()), product: Some("ArtCraft".to_owned()) };
        assert_eq!(program_name(&described).as_deref(), Some("ArtCraft Editor"), "the description first");
        assert_eq!(program_name(&ProgramStrings::default()), None);
    }

    #[test]
    fn the_icon_is_the_person_s_then_the_app_s_then_the_program_s_then_the_stored_one() {
        let moved = app("ArtCraft", NEW, Some(PROGRAM));
        let stored = IconOf::App(OLD.to_owned());
        assert_eq!(shown_icon(stored.clone(), &Shown::Rematched(&moved), true), stored, "the person chose one");
        assert_eq!(shown_icon(stored.clone(), &Shown::Rematched(&moved), false), IconOf::App(NEW.to_owned()));
        let program = Shown::Program(PROGRAM.to_owned());
        assert_eq!(shown_icon(stored.clone(), &program, false), IconOf::Path(PROGRAM.to_owned()));
        assert_eq!(shown_icon(stored.clone(), &Shown::AsStored, false), stored, "its initial stands in");
    }

    #[test]
    fn a_pin_with_no_window_shows_its_app_s_name_and_icon() {
        use super::stored_shown;
        use crate::app::windows::bar_place::target_name;
        use crate::config::store_from_text;
        const CALCULATOR: &str = "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App";
        let store = store_from_text(&format!(
            "[pin.c]\norder = 1\ntarget = app:{CALCULATOR}\n\
             [pin.a]\norder = 2\ntarget = app:{OLD}\ntarget_path = {PROGRAM}\n\
             [pin.m]\norder = 3\ntarget = app:{OLD}2\ntarget_path = {PROGRAM}\nlabel = Mine\n"
        ));
        let lookup = AppLookup::new(&[app("Calculator", CALCULATOR, None), app("ArtCraft", NEW, Some(PROGRAM))]);
        let face = |at: usize| {
            let pin = &store.pins()[at];
            let shown = shown_identity(&pin.target, pin.target_path.as_deref(), &lookup, true, &gone);
            stored_shown((pin.label.as_deref(), &pin.target), &shown, None, false, || target_name(&pin.target))
        };
        assert_eq!(face(0), ("Calculator".to_owned(), IconOf::App(CALCULATOR.to_owned())), "its app's, not its id's");
        assert_eq!(face(1), ("ArtCraft".to_owned(), IconOf::App(NEW.to_owned())), "the app now listed");
        assert_eq!(face(2).0, "Mine", "a label of its own first");
    }

    #[test]
    fn a_stale_path_form_tile_stands_in_as_the_app_now_listed_or_its_program() {
        use super::tile_identity;
        use crate::config::StartLayout;
        let moved = app("ArtCraft", NEW, Some(PROGRAM));
        let stored = (OLD, Some(PROGRAM));
        let empty = StartLayout::default();
        let identity = tile_identity(stored, &Shown::Rematched(&moved), (None, false), &empty).expect("stands in");
        assert_eq!(identity.name.as_deref(), Some("ArtCraft"));
        assert_eq!(identity.app.as_deref(), Some(NEW), "it shows as the app now listed");
        assert_eq!(identity.update_to.as_deref(), Some(NEW), "and can be updated to it");
        assert_eq!(identity.icon, IconOf::App(NEW.to_owned()));
        let strings = ProgramStrings { description: Some("ArtCraft Editor".to_owned()), product: None };
        let program = Shown::Program(PROGRAM.to_owned());
        let named = tile_identity(stored, &program, (Some(&strings), false), &empty).expect("stands in");
        assert_eq!((named.name.as_deref(), named.update_to), (Some("ArtCraft Editor"), None), "nothing to update to");
        let unnamed = tile_identity(stored, &program, (None, false), &empty).expect("stands in");
        assert_eq!(unnamed.name, None, "the name its target gives stays");
        assert_eq!(tile_identity(stored, &Shown::App(&moved), (None, false), &empty), None, "its app is listed");
        assert_eq!(tile_identity(stored, &Shown::AsStored, (None, false), &empty), None);
    }

    #[test]
    fn a_pin_or_a_tile_is_never_updated_to_an_app_already_there() {
        use super::{pin_update, tile_update};
        use crate::config::{resolve_start_layout, store_from_text};
        let moved = app("ArtCraft", NEW, Some(PROGRAM));
        let rematched = Shown::Rematched(&moved);
        let lone = store_from_text(&format!("[pin.a]\norder = 1\ntarget = app:{OLD}\ntarget_path = {PROGRAM}\n"));
        assert_eq!(pin_update(lone.pins(), &rematched), Some(&moved));
        let both = store_from_text(&format!(
            "[pin.a]\norder = 1\ntarget = app:{OLD}\ntarget_path = {PROGRAM}\n[pin.b]\norder = 2\ntarget = app:{NEW}\n\
             [page.p]\norder = 1\n[tile.t]\nparent = page.p\norder = 1\ntarget = app:{}\n",
            NEW.to_lowercase()
        ));
        assert_eq!(pin_update(both.pins(), &rematched), None, "a pin of the new app is there");
        assert_eq!(tile_update(&resolve_start_layout(lone.start(), &[]), &rematched), Some(&moved));
        assert_eq!(tile_update(&resolve_start_layout(both.start(), &[]), &rematched), None, "a tile of it is there");
        assert_eq!(pin_update(lone.pins(), &Shown::Program(PROGRAM.to_owned())), None, "only a re-match");
    }

    #[test]
    fn a_button_with_a_window_keeps_its_window_s_app() {
        use super::button_app;
        let window = app("Paint", "Paint!App", None);
        let pin = || Some(("ArtCraft".to_owned(), IconOf::App(NEW.to_owned())));
        let painted = ("Paint".to_owned(), IconOf::App("Paint!App".to_owned()));
        assert_eq!(button_app(Some(&window), true, pin), Some(painted), "its window's app");
        assert_eq!(button_app(None, true, pin), None, "a window of no app: its pin is not asked");
        assert_eq!(button_app(None, false, pin), pin(), "only its pin");
    }

    #[test]
    fn a_new_list_landing_writes_nothing() {
        use super::{stored_shown, tile_identity};
        use crate::app::windows::bar_place::target_name;
        use crate::config::{resolve_start_layout, store_from_text};
        let store = store_from_text(&format!(
            "[pin.a]\norder = 1\ntarget = app:{OLD}\ntarget_path = {PROGRAM}\n\
             [page.p]\norder = 1\n\
             [tile.t]\nparent = page.p\norder = 1\nsize = medium\ntarget = app:{OLD}\ntarget_path = {PROGRAM}\n"
        ));
        let before = store.line_texts();
        let lookup = AppLookup::new(&[app("ArtCraft", NEW, Some(PROGRAM))]);
        let pin = &store.pins()[0];
        let shown = shown_identity(&pin.target, pin.target_path.as_deref(), &lookup, true, &there);
        assert_eq!(stored_shown((pin.label.as_deref(), &pin.target), &shown, None, false, || target_name(&pin.target)).0, "ArtCraft");
        let layout = resolve_start_layout(store.start(), &[]);
        let tile = layout.tiles().next().expect("the tile");
        let shown = shown_identity(tile.target.as_ref().expect("a target"), tile.target_path.as_deref(), &lookup, true, &there);
        assert!(tile_identity((OLD, Some(PROGRAM)), &shown, (None, false), &layout).is_some());
        assert_eq!(store.line_texts(), before, "shown as the app now listed, the file unchanged");
        assert_eq!(store.pins()[0].target, TileTarget::App(OLD.to_owned()), "the pin still names its stored app");
    }
}
