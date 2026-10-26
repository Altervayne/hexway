//! What a hive member is called wherever it shows: the name the person gave
//! it; else, when the hive holds its app more than once, the app's name
//! numbered among that app's unnamed members in member order ("Terminal 2"),
//! so taking one out renumbers the rest; else the app's name; else a word
//! for any window. Never the member's id.

// -- Crate Imports --
use crate::config::HiveMember;

/// The words a member's label is made of.
pub(in crate::app) struct LabelWords<'words> {
    /// The name of the app a member opens as, when the app list knows it.
    pub(in crate::app) app_name: &'words dyn Fn(&HiveMember) -> Option<String>,
    /// "{app} {number}".
    pub(in crate::app) numbered: &'words dyn Fn(&str, usize) -> String,
    /// The word for a member whose app has no name.
    pub(in crate::app) generic: &'words str,
}

/// The label of `member` among the hive's `members`, in member order.
pub(in crate::app) fn member_label(members: &[HiveMember], member: &HiveMember, words: &LabelWords<'_>) -> String {
    if let Some(name) = &member.name {
        return name.clone();
    }
    let Some(app) = (words.app_name)(member) else {
        return words.generic.to_owned();
    };
    let copies: Vec<&HiveMember> = members
        .iter()
        .filter(|other| other.name.is_none() && (words.app_name)(other).as_deref() == Some(app.as_str()))
        .collect();
    if copies.len() < 2 {
        return app;
    }
    let number = copies.iter().position(|other| other.id == member.id).map_or(1, |at| at + 1);
    (words.numbered)(&app, number)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LabelWords, member_label};
    use crate::config::{HiveMember, store_from_text};

    fn members(text: &str) -> Vec<HiveMember> {
        store_from_text(text).hives()[0].members.clone()
    }

    fn labels(members: &[HiveMember]) -> Vec<String> {
        let app_name = |member: &HiveMember| member.app.as_ref().map(|app| app.replace("Windows.", ""));
        let numbered = |app: &str, number: usize| format!("{app} {number}");
        let words = LabelWords { app_name: &app_name, numbered: &numbered, generic: "A window" };
        members.iter().map(|member| member_label(members, member, &words)).collect()
    }

    const HIVE: &str = "[hive.h]\n\
        [hive_member.h.a]\norder = 1\napp = app:Windows.Terminal\nmatch_process = wt.exe\n\
        [hive_member.h.b]\norder = 2\napp = app:Windows.Notes\nmatch_process = notes.exe\n\
        [hive_member.h.c]\norder = 3\napp = app:Windows.Terminal\nmatch_process = wt.exe\n\
        [hive_member.h.d]\norder = 4\nmatch_process = tool.exe\n";

    #[test]
    fn copies_of_one_app_number_in_member_order_and_one_alone_keeps_its_name() {
        assert_eq!(labels(&members(HIVE)), ["Terminal 1", "Notes", "Terminal 2", "A window"]);
        let mut one = members(HIVE);
        one.remove(0);
        assert_eq!(labels(&one), ["Notes", "Terminal", "A window"], "taking one out renumbers the rest");
    }

    #[test]
    fn a_given_name_shows_and_the_unnamed_copies_number_among_themselves() {
        let text = HIVE.replace("[hive_member.h.a]\norder = 1\n", "[hive_member.h.a]\norder = 1\nname = Builds\n");
        assert_eq!(labels(&members(&text)), ["Builds", "Notes", "Terminal", "A window"]);
        let named = members("[hive.h]\n[hive_member.h.x]\nname =   \nmatch_process = x.exe\n");
        assert_eq!(named[0].name, None, "spaces only is no name");
        assert!(!labels(&named)[0].contains('x'), "never the member's id");
    }
}
