//! Which tray icons belong to the program a pin launches. A single-instance
//! app that runs in the tray with no window brings its window forward only
//! when its process may take the foreground, and nothing else gives it that
//! when a pin opens it: the icon's owner is granted at the click. An icon is
//! the pin's when its program is the pin's, or the pin's program in another
//! version folder, or the stub of a Squirrel install the icon runs from.

// -- Crate Imports --
use super::identity::normalized_path;
use super::squirrel::squirrel_stub;
use crate::config::versions_apart;
use crate::platform::expand_environment_variables;
use crate::tray::{ProcessStamp, same_program};

/// A tray icon as the grant sees it: its owner window, that window's process
/// and the program the icon's app named, a known folder resolved.
pub(in crate::app) type IconOwner<'a> = (u32, ProcessStamp, Option<&'a str>);

/// Whether the icon's `program` is the one at `pin`.
fn runs_pin(pin: &str, program: &str) -> bool {
    let pin = expand_environment_variables(pin);
    same_program(&pin, program, &|_| None)
        || versions_apart(&pin, program)
        || squirrel_stub(program).is_some_and(|stub| normalized_path(&stub) == normalized_path(&pin))
}

/// The owners to grant the foreground for a launch of the program at `pin`:
/// each icon that runs it, one per process.
pub(in crate::app) fn grant_targets(pin: &str, icons: &[IconOwner]) -> Vec<(u32, ProcessStamp)> {
    let mut found: Vec<(u32, ProcessStamp)> = Vec::new();
    for (owner, process, program) in icons {
        let ours = program.is_some_and(|program| runs_pin(pin, program));
        if ours && !found.iter().any(|(_, held)| held.id == process.id) {
            found.push((*owner, *process));
        }
    }
    found
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::grant_targets;
    use crate::tray::ProcessStamp;

    const PIN: &str = r"C:\Users\a\AppData\Local\Discord\app-1.0.9266\Discord.exe";

    fn stamp(id: u32) -> ProcessStamp {
        ProcessStamp { id, started: 1 }
    }

    fn granted(pin: &str, icons: &[(u32, u32, Option<&str>)]) -> Vec<u32> {
        let icons: Vec<_> = icons.iter().map(|(owner, id, program)| (*owner, stamp(*id), *program)).collect();
        grant_targets(pin, &icons).into_iter().map(|(_, process)| process.id).collect()
    }

    #[test]
    fn the_same_program_and_its_other_version_folder_are_granted() {
        let exact = Some(PIN);
        let newer = Some(r"c:/users/a/appdata/local/discord/app-1.0.9267/DISCORD.exe");
        assert_eq!(granted(PIN, &[(1, 10, exact), (2, 11, newer)]), vec![10, 11]);
    }

    #[test]
    fn another_program_or_an_icon_with_none_is_never_granted() {
        let icons = [
            (1, 10, Some(r"C:\Users\a\AppData\Local\Slack\app-1.0.9266\slack.exe")),
            (2, 11, Some(r"C:\Users\a\AppData\Local\Discord\app-1.0.9266\Update.exe")),
            (3, 12, Some(r"D:\Other\Discord.exe")),
            (4, 13, None),
        ];
        assert!(granted(PIN, &icons).is_empty());
    }

    #[test]
    fn a_known_folder_the_system_cannot_name_falls_back_to_the_file_name() {
        let icons = [(1, 10, Some(r"{F1B32785-6FBA-4FCF-9D55-7B8E7F157091}\Discord\app-1.0.9266\Discord.exe"))];
        assert_eq!(granted(PIN, &icons), vec![10]);
    }

    #[test]
    fn a_stub_pin_is_granted_the_icon_of_the_versioned_program() {
        let stub = r"C:\Users\a\AppData\Local\Discord\Discord.exe";
        assert_eq!(granted(stub, &[(1, 10, Some(PIN)), (2, 11, Some(r"C:\Users\a\AppData\Local\Slack\app-1\slack.exe"))]), vec![10]);
    }

    #[test]
    fn one_process_with_several_icons_is_granted_once() {
        assert_eq!(granted(PIN, &[(1, 10, Some(PIN)), (2, 10, Some(PIN))]), vec![10]);
    }
}
