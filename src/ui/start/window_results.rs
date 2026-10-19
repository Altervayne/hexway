//! The Windows section of results: the open windows whose title or app holds
//! the query, in their order, each app's windows followed by a "New window"
//! row when the app can be launched again. Win+T's view lists every window
//! unfiltered, with the header, the first row selected.

// -- Crate Imports --
use super::catalog::{Entry, EntryRun, ResultLine, Searched};
use super::content::StartWindow;
use super::start_copy::{HEADER_WINDOWS, HINT_OPEN, HINT_SWITCH};
use super::tiles::TileGlyph;
use crate::locale::{Catalog, locate};
use crate::ui::copy::NEW_WINDOW;

/// Win+T's lines: the Windows section with every open window in it, nothing
/// else. An empty section names itself only when there is something under it.
pub(super) fn windows_lines(searched: &Searched<'_>) -> Vec<ResultLine> {
    let entries = all_window_entries(searched.windows, searched.catalog);
    if entries.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::with_capacity(entries.len() + 1);
    lines.push(ResultLine::Header(HEADER_WINDOWS));
    lines.extend(entries.into_iter().map(ResultLine::Entry));
    lines
}

/// The open windows whose title or app matches, in their order, each app's
/// windows followed by its "New window" row.
pub(super) fn window_entries(
    windows: &[StartWindow],
    needle: &[char],
    catalog: &Catalog,
) -> Vec<Entry> {
    let matches = |text: &str| locate(text, needle).is_some();
    let mut entries: Vec<Entry> = Vec::new();
    for (index, window) in windows.iter().enumerate() {
        if !(matches(&window.title) || matches(&window.app_name)) {
            continue;
        }
        entries.push(entry(window, catalog));
        let last_of_app = windows
            .get(index + 1)
            .is_none_or(|next| next.app != window.app);
        if last_of_app && window.launchable {
            entries.push(new_window_entry(window, catalog));
        }
    }
    entries
}

/// Every open window, unfiltered: Win+T's view of results.
pub(super) fn all_window_entries(windows: &[StartWindow], catalog: &Catalog) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for (index, window) in windows.iter().enumerate() {
        entries.push(entry(window, catalog));
        let last_of_app = windows
            .get(index + 1)
            .is_none_or(|next| next.app != window.app);
        if last_of_app && window.launchable {
            entries.push(new_window_entry(window, catalog));
        }
    }
    entries
}

fn entry(window: &StartWindow, _catalog: &Catalog) -> Entry {
    Entry {
        title: window.title.clone(),
        subtitle: window.app_name.clone(),
        hint: HINT_SWITCH,
        glyph: TileGlyph::Letter(window.initial),
        matched: (0, 0),
        run: EntryRun::SwitchTo(window.id),
        icon: window.icon.clone(),
        app: None,
        record: None,
        keywords: String::new(),
        off: false,
    }
}

fn new_window_entry(window: &StartWindow, catalog: &Catalog) -> Entry {
    Entry {
        title: catalog.text(NEW_WINDOW).to_owned(),
        subtitle: window.app_name.clone(),
        hint: HINT_OPEN,
        glyph: TileGlyph::Glyph(&crate::ui::glyphs::glyph_edit::PLUS),
        matched: (0, 0),
        run: EntryRun::NewWindow(window.app),
        icon: None,
        app: None,
        record: None,
        keywords: String::new(),
        off: false,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::window_entries;
    use crate::locale::Catalog;
    use crate::ui::start::catalog::EntryRun;
    use crate::ui::start::content::StartWindow;

    fn window(id: u64, title: &str, app: u64, app_name: &str) -> StartWindow {
        StartWindow {
            id,
            title: title.to_owned(),
            app_name: app_name.to_owned(),
            app,
            icon: None,
            initial: 'A',
            targets: Vec::new(),
            launchable: true,
            active: false,
            attention: false,
        }
    }

    #[test]
    fn matching_windows_list_by_app_each_ending_with_new_window() {
        let windows = [
            window(1, "notes.txt - Editor", 10, "Editor"),
            window(2, "todo.txt - Editor", 10, "Editor"),
            window(3, "Downloads", 20, "Files"),
        ];
        let needle: Vec<char> = "editor".chars().collect();
        let runs: Vec<EntryRun> = window_entries(&windows, &needle, Catalog::english())
            .into_iter()
            .map(|entry| entry.run)
            .collect();
        assert_eq!(
            runs,
            [
                EntryRun::SwitchTo(1),
                EntryRun::SwitchTo(2),
                EntryRun::NewWindow(10)
            ]
        );
        let needle: Vec<char> = "down".chars().collect();
        assert_eq!(
            window_entries(&windows, &needle, Catalog::english()).len(),
            2
        );
    }
}
