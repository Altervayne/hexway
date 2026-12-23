//! Which program this process is, for every Win32 name a program owns: its
//! host window's title, the marks the host carries, the message a second
//! launch posts, and its `Run` value. Two programs built on this library
//! share the window class, so the host title alone tells their hosts apart,
//! and one program never takes another's host for its own. The identity is
//! set once, before the host exists; a process that sets none (the setup
//! program, the uninstaller) is Hexway, whose names never change, so an
//! installed Hexway and this build still find each other.

// -- Std Imports --
use std::sync::OnceLock;

// ##############
// # Identities #
// ##############

/// The names one program owns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgramIdentity {
    /// The product token: `Hexway`, `Hexpick`, `Hexsnap`.
    pub product: &'static str,
    /// The title of the never-shown host window, which launches search for.
    pub host_title: &'static str,
    /// The property a host carries once its program has finished starting.
    pub started_mark: &'static str,
    /// The property a host carries while its program is busy with something
    /// a quit would end.
    pub busy_mark: &'static str,
    /// The registered message a second launch posts to the program that
    /// stays.
    pub second_launch_message: &'static str,
    /// The name of its value under the current user's `Run` key.
    pub run_value_name: &'static str,
}

/// Hexway. Every name here is one an installed Hexway already uses.
pub const HEXWAY: ProgramIdentity = ProgramIdentity {
    product: "Hexway",
    host_title: "Hexway Host",
    started_mark: "Hexway.Started",
    busy_mark: "Hexway.Busy",
    second_launch_message: "Hexway.ShowSettings",
    run_value_name: "Hexway",
};

/// Hexpick, the colour picker.
pub const HEXPICK: ProgramIdentity = ProgramIdentity {
    product: "Hexpick",
    host_title: "Hexpick Host",
    started_mark: "Hexpick.Started",
    busy_mark: "Hexpick.Busy",
    second_launch_message: "Hexpick.Show",
    run_value_name: "Hexpick",
};

/// Hexsnap, the screenshot tool.
pub const HEXSNAP: ProgramIdentity = ProgramIdentity {
    product: "Hexsnap",
    host_title: "Hexsnap Host",
    started_mark: "Hexsnap.Started",
    busy_mark: "Hexsnap.Busy",
    second_launch_message: "Hexsnap.Show",
    run_value_name: "Hexsnap",
};

/// Hexspan, the screen ruler.
pub const HEXSPAN: ProgramIdentity = ProgramIdentity {
    product: "Hexspan",
    host_title: "Hexspan Host",
    started_mark: "Hexspan.Started",
    busy_mark: "Hexspan.Busy",
    second_launch_message: "Hexspan.Show",
    run_value_name: "Hexspan",
};

/// Hexboard, the clipboard history. Its names are reserved: no program of its
/// own exists, so it is not in `PROGRAMS`.
#[cfg_attr(not(test), expect(dead_code, reason = "no Hexboard program exists"))]
pub const HEXBOARD: ProgramIdentity = ProgramIdentity {
    product: "Hexboard",
    host_title: "Hexboard Host",
    started_mark: "Hexboard.Started",
    busy_mark: "Hexboard.Busy",
    second_launch_message: "Hexboard.Show",
    run_value_name: "Hexboard",
};

/// Hexway's guardian, `hexway.exe --guardian`: the small process that puts
/// the Windows taskbar back when the Hexway it watches ends while holding
/// it. A setup finds its host as it finds every program's. It never starts
/// at sign-in, so its `Run` value name is never written.
pub const GUARDIAN: ProgramIdentity = ProgramIdentity {
    product: "Hexway Guardian",
    host_title: "Hexway Guardian Host",
    started_mark: "Hexway.Guardian.Started",
    busy_mark: "Hexway.Guardian.Busy",
    second_launch_message: "Hexway.Guardian.Show",
    run_value_name: "Hexway Guardian",
};

/// Every program built on this library, Hexway first.
pub(super) const PROGRAMS: [ProgramIdentity; 5] = [HEXWAY, HEXPICK, HEXSNAP, HEXSPAN, GUARDIAN];

// ######################
// # This process's own #
// ######################

static PROGRAM_IDENTITY: OnceLock<ProgramIdentity> = OnceLock::new();

/// Make `identity` this process's, before its host exists. The first call
/// wins, and so does the first read: once a name has been used, the
/// identity never changes, so nothing cached under it goes stale. Setting
/// another identity after that is a bug.
pub fn set_program_identity(identity: ProgramIdentity) {
    let kept = *PROGRAM_IDENTITY.get_or_init(|| identity);
    debug_assert_eq!(kept, identity, "a process has one identity");
}

/// This process's identity: Hexway unless another was set first.
pub(super) fn program_identity() -> ProgramIdentity {
    *PROGRAM_IDENTITY.get_or_init(|| HEXWAY)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GUARDIAN, HEXBOARD, HEXPICK, HEXSNAP, HEXSPAN, HEXWAY, PROGRAMS, ProgramIdentity, program_identity, set_program_identity};
    use crate::platform::run_at_sign_in::{SIGN_IN_APPROVED, SIGN_IN_RUN};
    use crate::platform::window_class::{HEXWAY_WINDOW_CLASS, HEXWAY_WINDOW_CLASS_NAME};
    use windows::core::{HSTRING, w};

    fn names(identity: &ProgramIdentity) -> [&'static str; 5] {
        [
            identity.host_title,
            identity.started_mark,
            identity.busy_mark,
            identity.second_launch_message,
            identity.run_value_name,
        ]
    }

    #[test]
    fn hexway_keeps_every_name_an_installed_hexway_uses_byte_for_byte() {
        assert_eq!(HEXWAY.product, "Hexway");
        assert_eq!(
            names(&HEXWAY),
            ["Hexway Host", "Hexway.Started", "Hexway.Busy", "Hexway.ShowSettings", "Hexway"]
        );
        // The wide forms the window calls receive, against the literals they
        // were written as before the identity existed.
        let wide = |text: &str| HSTRING::from(text).to_vec();
        // SAFETY: each `w!` literal is a static, null-terminated string.
        unsafe {
            assert_eq!(wide(HEXWAY.host_title), w!("Hexway Host").as_wide());
            assert_eq!(wide(HEXWAY.started_mark), w!("Hexway.Started").as_wide());
            assert_eq!(wide(HEXWAY.busy_mark), w!("Hexway.Busy").as_wide());
            assert_eq!(wide(HEXWAY.second_launch_message), w!("Hexway.ShowSettings").as_wide());
            assert_eq!(HEXWAY_WINDOW_CLASS_NAME.as_wide(), w!("HexwayBarWindow").as_wide());
        }
        assert_eq!(HEXWAY_WINDOW_CLASS, "HexwayBarWindow");
        assert_eq!(SIGN_IN_RUN.value_name, "Hexway");
        assert_eq!(SIGN_IN_APPROVED.value_name, "Hexway");
    }

    #[test]
    fn hexpick_shares_no_name_with_hexway() {
        assert_ne!(HEXPICK.product, HEXWAY.product);
        for (own, other) in names(&HEXPICK).into_iter().zip(names(&HEXWAY)) {
            assert!(!own.eq_ignore_ascii_case(other), "{own}");
        }
        for name in names(&HEXPICK) {
            assert!(name.starts_with("Hexpick"), "{name}");
        }
    }

    #[test]
    fn no_two_programs_share_a_name_and_hexspan_has_its_own() {
        assert_eq!(
            names(&HEXSPAN),
            ["Hexspan Host", "Hexspan.Started", "Hexspan.Busy", "Hexspan.Show", "Hexspan"]
        );
        for (index, first) in PROGRAMS.iter().enumerate() {
            for second in &PROGRAMS[index + 1..] {
                assert_ne!(first.product, second.product);
                for own in names(first) {
                    assert!(names(second).iter().all(|theirs| !own.eq_ignore_ascii_case(theirs)), "{own}");
                }
            }
        }
    }

    #[test]
    fn hexboard_s_reserved_names_match_no_program_s() {
        for program in &PROGRAMS {
            assert_ne!(HEXBOARD.product, program.product);
            for own in names(&HEXBOARD) {
                assert!(own.starts_with("Hexboard"), "{own}");
                assert!(names(program).iter().all(|theirs| !own.eq_ignore_ascii_case(theirs)), "{own}");
            }
        }
    }

    #[test]
    fn hexsnap_shares_no_name_with_hexway_or_hexpick() {
        assert_eq!(
            names(&HEXSNAP),
            ["Hexsnap Host", "Hexsnap.Started", "Hexsnap.Busy", "Hexsnap.Show", "Hexsnap"]
        );
        for other in [&HEXWAY, &HEXPICK] {
            assert_ne!(HEXSNAP.product, other.product);
            for (own, theirs) in names(&HEXSNAP).into_iter().zip(names(other)) {
                assert!(!own.eq_ignore_ascii_case(theirs), "{own}");
            }
            for own in names(&HEXSNAP) {
                for theirs in names(other) {
                    assert!(!own.eq_ignore_ascii_case(theirs), "{own} against {theirs}");
                }
            }
        }
        for name in names(&HEXSNAP) {
            assert!(name.starts_with("Hexsnap"), "{name}");
        }
    }

    #[test]
    fn the_guardian_has_a_host_of_its_own_that_no_launch_of_hexway_takes_for_hexway_s() {
        assert_eq!(GUARDIAN.host_title, "Hexway Guardian Host");
        assert!(PROGRAMS.contains(&GUARDIAN), "a setup sees and waits for it");
        for (own, theirs) in names(&GUARDIAN).into_iter().zip(names(&HEXWAY)) {
            assert!(!own.eq_ignore_ascii_case(theirs), "{own}");
        }
    }

    #[test]
    fn a_process_that_sets_no_identity_is_hexway() {
        assert_eq!(program_identity(), HEXWAY);
    }

    #[test]
    #[should_panic(expected = "a process has one identity")]
    fn setting_a_second_identity_is_refused_and_the_first_stays() {
        // The test process is Hexway throughout: setting it again is allowed,
        // and the refused Hexpick never replaces it.
        set_program_identity(HEXWAY);
        set_program_identity(HEXWAY);
        assert_eq!(program_identity(), HEXWAY);
        set_program_identity(HEXPICK);
    }
}
