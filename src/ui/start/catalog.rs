//! What the query finds, as the lines Results draws: an answer card first when
//! the query is a question, then the matching apps (every tile Start holds),
//! then the matching actions. Matches rank by where the query falls in the
//! name: at its start, at the start of a word, then anywhere; within a rank the
//! list keeps its own order.

// -- Crate Imports --
use super::StartActionEntry;
use super::answers::{Answer, answer};
use super::apps::{AppList, StartApp};
use super::icons::{IconOf, tile_icon};
use super::tiles::{TileGlyph, tile_glyph};
use crate::config::{StartItem, StartLayout, StartTile, TileTarget};
use crate::ui::widget::QuickAction;

pub(super) const ANSWER_HEIGHT: f32 = 80.0;
pub(super) const HEADER_HEIGHT: f32 = 32.0;
pub(super) const ROW_HEIGHT: f32 = 44.0;
pub(super) const CONFIRM_ROW_HEIGHT: f32 = 76.0;

/// What activating an entry does.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum EntryRun {
    Open(TileTarget, String),
    /// A built-in action, with the confirm's question when it asks first.
    Quick(QuickAction, Option<String>),
}

/// One matching entry.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Entry {
    pub(super) title: String,
    pub(super) subtitle: String,
    pub(super) hint: &'static str,
    pub(super) glyph: TileGlyph,
    /// The matched run of the title, in bytes.
    pub(super) matched: (usize, usize),
    pub(super) run: EntryRun,
    pub(super) icon: Option<IconOf>,
    /// The installed app it is, for its menu: pin, its file's folder, elevated.
    pub(super) app: Option<Box<StartApp>>,
}

/// One line of Results.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum ResultLine {
    Answer(Answer),
    Header(&'static str),
    Entry(Entry),
}

impl ResultLine {
    pub(super) fn height(&self) -> f32 {
        match self {
            ResultLine::Answer(_) => ANSWER_HEIGHT,
            ResultLine::Header(_) => HEADER_HEIGHT,
            ResultLine::Entry(_) => ROW_HEIGHT,
        }
    }

    pub(super) fn is_selectable(&self) -> bool {
        !matches!(self, ResultLine::Header(_))
    }
}

/// The lines for `query`.
pub(super) fn find(
    query: &str,
    layout: &StartLayout,
    apps: &AppList,
    actions: &[StartActionEntry],
) -> Vec<ResultLine> {
    let mut lines = Vec::new();
    if let Some(found) = answer(query) {
        lines.push(ResultLine::Answer(found));
    }
    let needle: Vec<char> = query.trim().chars().flat_map(char::to_lowercase).collect();
    if needle.is_empty() {
        return lines;
    }
    let found_apps = rank(app_entries(layout, apps), &needle);
    if !found_apps.is_empty() {
        lines.push(ResultLine::Header("Apps"));
        lines.extend(found_apps.into_iter().map(ResultLine::Entry));
    }
    let action_entries = actions.iter().map(|action| Entry {
        title: action.label.clone(),
        subtitle: "Hexway action".to_owned(),
        hint: "Run",
        glyph: TileGlyph::Glyph(action_glyph(action.action)),
        matched: (0, 0),
        run: EntryRun::Quick(action.action, action.confirm.clone()),
        icon: None,
        app: None,
    });
    let found_actions = rank(action_entries.collect(), &needle);
    if !found_actions.is_empty() {
        lines.push(ResultLine::Header("Actions"));
        lines.extend(found_actions.into_iter().map(ResultLine::Entry));
    }
    lines
}

/// Every runnable tile, once, then every installed app no tile opens. A
/// pinned app comes first within its rank.
fn app_entries(layout: &StartLayout, apps: &AppList) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut add = |tile: &StartTile| {
        let Some(target) = &tile.target else {
            return;
        };
        let subtitle = match target {
            TileTarget::App(_) => "App".to_owned(),
            TileTarget::Path(path) => path.clone(),
            TileTarget::Url(url) => url.clone(),
            TileTarget::Launcher(_) => "Launcher in config.ini".to_owned(),
            TileTarget::Builtin(_) => "Hexway action".to_owned(),
            TileTarget::Command(_) | TileTarget::Routine(_) => return,
        };
        let duplicate = entries.iter().any(|entry| {
            entry.title == tile.label
                && entry.run == EntryRun::Open(target.clone(), tile.label.clone())
        });
        if !duplicate {
            entries.push(Entry {
                title: tile.label.clone(),
                subtitle,
                hint: "Open",
                glyph: tile_glyph(tile),
                matched: (0, 0),
                run: EntryRun::Open(target.clone(), tile.label.clone()),
                icon: tile_icon(tile),
                app: match target {
                    TileTarget::App(name) => apps
                        .apps
                        .iter()
                        .find(|app| app.parsing_name.eq_ignore_ascii_case(name))
                        .cloned()
                        .map(Box::new),
                    _ => None,
                },
            });
        }
    };
    for page in &layout.pages {
        for item in &page.items {
            match item {
                StartItem::Tile(tile) => add(tile),
                StartItem::Folder { tiles, .. } => tiles.iter().for_each(&mut add),
            }
        }
    }
    for app in &apps.apps {
        let target = app.target();
        let pinned = entries
            .iter()
            .any(|entry| matches!(&entry.run, EntryRun::Open(opened, _) if *opened == target));
        if !pinned {
            entries.push(Entry {
                title: app.name.clone(),
                subtitle: "App".to_owned(),
                hint: "Open",
                glyph: tile_glyph(&StartTile {
                    size: crate::config::TileSize::Medium,
                    label: app.name.clone(),
                    target: Some(target.clone()),
                    locked: false,
                    record: None,
                    label_from_app: false,
                    target_path: None,
                }),
                matched: (0, 0),
                run: EntryRun::Open(target.clone(), app.name.clone()),
                icon: Some(IconOf::App(app.parsing_name.clone())),
                app: Some(Box::new(app.clone())),
            });
        }
    }
    entries
}

/// The entries whose title holds `needle`, best first, each with its matched
/// run.
fn rank(entries: Vec<Entry>, needle: &[char]) -> Vec<Entry> {
    let mut ranked: Vec<(u8, Entry)> = entries
        .into_iter()
        .filter_map(|mut entry| {
            let (start, end, rank) = locate(&entry.title, needle)?;
            entry.matched = (start, end);
            Some((rank, entry))
        })
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, entry)| entry).collect()
}

/// Where `needle` (lower case) falls in `title`, ignoring case: the byte range
/// of the match and its rank (0 at the start, 1 at a word's start, 2 anywhere).
/// The title folds as the needle does, each character to its full lower case,
/// and a match begins and ends on whole title characters.
fn locate(title: &str, needle: &[char]) -> Option<(usize, usize, u8)> {
    let characters: Vec<(usize, char)> = title.char_indices().collect();
    // Each folded character, with the index of the title character it is from.
    let lower: Vec<(usize, char)> = characters
        .iter()
        .enumerate()
        .flat_map(|(index, (_, character))| {
            character.to_lowercase().map(move |folded| (index, folded))
        })
        .collect();
    let source_of = |position: usize| lower.get(position).map(|(index, _)| *index);
    let mut best: Option<(usize, usize, u8)> = None;
    for start in 0..lower.len() {
        let end = start + needle.len();
        if needle.is_empty() || end > lower.len() {
            break;
        }
        let first = lower[start].0;
        let last = lower[end - 1].0;
        let whole =
            (start == 0 || source_of(start - 1) != Some(first)) && source_of(end) != Some(last);
        if !whole
            || !lower[start..end]
                .iter()
                .map(|(_, folded)| *folded)
                .eq(needle.iter().copied())
        {
            continue;
        }
        let rank = if first == 0 {
            0
        } else if !characters[first - 1].1.is_alphanumeric() {
            1
        } else {
            2
        };
        if best.is_none_or(|(_, _, best_rank)| rank < best_rank) {
            best = Some((first, last, rank));
        }
    }
    let (first, last, rank) = best?;
    let byte_end = characters
        .get(last + 1)
        .map_or(title.len(), |(index, _)| *index);
    Some((characters[first].0, byte_end, rank))
}

/// The glyph a built-in action shows.
fn action_glyph(action: QuickAction) -> &'static crate::render::Glyph {
    use crate::ui::glyphs::glyph_set;
    match action {
        QuickAction::Lock => &glyph_set::LOCK,
        QuickAction::ShowDesktop => &glyph_set::DESKTOP,
        QuickAction::Snip => &glyph_set::SNIP,
        QuickAction::OpenSettings => &glyph_set::SETTINGS,
        QuickAction::SignOut => &glyph_set::SIGN_OUT,
        QuickAction::Restart => &glyph_set::RESTART,
        QuickAction::ShutDown => &glyph_set::POWER,
        QuickAction::OpenHexwayConfig => &glyph_set::PAGE,
        QuickAction::ApplyPreset(_) | QuickAction::SetBarForm(_) | QuickAction::SetBarStyle(_) => {
            &glyph_set::APPS
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::locate;

    fn found(title: &str, needle: &str) -> Option<(usize, usize, u8)> {
        let needle: Vec<char> = needle.chars().collect();
        locate(title, &needle)
    }

    #[test]
    fn a_match_ranks_by_where_it_falls() {
        assert_eq!(found("Terminal", "ter"), Some((0, 3, 0)));
        assert_eq!(found("Windows Terminal", "ter"), Some((8, 11, 1)));
        assert_eq!(found("Shutter", "ter"), Some((4, 7, 2)));
        assert_eq!(found("Files", "x"), None);
        assert_eq!(found("Caf\u{C9} Noir", "caf\u{E9}"), Some((0, 5, 0)));
    }

    #[test]
    fn a_title_folds_to_its_full_lower_case_as_the_needle_does() {
        // U+0130 folds to "i" and a combining dot, two characters.
        let needle: Vec<char> = "\u{130}stanbul"
            .chars()
            .flat_map(char::to_lowercase)
            .collect();
        assert_eq!(locate("\u{130}stanbul", &needle), Some((0, 9, 0)));
        assert_eq!(locate("Old \u{130}stanbul", &needle), Some((4, 13, 1)));
        // A match never ends inside one title character's fold.
        assert_eq!(found("\u{130}x", "i"), None);
    }
}
