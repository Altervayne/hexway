//! What Start is handed about the account, decided from what the settings
//! resolve to and what Windows was last read to say, as pure rules. The
//! person's own name and picture always win; one withheld shows no name and
//! the glyph, never the Windows account; the Windows name shows once it
//! arrives, the user name only after the lookup failed or ran out of time.
//! A later read that finds no name never replaces a name already read. A
//! session action Windows does not allow is off with its reason.

// -- Crate Imports --
use crate::config::{EffectiveAccount, Shown, normalize_alias};
use crate::platform::{PowerOffer, SessionPlace, SessionPolicies, SleepOffer};
use crate::ui::{AccountView, AvatarPicture, OffReason, PowerRows, SessionRows};

/// What is known of the Windows account picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum WindowsPicture {
    /// Not read yet: it is asked for, and the glyph holds its place.
    #[default]
    Unknown,
    /// The account has none, or a policy shows the default for everyone.
    None,
    /// It has one; the generation changes with it.
    Some(u32),
}

/// What Windows was last read to say about the account. Memory only.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct WindowsAccount {
    pub(in crate::app) name: Option<String>,
    /// The lookup failed or ran out of time: the user name shows meanwhile.
    pub(in crate::app) fallen_back: bool,
    pub(in crate::app) user_name: Option<String>,
    pub(in crate::app) picture: WindowsPicture,
    pub(in crate::app) policies: SessionPolicies,
    pub(in crate::app) place: SessionPlace,
    pub(in crate::app) power: PowerOffer,
}

/// The name a read leaves held: the one read, or the one held before.
pub(in crate::app) fn merged_name(held: Option<String>, read: Option<String>) -> Option<String> {
    read.or(held)
}

/// What is known of the picture after a read found `read` (a stamp, or none
/// for no picture), where `known` is what the last read found: a stamp that
/// changed moves the generation on, so the picture is asked for again.
pub(in crate::app) fn picture_after<Stamp: PartialEq>(
    known: Option<&Option<Stamp>>,
    read: &Option<Stamp>,
    generation: u32,
) -> (WindowsPicture, u32) {
    let generation = generation + u32::from(known.is_some_and(|known| known != read));
    let picture = match read {
        Some(_) => WindowsPicture::Some(generation),
        None => WindowsPicture::None,
    };
    (picture, generation)
}

/// Which halves of the Windows account a read must ask for: the name and
/// the picture the settings show from Windows, not yet known and not already
/// asked for. A change back to the Windows name or picture reads it then.
pub(in crate::app) fn halves_to_read(
    account: &EffectiveAccount,
    windows: &WindowsAccount,
    (name_asked, picture_asked): (bool, bool),
) -> (bool, bool) {
    let name = matches!(account.name, Shown::Windows) && windows.name.is_none() && !windows.fallen_back;
    let picture = matches!(account.picture, Shown::Windows) && windows.picture == WindowsPicture::Unknown;
    (name && !name_asked, picture && !picture_asked)
}

/// The account as Start shows it; `locked` says whether `config.ini` fixes
/// the name and the picture.
pub(in crate::app) fn account_view(
    account: &EffectiveAccount,
    windows: &WindowsAccount,
    (name_locked, picture_locked): (bool, bool),
) -> AccountView {
    let name = match &account.name {
        Shown::Own(alias) => Some(alias.clone()),
        Shown::Withheld => None,
        // The Windows name goes through the alias's normalization: one line,
        // no control or bidi override, at most 64 characters.
        Shown::Windows => windows
            .name
            .as_deref()
            .or_else(|| windows.user_name.as_deref().filter(|_| windows.fallen_back))
            .map(normalize_alias)
            .filter(|name| !name.is_empty()),
    };
    let picture = match &account.picture {
        Shown::Own(own) => AvatarPicture::Own(own.clone()),
        Shown::Withheld => AvatarPicture::Glyph,
        Shown::Windows => match windows.picture {
            WindowsPicture::None => AvatarPicture::Glyph,
            WindowsPicture::Unknown => AvatarPicture::Windows { generation: 0 },
            WindowsPicture::Some(generation) => AvatarPicture::Windows { generation },
        },
    };
    AccountView {
        name,
        picture,
        alias: match &account.name {
            Shown::Own(alias) => Some(alias.clone()),
            _ => None,
        },
        name_locked,
        picture_locked,
        sessions: session_rows(windows.policies, windows.place),
        power: power_rows(windows.power),
    }
}

/// The session actions off, and why.
pub(in crate::app) fn session_rows(policies: SessionPolicies, place: SessionPlace) -> SessionRows {
    let turned_off = |off: bool| off.then_some(OffReason::TurnedOff);
    SessionRows {
        switch_user: if policies.switch_user_hidden || place.safe_mode {
            Some(OffReason::TurnedOff)
        } else if place.remote {
            Some(OffReason::RemoteSession)
        } else {
            None
        },
        lock: turned_off(policies.lock_disabled),
        sign_out: turned_off(policies.sign_out_removed),
        control_panel: turned_off(policies.control_panel_hidden),
    }
}

/// Sleep, off with its reason where it cannot run, and Hibernate where
/// Windows offers it.
pub(in crate::app) fn power_rows(offer: PowerOffer) -> PowerRows {
    PowerRows {
        sleep: match offer.sleep {
            SleepOffer::Available => None,
            SleepOffer::TurnedOff => Some(OffReason::TurnedOff),
            SleepOffer::ModernStandby => Some(OffReason::PowerButtonSleeps),
            SleepOffer::Unsupported => Some(OffReason::CannotSleep),
        },
        hibernate: offer.hibernate,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{WindowsAccount, WindowsPicture, account_view, merged_name, power_rows, session_rows};
    use crate::config::{AccountPicture, EffectiveAccount, Shown, TileIcon};
    use crate::platform::{PowerOffer, SessionPlace, SessionPolicies, SleepOffer};
    use crate::ui::{AvatarPicture, OffReason};

    fn windows(name: Option<&str>, fallen_back: bool) -> WindowsAccount {
        WindowsAccount {
            name: name.map(str::to_owned),
            fallen_back,
            user_name: Some("user".to_owned()),
            picture: WindowsPicture::Some(2),
            ..WindowsAccount::default()
        }
    }

    #[test]
    fn the_alias_wins_then_the_windows_name_then_the_user_name_after_the_lookup() {
        let own = EffectiveAccount {
            name: Shown::Own("Night shift".to_owned()),
            picture: Shown::Windows,
            ..EffectiveAccount::default()
        };
        let view = account_view(&own, &windows(Some("Display Name"), false), (false, false));
        assert_eq!(view.name.as_deref(), Some("Night shift"));
        assert_eq!(view.alias.as_deref(), Some("Night shift"));
        let plain = EffectiveAccount::default();
        let waiting = account_view(&plain, &windows(None, false), (false, false));
        assert_eq!(waiting.name, None, "nothing shows while the lookup runs");
        assert_eq!(waiting.alias, None, "the Windows name is never the alias");
        let fallen = account_view(&plain, &windows(None, true), (false, false));
        assert_eq!(fallen.name.as_deref(), Some("user"));
        let arrived = account_view(&plain, &windows(Some("Display Name"), true), (false, false));
        assert_eq!(arrived.name.as_deref(), Some("Display Name"));
    }

    #[test]
    fn going_back_to_the_windows_name_reads_it_when_it_was_never_read() {
        use super::halves_to_read;
        let own = EffectiveAccount {
            name: Shown::Own("Corridor".to_owned()),
            picture: Shown::Own(AccountPicture {
                icon: TileIcon::Glyph("bolt".to_owned()),
                focus: (50, 50),
                zoom: 100,
            }),
            ..EffectiveAccount::default()
        };
        let never = WindowsAccount::default();
        assert_eq!(halves_to_read(&own, &never, (false, false)), (false, false), "the alias stands in");
        let back = EffectiveAccount::default();
        assert_eq!(halves_to_read(&back, &never, (false, false)), (true, true));
        assert_eq!(halves_to_read(&back, &never, (true, true)), (false, false), "already asked");
        let known = windows(Some("Display Name"), false);
        assert_eq!(halves_to_read(&back, &known, (false, false)), (false, false));
    }

    #[test]
    fn the_windows_name_shows_through_the_alias_normalization() {
        let raw = windows(Some(" \u{202E}Display\u{7}  Name\nsecond"), false);
        let view = account_view(&EffectiveAccount::default(), &raw, (false, false));
        assert_eq!(view.name.as_deref(), Some("Display Name"));
    }

    #[test]
    fn a_later_miss_never_replaces_a_name_read() {
        let held = Some("Display Name".to_owned());
        assert_eq!(merged_name(held.clone(), None), held);
        assert_eq!(merged_name(held, Some("New".to_owned())).as_deref(), Some("New"));
    }

    #[test]
    fn a_changed_stamp_asks_for_the_picture_again_and_a_same_one_does_not() {
        use super::picture_after;
        assert_eq!(picture_after(None, &Some(7), 0), (WindowsPicture::Some(0), 0), "the first read");
        assert_eq!(picture_after(Some(&Some(7)), &Some(7), 0), (WindowsPicture::Some(0), 0));
        assert_eq!(picture_after(Some(&Some(7)), &Some(8), 0), (WindowsPicture::Some(1), 1));
        assert_eq!(picture_after(Some(&Some(8)), &None, 1), (WindowsPicture::None, 2));
        assert_eq!(picture_after(Some(&None::<u8>), &Some(9), 2), (WindowsPicture::Some(3), 3));
    }

    #[test]
    fn a_withheld_account_shows_no_name_and_the_glyph_never_the_windows_one() {
        let withheld = EffectiveAccount {
            name: Shown::Withheld,
            picture: Shown::Withheld,
            ..EffectiveAccount::default()
        };
        let view = account_view(&withheld, &windows(Some("Display Name"), true), (false, false));
        assert_eq!((view.name, view.picture), (None, AvatarPicture::Glyph));
        let own = AccountPicture {
            icon: TileIcon::Glyph("bolt".to_owned()),
            focus: (50, 50),
            zoom: 100,
        };
        let pictured = EffectiveAccount {
            name: Shown::Windows,
            picture: Shown::Own(own.clone()),
            ..EffectiveAccount::default()
        };
        assert_eq!(account_view(&pictured, &windows(None, false), (false, false)).picture, AvatarPicture::Own(own));
        let none = WindowsAccount {
            picture: WindowsPicture::None,
            ..windows(None, false)
        };
        assert_eq!(account_view(&EffectiveAccount::default(), &none, (false, false)).picture, AvatarPicture::Glyph);
    }

    #[test]
    fn each_policy_turns_its_row_off_with_its_reason() {
        let open = session_rows(SessionPolicies::default(), SessionPlace::default());
        assert_eq!((open.switch_user, open.lock, open.sign_out), (None, None, None));
        let policies = SessionPolicies {
            switch_user_hidden: true,
            lock_disabled: true,
            sign_out_removed: true,
            control_panel_hidden: true,
        };
        let off = session_rows(policies, SessionPlace::default());
        assert_eq!(off.control_panel, Some(OffReason::TurnedOff));
        assert_eq!(open.control_panel, None);
        assert_eq!(off.switch_user, Some(OffReason::TurnedOff));
        assert_eq!(off.lock, Some(OffReason::TurnedOff));
        assert_eq!(off.sign_out, Some(OffReason::TurnedOff));
        let remote = SessionPlace {
            remote: true,
            safe_mode: false,
        };
        assert_eq!(session_rows(SessionPolicies::default(), remote).switch_user, Some(OffReason::RemoteSession));
        let safe = SessionPlace {
            remote: false,
            safe_mode: true,
        };
        assert_eq!(session_rows(SessionPolicies::default(), safe).switch_user, Some(OffReason::TurnedOff));
    }

    #[test]
    fn sleep_is_always_listed_and_hibernate_only_where_windows_offers_it() {
        let offered = power_rows(PowerOffer {
            sleep: SleepOffer::Available,
            hibernate: true,
        });
        assert_eq!((offered.sleep, offered.hibernate), (None, true));
        let cannot = power_rows(PowerOffer {
            sleep: SleepOffer::Unsupported,
            hibernate: false,
        });
        assert_eq!((cannot.sleep, cannot.hibernate), (Some(OffReason::CannotSleep), false));
        let standby = power_rows(PowerOffer {
            sleep: SleepOffer::ModernStandby,
            hibernate: false,
        });
        assert_eq!(standby.sleep, Some(OffReason::PowerButtonSleeps));
    }
}
