//! The installed app a closed hive member shows as and opens, derived each
//! time it is drawn and never written. A member stores the AppsFolder name
//! of the entry it opens as; an updater can make its Start entry again under
//! a new name, which leaves the stored one off the list. It then shows as the
//! one listed app whose shortcut runs the program in its `match_process`, by
//! the rule that never guesses (`app_of_file_name`), and only from a complete
//! list. A member that stores an AppUserModelID is re-matched only to an app
//! with that same ID, so a shared host (a browser behind a web app) never
//! stands for the app that ran in it. A member with no app, or no program to
//! go by, shows as stored. A routine step's app target is re-matched by the
//! same rule (`stored_app_shown`).

// -- Crate Imports --
use crate::app::windows::app_lookup::AppLookup;
use crate::app::windows::pin_identity::Shown;
use crate::config::{HiveMember, TileTarget, WindowMatcher};
use crate::platform::InstalledApp;

/// What `member`'s stored app shows as: that app while the list holds it;
/// else, when `apps_known` says the list is complete, the one listed app
/// that runs its program's file name, and carries the member's
/// AppUserModelID when it stores one; else as stored.
pub(in crate::app) fn member_shown<'lookup>(
    member: &HiveMember,
    lookup: &'lookup AppLookup,
    apps_known: bool,
) -> Shown<'lookup> {
    stored_app_shown(member.app.as_deref(), member.matcher.as_ref(), lookup, apps_known)
}

/// What the stored app `name` shows as, `matcher` naming the program its
/// window runs (and its AppUserModelID, when stored), by `member_shown`'s
/// rule.
pub(in crate::app) fn stored_app_shown<'lookup>(
    name: Option<&str>,
    matcher: Option<&WindowMatcher>,
    lookup: &'lookup AppLookup,
    apps_known: bool,
) -> Shown<'lookup> {
    let Some(name) = name else {
        return Shown::AsStored;
    };
    if let Some(app) = lookup.app_named(name) {
        return Shown::App(app);
    }
    let program = matcher.and_then(|matcher| matcher.process.as_deref());
    let id = matcher.and_then(|matcher| matcher.app_user_model_id.as_deref());
    let same_id = |app: &InstalledApp| {
        id.is_none_or(|id| app.app_user_model_id.as_deref().is_some_and(|own| own.eq_ignore_ascii_case(id)))
    };
    match program.filter(|_| apps_known).and_then(|program| lookup.app_of_file_name(program)).filter(|app| same_id(app)) {
        Some(app) => Shown::Rematched(app),
        None => Shown::AsStored,
    }
}

/// What opening `member` launches, `shown` being what it shows as: its
/// stored app while that is listed, the re-matched app's current entry
/// otherwise, nothing when no listed app stands for it.
pub(in crate::app) fn member_launch(member: &HiveMember, shown: &Shown<'_>) -> Option<TileTarget> {
    match shown {
        Shown::App(_) => member.app.clone().map(TileTarget::App),
        Shown::Rematched(app) => Some(TileTarget::App(app.parsing_name.clone())),
        Shown::Program(_) | Shown::AsStored => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{member_launch, member_shown};
    use crate::app::hives::member_label::{LabelWords, member_label};
    use crate::app::windows::app_lookup::AppLookup;
    use crate::app::windows::pin_identity::{Shown, shown_icon};
    use crate::config::{HiveMember, TileTarget, store_from_text};
    use crate::platform::InstalledApp;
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

    fn members(text: &str) -> Vec<HiveMember> {
        store_from_text(text).hives()[0].members.clone()
    }

    fn stale() -> HiveMember {
        members(&format!("[hive.h]\n[hive_member.h.a]\napp = app:{OLD}\nmatch_process = ARTCRAFT.exe\n")).remove(0)
    }

    fn moved() -> AppLookup {
        AppLookup::new(&[app("ArtCraft", NEW, Some(PROGRAM))])
    }

    #[test]
    fn a_listed_app_shows_as_itself_and_a_stale_one_as_the_one_named_shortcut_of_its_program() {
        let listed = AppLookup::new(&[app("ArtCraft", OLD, Some(PROGRAM))]);
        assert!(matches!(member_shown(&stale(), &listed, true), Shown::App(found) if found.parsing_name == OLD));
        let relisted = moved();
        let shown = member_shown(&stale(), &relisted, true);
        assert!(matches!(shown, Shown::Rematched(found) if found.parsing_name == NEW), "{shown:?}");
        let upper = AppLookup::new(&[app("ArtCraft", NEW, Some(r"C:\TOOLS\ARTCRAFT\ArtCraft.EXE"))]);
        assert!(matches!(member_shown(&stale(), &upper, true), Shown::Rematched(_)), "case does not matter");
    }

    #[test]
    fn the_stored_app_wins_over_a_newer_entry_listed_with_it() {
        let both = AppLookup::new(&[app("ArtCraft", OLD, Some(PROGRAM)), app("ArtCraft", NEW, Some(PROGRAM))]);
        assert!(matches!(member_shown(&stale(), &both, true), Shown::App(found) if found.parsing_name == OLD));
    }

    #[test]
    fn nothing_that_could_be_a_guess_is_re_matched() {
        let two = AppLookup::new(&[
            app("ArtCraft", NEW, Some(PROGRAM)),
            app("ArtCraft (safe mode)", "ArtCraft.Safe", Some(r"D:\Other\artcraft.exe")),
        ]);
        assert_eq!(member_shown(&stale(), &two, true), Shown::AsStored, "two shortcuts run that file name");
        let unnamed = AppLookup::new(&[app("IDLE (Python 3.12)", r"{A}\IDLE.lnk", Some(r"C:\Python312\artcraft.exe"))]);
        assert_eq!(member_shown(&stale(), &unnamed, true), Shown::AsStored, "a shortcut not named for its program");
        assert_eq!(member_shown(&stale(), &moved(), false), Shown::AsStored, "an incomplete list");
        let no_app = "[hive.h]\n[hive_member.h.a]\nmatch_process = artcraft.exe\n";
        assert_eq!(member_shown(&members(no_app)[0], &moved(), true), Shown::AsStored, "no app stored");
        let no_program = format!("[hive.h]\n[hive_member.h.a]\napp = app:{OLD}\nmatch_aumid = ArtCraft.Id\n");
        assert_eq!(member_shown(&members(&no_program)[0], &moved(), true), Shown::AsStored, "no program stored");
        let unusable = format!("[hive.h]\n[hive_member.h.a]\napp = app:{OLD}\nmatch_process = C:\\x\\artcraft.exe\n");
        let unusable = &members(&unusable)[0];
        assert!(!unusable.is_usable() && unusable.matcher.is_none());
        assert_eq!(member_shown(unusable, &moved(), true), Shown::AsStored, "a matcher that cannot be read");
    }

    #[test]
    fn opening_launches_the_stored_app_the_current_entry_or_nothing() {
        let member = stale();
        let listed = AppLookup::new(&[app("ArtCraft", OLD, Some(PROGRAM))]);
        let launch = |lookup: &AppLookup| member_launch(&member, &member_shown(&member, lookup, true));
        assert_eq!(launch(&listed), Some(TileTarget::App(OLD.to_owned())), "the stored name");
        assert_eq!(launch(&moved()), Some(TileTarget::App(NEW.to_owned())), "the current entry");
        assert_eq!(launch(&AppLookup::new(&[])), None, "nothing listed stands for it");
        let program = Shown::Program(PROGRAM.to_owned());
        assert_eq!(member_launch(&member, &program), None, "a program is never launched from a member");
    }

    #[test]
    fn two_stale_copies_are_numbered_and_a_given_name_wins() {
        let text = format!(
            "[hive.h]\n[hive_member.h.a]\norder = 1\napp = app:{OLD}\nmatch_process = artcraft.exe\n\
             [hive_member.h.b]\norder = 2\napp = app:{OLD}\nmatch_process = artcraft.exe\n\
             [hive_member.h.c]\norder = 3\nname = Mine\napp = app:{OLD}\nmatch_process = artcraft.exe\n"
        );
        let all = members(&text);
        let lookup = moved();
        let app_name = |member: &HiveMember| match member_shown(member, &lookup, true) {
            Shown::App(app) | Shown::Rematched(app) => Some(app.display_name.clone()),
            _ => None,
        };
        let numbered = |app: &str, number: usize| format!("{app} {number}");
        let words = LabelWords { app_name: &app_name, numbered: &numbered, generic: "A window" };
        let labels: Vec<String> = all.iter().map(|member| member_label(&all, member, &words)).collect();
        assert_eq!(labels, ["ArtCraft 1", "ArtCraft 2", "Mine"]);
    }

    #[test]
    fn a_member_with_an_app_id_is_re_matched_only_to_an_app_with_that_id() {
        let text = format!(
            "[hive.h]\n[hive_member.h.a]\napp = app:{OLD}\nmatch_aumid = Chrome._crx_web\nmatch_process = chrome.exe\n"
        );
        let pwa = &members(&text)[0];
        let chrome = |id: Option<&str>| {
            let host = InstalledApp { app_user_model_id: id.map(str::to_owned), ..app("Chrome", r"{A}\Chrome.lnk", Some(r"C:\Chrome\chrome.exe")) };
            AppLookup::new(&[host])
        };
        assert_eq!(member_shown(pwa, &chrome(Some("Chrome")), true), Shown::AsStored, "the host is another app");
        assert_eq!(member_shown(pwa, &chrome(None), true), Shown::AsStored, "the host has no ID");
        let same = chrome(Some("CHROME._CRX_Web"));
        assert!(matches!(member_shown(pwa, &same, true), Shown::Rematched(_)), "the same ID in another case");
        let plain = format!("[hive.h]\n[hive_member.h.a]\napp = app:{OLD}\nmatch_process = chrome.exe\n");
        let plain = &members(&plain)[0];
        assert!(matches!(member_shown(plain, &chrome(None), true), Shown::Rematched(_)), "no ID stored, none asked");
    }

    #[test]
    fn the_icon_a_person_chose_for_the_stored_app_is_kept() {
        let lookup = moved();
        let member = stale();
        let shown = member_shown(&member, &lookup, true);
        let stored = IconOf::App(OLD.to_owned());
        assert_eq!(shown_icon(stored.clone(), &shown, true), stored, "the chosen one");
        assert_eq!(shown_icon(stored, &shown, false), IconOf::App(NEW.to_owned()), "else the app's");
    }
}
