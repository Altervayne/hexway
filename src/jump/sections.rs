//! What an app's menu shows of its jump list, furthest from the button
//! first: the app's categories in its own order, Windows' Recent and
//! Frequent where the app placed them, then its tasks. Without the app's
//! file, Recent stands alone, as Windows shows it. Recent and Frequent show
//! five items each, as does a category of the app's own, the rest up to
//! Windows' ten kept for its "more" submenu; tasks show whole, but for one
//! named like Hexway's own "New window" while that row is in the menu. While
//! the person presents only the tasks show: the app's own categories are
//! recents by another name. An empty section never shows. A menu too tall
//! for its screen moves items into "more": Recent's first, then Frequent's
//! and the app's own categories', the tasks' last.

// -- Crate Imports --
use super::custom_destinations::KnownList;
use super::list::{CustomCategory, JumpItem, JumpList};

/// The items a list or category shows in the menu itself.
const INLINE: usize = 5;
/// The most items Windows shows of one list or category.
const WINDOWS_MOST: usize = 10;

/// What a section is headed by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heading {
    Recent,
    Frequent,
    Tasks,
    /// A category of the app's own, by its resolved name.
    Named(String),
}

impl Heading {
    /// Whether an item under it can be taken off Windows' list.
    pub fn removable(&self) -> bool {
        matches!(self, Heading::Recent | Heading::Frequent)
    }

    /// The order a menu too tall shrinks in, lowest first.
    fn shrink_order(&self) -> u8 {
        match self {
            Heading::Recent => 0,
            Heading::Frequent | Heading::Named(_) => 1,
            Heading::Tasks => 2,
        }
    }
}

/// One section of the menu: its heading, the items it shows, and the ones
/// its "more" submenu holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JumpSection {
    pub heading: Heading,
    pub items: Vec<JumpItem>,
    pub more: Vec<JumpItem>,
}

/// What decides the sections: whether the person presents, and the label
/// of Hexway's own "New window" while that row is in the menu.
#[derive(Clone, Copy, Debug)]
pub struct SectionRules<'rules> {
    pub presenting: bool,
    pub new_window: Option<&'rules str>,
}

/// What a jump list adds to a menu's height: an item or "more" row, a
/// heading, the app's header over them all, and the padding of the well
/// they sit in, the gap to the menu's own rows included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectionHeights {
    pub row: f32,
    pub heading: f32,
    pub header: f32,
    pub padding: f32,
}

/// The sections of `list` a menu shows, furthest from the button first.
pub fn jump_sections(list: &JumpList, rules: SectionRules<'_>) -> Vec<JumpSection> {
    let capped = |heading: Heading, items: &[JumpItem]| JumpSection {
        heading,
        items: items.iter().take(INLINE).cloned().collect(),
        more: items.iter().take(WINDOWS_MOST).skip(INLINE).cloned().collect(),
    };
    let known = |which: KnownList| match which {
        KnownList::Recent => capped(Heading::Recent, &list.recent),
        KnownList::Frequent => capped(Heading::Frequent, &list.frequent),
    };
    let mut sections = Vec::new();
    let mut tasks: Vec<JumpItem> = Vec::new();
    for category in &list.custom {
        match category {
            CustomCategory::Tasks(items) => tasks.extend(items.iter().cloned()),
            _ if rules.presenting => {}
            CustomCategory::Known(which) => sections.push(known(*which)),
            CustomCategory::Named { name, items } => sections.push(capped(Heading::Named(name.clone()), items)),
        }
    }
    if list.custom.is_empty() && !rules.presenting {
        sections.push(known(KnownList::Recent));
    }
    if let Some(new_window) = rules.new_window.map(|label| label.trim().to_lowercase()) {
        tasks.retain(|task| task.title.trim().to_lowercase() != new_window);
    }
    sections.push(JumpSection { heading: Heading::Tasks, items: tasks, more: Vec::new() });
    sections.retain(|section| !section.items.is_empty() || !section.more.is_empty());
    sections
}

/// How tall `sections` stand in their well under the app's header, each
/// heading, item and "more" row as `heights` says.
fn sections_height(sections: &[JumpSection], heights: SectionHeights) -> f32 {
    let sections: f32 = sections
        .iter()
        .map(|section| {
            let rows = section.items.len() + usize::from(!section.more.is_empty());
            heights.heading + rows as f32 * heights.row
        })
        .sum();
    heights.header + heights.padding + sections
}

/// Move items into "more", one at a time in the shrink order, until the
/// sections stand within `room` or nothing is left to move.
pub fn fit_sections(sections: &mut [JumpSection], heights: SectionHeights, room: f32) {
    while sections_height(sections, heights) > room {
        let next = sections
            .iter()
            .enumerate()
            .filter(|(_, section)| !section.items.is_empty())
            .map(|(index, section)| (section.heading.shrink_order(), index))
            .min();
        let Some((_, index)) = next else {
            return;
        };
        let section = &mut sections[index];
        if let Some(item) = section.items.pop() {
            section.more.insert(0, item);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Heading, JumpSection, SectionHeights, SectionRules, fit_sections, jump_sections, sections_height};
    use crate::jump::custom_destinations::KnownList;
    use crate::jump::list::{CustomCategory, JumpItem, JumpList, JumpTarget};

    const HEIGHTS: SectionHeights = SectionHeights { row: 32.0, heading: 28.0, header: 32.0, padding: 12.0 };

    fn items(prefix: &str, count: usize) -> Vec<JumpItem> {
        (0..count)
            .map(|index| JumpItem { title: format!("{prefix} {index}"), target: JumpTarget::Item(vec![index as u8]), icon: None })
            .collect()
    }

    fn rules(presenting: bool) -> SectionRules<'static> {
        SectionRules { presenting, new_window: Some("New window") }
    }

    fn headings(sections: &[JumpSection]) -> Vec<(Heading, usize, usize)> {
        sections.iter().map(|section| (section.heading.clone(), section.items.len(), section.more.len())).collect()
    }

    fn browser() -> JumpList {
        let custom = vec![
            CustomCategory::Tasks(vec![
                JumpItem { title: "  NEW WINDOW ".to_owned(), target: JumpTarget::Link(vec![1]), icon: None },
                JumpItem { title: "New InPrivate window".to_owned(), target: JumpTarget::Link(vec![2]), icon: None },
            ]),
            CustomCategory::Named { name: "Most visited".to_owned(), items: items("site", 12) },
            CustomCategory::Known(KnownList::Frequent),
            CustomCategory::Named { name: "Empty".to_owned(), items: Vec::new() },
        ];
        JumpList { recent: items("doc", 3), frequent: items("often", 2), custom }
    }

    #[test]
    fn recent_stands_alone_five_shown_and_the_rest_kept_for_more_up_to_ten() {
        let mut list = JumpList { recent: items("doc", 8), frequent: items("often", 4), custom: Vec::new() };
        assert_eq!(headings(&jump_sections(&list, rules(false))), [(Heading::Recent, 5, 3)], "no file: Recent only");
        list.recent = items("doc", 15);
        let sections = jump_sections(&list, rules(false));
        assert_eq!(headings(&sections), [(Heading::Recent, 5, 5)], "Windows shows ten at most");
        assert_eq!(sections[0].more[0].title, "doc 5", "more goes on where the menu stops");
        assert!(jump_sections(&list, rules(true)).is_empty(), "presenting");
        assert!(jump_sections(&JumpList::default(), rules(false)).is_empty(), "nothing to show");
    }

    #[test]
    fn the_app_s_categories_keep_its_order_with_its_tasks_last_and_only_tasks_while_presenting() {
        let list = browser();
        let shown = jump_sections(&list, rules(false));
        let named = Heading::Named("Most visited".to_owned());
        assert_eq!(headings(&shown), [(named, 5, 5), (Heading::Frequent, 2, 0), (Heading::Tasks, 1, 0)]);
        assert_eq!(shown[2].items[0].title, "New InPrivate window", "the app's own New window gives way to Hexway's");
        let presenting = jump_sections(&list, rules(true));
        assert_eq!(headings(&presenting), [(Heading::Tasks, 1, 0)], "presenting: the tasks alone");
        let without_ours = jump_sections(&list, SectionRules { presenting: false, new_window: None });
        assert_eq!(without_ours[2].items.len(), 2, "with no New window row of Hexway's, the app's stays");
        assert!(Heading::Recent.removable() && Heading::Frequent.removable());
        assert!(!Heading::Tasks.removable() && !Heading::Named("x".to_owned()).removable());
    }

    #[test]
    fn a_menu_too_tall_shrinks_recent_first_then_the_others_and_its_tasks_last() {
        let custom = vec![
            CustomCategory::Named { name: "Pages".to_owned(), items: items("page", 3) },
            CustomCategory::Known(KnownList::Recent),
            CustomCategory::Tasks(items("task", 2)),
        ];
        let list = JumpList { recent: items("doc", 4), frequent: Vec::new(), custom };
        let mut sections = jump_sections(&list, rules(false));
        assert_eq!(sections_height(&sections, HEIGHTS), 32.0 + 12.0 + 28.0 * 3.0 + 32.0 * 9.0, "the header and padding count");
        let room = |rows: usize| 32.0 + 12.0 + 28.0 * 3.0 + 32.0 * rows as f32;
        fit_sections(&mut sections, HEIGHTS, room(7));
        let named = Heading::Named("Pages".to_owned());
        assert_eq!(headings(&sections), [(named.clone(), 3, 0), (Heading::Recent, 1, 3), (Heading::Tasks, 2, 0)]);
        assert_eq!(sections[1].more[0].title, "doc 1", "the items moved keep their order");
        fit_sections(&mut sections, HEIGHTS, room(4));
        assert_eq!(headings(&sections), [(named.clone(), 0, 3), (Heading::Recent, 0, 4), (Heading::Tasks, 2, 0)]);
        fit_sections(&mut sections, HEIGHTS, room(3));
        assert_eq!(headings(&sections), [(named, 0, 3), (Heading::Recent, 0, 4), (Heading::Tasks, 0, 2)], "tasks last");
        fit_sections(&mut sections, HEIGHTS, 0.0);
        assert_eq!(sections[2].more.len(), 2, "nothing left to move");
    }
}
