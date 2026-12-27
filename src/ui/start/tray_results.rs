//! The tray's icons among Start's results: each by its tooltip's first line,
//! as its app wrote it, under a header of their own after Hexway's actions,
//! with a line under each that says it is a tray icon. An app whose tooltip
//! copies the name of one of Hexway's commands so never stands above it or
//! passes for it.

// -- Crate Imports --
use super::catalog::{Entry, EntryRun, ResultLine};
use super::content::StartActionEntry;
use super::match_rank::rank;
use super::start_copy::{HEADER_TRAY, HINT_OPEN, KIND_TRAY_ICON};
use super::tiles::TileGlyph;
use crate::config::TileTarget;
use crate::locale::Catalog;
use crate::ui::glyphs::action_glyph;
use crate::ui::widget::QuickAction;

/// Whether `action` is one of the tray's icons.
pub(super) fn is_tray_icon(action: &StartActionEntry) -> bool {
    matches!(action.action, QuickAction::TrayIcon(_))
}

/// The lines for the tray's icons among `actions` that `needle` finds,
/// under their header; none when it finds none.
pub(super) fn tray_lines(
    actions: &[StartActionEntry],
    needle: &[char],
    recent: &[TileTarget],
    catalog: &Catalog,
) -> Vec<ResultLine> {
    let entries = actions.iter().filter(|action| is_tray_icon(action)).map(|action| Entry {
        title: action.label.clone(),
        subtitle: catalog.text(KIND_TRAY_ICON).to_owned(),
        hint: HINT_OPEN,
        glyph: TileGlyph::Glyph(action_glyph(action.action)),
        matched: (0, 0),
        run: EntryRun::Quick(action.action, None),
        icon: None,
        app: None,
        record: None,
        keywords: String::new(),
        off: false,
    });
    let found = rank(entries.collect(), needle, recent);
    if found.is_empty() {
        return Vec::new();
    }
    std::iter::once(ResultLine::Header(HEADER_TRAY)).chain(found.into_iter().map(ResultLine::Entry)).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::catalog::{EntryRun, ResultLine, find};
    use super::super::start_copy::{HEADER_ACTIONS, HEADER_TRAY};
    use super::super::start_tests::opened;
    use super::super::StartActionEntry;
    use crate::ui::widget::QuickAction;

    #[test]
    fn a_tray_icon_named_like_a_hexway_command_stands_below_it_and_says_what_it_is() {
        let mut start = opened(Vec::new());
        start.actions.push(StartActionEntry {
            label: "Lock".to_owned(),
            action: QuickAction::TrayIcon(9),
            confirm: None,
            keywords: String::new(),
            note: None,
        });
        let lines = find("lock", &start.searched());
        let at = |wanted: &dyn Fn(&ResultLine) -> bool| lines.iter().position(wanted).expect("listed");
        let hexway = at(&|line| matches!(line, ResultLine::Entry(entry) if entry.run == EntryRun::Quick(QuickAction::Lock, None)));
        let tray = at(&|line| matches!(line, ResultLine::Entry(entry) if entry.run == EntryRun::Quick(QuickAction::TrayIcon(9), None)));
        assert!(hexway < tray, "Hexway's own command first");
        assert!(at(&|line| *line == ResultLine::Header(HEADER_ACTIONS)) < at(&|line| *line == ResultLine::Header(HEADER_TRAY)));
        let ResultLine::Entry(icon) = &lines[tray] else {
            panic!("an entry");
        };
        assert_eq!(icon.subtitle, "Tray icon", "never passes for Hexway's action");
        let actions = lines.iter().filter(|line| matches!(line, ResultLine::Entry(entry) if entry.subtitle == "Hexway action")).count();
        assert_eq!(actions, 1, "the tray icon is not among Hexway's actions");
    }

    #[test]
    fn no_tray_icon_matches_no_tray_header() {
        let start = opened(Vec::new());
        let lines = find("lock", &start.searched());
        assert!(!lines.contains(&ResultLine::Header(HEADER_TRAY)));
    }
}
