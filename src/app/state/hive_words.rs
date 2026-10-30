//! What the chip says about hives and the bar's own history, as phrases worded
//! in the language active when the chip is drawn: a switch's end line and why
//! one stopped, a hive edit made, refused or undone, and a window the
//! arranger could not reach.

// -- Crate Imports --
use crate::app::hives::switch_plan::MemberSkip;
use crate::app::windows::request_follow::ArrangeAct;
use crate::config::ArrangementUnreadable;
use crate::locale::{PluralKey, TemplateKey, TextKey};
use crate::ui::copy::Phrase;

pub(super) const SUGGESTED_NAME: TextKey = TextKey::new("hive.suggested_name");
pub(super) const PUT_BACK_NAME: TextKey = TextKey::new("hive.line.put_back_name");
pub(super) const A_WINDOW: TextKey = TextKey::new("hive.line.a_window");
pub(super) const MEMBER_NUMBERED: TemplateKey<2> = TemplateKey::new("hive.member.numbered", ["app", "number"]);
pub(super) const BOUND: TemplateKey<3> = TemplateKey::new("hive.line.bound", ["window", "member", "hive"]);
pub(super) const NO_STEP: TemplateKey<2> = TemplateKey::new("hive.line.no_step", ["routine", "member"]);
pub(super) const THE_WINDOW: TextKey = TextKey::new("arranger.the_window");

pub(super) const NOTHING_TO_PUT_BACK: TextKey = TextKey::new("hive.line.nothing_to_put_back");
pub(super) const NO_WINDOWS_YET: TemplateKey<1> =
    TemplateKey::new("hive.line.no_windows_yet", ["hive"]);
pub(super) const ALL_CLOSED: PluralKey<1> = PluralKey::new("hive.line.all_closed", ["hive"]);
pub(super) const AWAY: PluralKey<0> = PluralKey::new("hive.line.away", []);
pub(super) const MINIMIZED: PluralKey<0> = PluralKey::new("hive.line.minimized", []);
pub(super) const SKIPPED_ADMINISTRATOR: TemplateKey<1> =
    TemplateKey::new("hive.line.skipped_administrator", ["window"]);
pub(super) const SKIPPED_NOT_RESPONDING: TemplateKey<1> =
    TemplateKey::new("hive.line.skipped_not_responding", ["window"]);
const SKIPPED_OTHER_DESKTOP: TemplateKey<1> =
    TemplateKey::new("hive.line.skipped_other_desktop", ["window"]);
const ENDED: TemplateKey<2> = TemplateKey::new("hive.line.ended", ["hive", "notes"]);
const STOPPED: TemplateKey<2> = TemplateKey::new("hive.line.stopped", ["hive", "why"]);
const NOTES: TemplateKey<2> = TemplateKey::new("common.notes", ["first", "next"]);

pub(super) const STOP_CHOSE: TemplateKey<1> = TemplateKey::new("hive.stop.chose", ["window"]);
pub(super) const STOP_SCREENS: TextKey = TextKey::new("hive.stop.screens_changed");
pub(super) const STOP_NOT_RESPONDING: TextKey = TextKey::new("hive.stop.not_responding");

pub(super) const HISTORY_NEW: TextKey = TextKey::new("hive.history.new");
pub(super) const HISTORY_ADD: TextKey = TextKey::new("hive.history.add");
pub(super) const HISTORY_REMOVE: TextKey = TextKey::new("hive.history.remove");
pub(super) const HISTORY_ARRANGEMENT: TextKey = TextKey::new("hive.history.save_arrangement");
pub(super) const HISTORY_EDIT: TextKey = TextKey::new("hive.history.edit");
pub(super) const HISTORY_DELETE: TextKey = TextKey::new("hive.history.delete");
pub(super) const HISTORY_RENAME_MEMBER: TextKey = TextKey::new("hive.history.rename_member");

pub(super) const CREATED: PluralKey<1> = PluralKey::new("hive.line.created", ["hive"]);
pub(super) const ADDED: TemplateKey<2> = TemplateKey::new("hive.line.added", ["window", "hive"]);
pub(super) const ADDED_MANY: PluralKey<1> = PluralKey::new("hive.line.added_many", ["hive"]);
pub(super) const NOT_ADDED: TemplateKey<1> = TemplateKey::new("hive.line.not_added", ["reason"]);
pub(super) const REMOVED: TemplateKey<2> =
    TemplateKey::new("hive.line.removed", ["window", "hive"]);
pub(super) const SAVED_ARRANGEMENT: TemplateKey<1> =
    TemplateKey::new("hive.line.saved_arrangement", ["hive"]);
pub(super) const NOT_SAVED: TemplateKey<1> = TemplateKey::new("hive.line.not_saved", ["reason"]);
pub(super) const SAVED: TemplateKey<1> = TemplateKey::new("hive.line.saved", ["hive"]);
pub(super) const DELETED: TemplateKey<1> = TemplateKey::new("hive.line.deleted", ["hive"]);
pub(super) const NOT_DELETED: TemplateKey<2> =
    TemplateKey::new("hive.line.not_deleted", ["hive", "routine"]);
pub(super) const NOT_CHANGED: TemplateKey<1> =
    TemplateKey::new("hive.line.not_changed", ["reason"]);
pub(super) const NOT_UNDONE: TextKey = TextKey::new("hive.line.not_undone");
pub(super) const UNDONE: TemplateKey<1> = TemplateKey::new("hive.line.undone", ["step"]);
pub(super) const UNDONE_KEPT: PluralKey<1> = PluralKey::new("hive.line.undone_kept", ["step"]);
const ARRANGEMENT_UNREADABLE: TemplateKey<2> =
    TemplateKey::new("hive.reason.arrangement_unreadable", ["hive", "line"]);

const REFUSED_MINIMIZE: TemplateKey<1> = TemplateKey::new("arranger.refused_minimize", ["window"]);
const REFUSED_CLOSE: TemplateKey<1> = TemplateKey::new("arranger.refused_close", ["window"]);
const REFUSED_RESTORE: TemplateKey<1> = TemplateKey::new("arranger.refused_restore", ["window"]);
const HUNG_MINIMIZE: TemplateKey<1> = TemplateKey::new("arranger.hung_minimize", ["window"]);
const HUNG_CLOSE: TemplateKey<1> = TemplateKey::new("arranger.hung_close", ["window"]);
pub(super) const NO_RESPONSE: TemplateKey<1> = TemplateKey::new("arranger.no_response", ["window"]);

/// A hive's name as a phrase: its own, or the one Hexway words for a hive
/// with none.
pub(super) fn hive_phrase(name: Option<&str>) -> Phrase {
    name.map_or_else(|| Phrase::new(SUGGESTED_NAME), Phrase::verbatim)
}

/// A member skipped, and why.
pub(super) fn skip_note(title: Phrase, skip: MemberSkip) -> Phrase {
    let key = match skip {
        MemberSkip::OtherDesktop => SKIPPED_OTHER_DESKTOP,
        MemberSkip::NotResponding => SKIPPED_NOT_RESPONDING,
    };
    Phrase::new(key).with_phrase("window", title)
}

/// A switch's end line: its name, then its notes one after another.
pub(super) fn ended_line(name: Phrase, notes: Vec<Phrase>) -> Phrase {
    let joined = notes.into_iter().reduce(|first, next| {
        Phrase::new(NOTES)
            .with_phrase("first", first)
            .with_phrase("next", next)
    });
    let notes = joined.unwrap_or_default();
    Phrase::new(ENDED)
        .with_phrase("hive", name)
        .with_phrase("notes", notes)
}

/// A switch that stopped, and why.
pub(super) fn stopped_line(name: Phrase, why: Phrase) -> Phrase {
    Phrase::new(STOPPED)
        .with_phrase("hive", name)
        .with_phrase("why", why)
}

/// Why a capture did not write a hive's arrangement.
pub(super) fn unreadable_reason(unreadable: &ArrangementUnreadable) -> Phrase {
    Phrase::new(ARRANGEMENT_UNREADABLE)
        .with_phrase("hive", hive_phrase(unreadable.hive.as_deref()))
        .with("line", unreadable.line.to_string())
}

/// A window that refuses Hexway, which the person can still reach itself.
pub(super) fn refused_line(window: Phrase, act: ArrangeAct) -> Phrase {
    let key = match act {
        ArrangeAct::Minimize => REFUSED_MINIMIZE,
        ArrangeAct::Close => REFUSED_CLOSE,
    };
    Phrase::new(key).with_phrase("window", window)
}

/// A window that refuses to come back from minimized, which Alt+Tab still
/// brings back.
pub(super) fn refused_restore_line(window: Phrase) -> Phrase {
    Phrase::new(REFUSED_RESTORE).with_phrase("window", window)
}

/// A window not responding, which acts once it recovers.
pub(super) fn hung_line(window: Phrase, act: ArrangeAct) -> Phrase {
    let key = match act {
        ArrangeAct::Minimize => HUNG_MINIMIZE,
        ArrangeAct::Close => HUNG_CLOSE,
    };
    Phrase::new(key).with_phrase("window", window)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{refused_line, refused_restore_line};
    use crate::app::windows::request_follow::ArrangeAct;
    use crate::locale::Catalog;
    use crate::ui::copy::Phrase;

    fn said(line: Phrase) -> String {
        line.render(Catalog::english())
    }

    #[test]
    fn each_blocked_action_says_how_to_get_past_it() {
        let name = || Phrase::verbatim("Steam");
        assert_eq!(
            said(refused_line(name(), ArrangeAct::Minimize)),
            "Steam runs as administrator: minimize it from its own window."
        );
        assert_eq!(
            said(refused_line(name(), ArrangeAct::Close)),
            "Steam runs as administrator: close it from its own window."
        );
        assert_eq!(
            said(refused_restore_line(name())),
            "Steam runs as administrator: bring it back with Alt+Tab."
        );
    }
}
