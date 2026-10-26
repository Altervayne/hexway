//! The Quick Link menu in every language, the pseudo-locale included: each
//! row answers a key, no two rows shown together share one, a row standing
//! in for another keeps its key, and every label fits a menu row measured
//! with the real fonts. On a short screen the menu keeps to its room and
//! scrolls whole rows, the marked one always shown.

// -- Crate Imports --
use super::flyout::{FlyoutKind, WindowFlyout};
use super::flyout_events::{FlyoutKey, FlyoutPointer};
use super::flyout_fit::{LABEL_END, LABEL_INSET, MENU_WIDEST, OPENS_ROOM};
use super::menu_action::MenuAction;
use super::quick_link::{LINK_ROWS, LinkCondition, QuickLinkFacts, QuickLinkItem, QuickLinkScope, quick_link_rows};
use super::rows::{FlyoutRow, PADDING};
use crate::config::BarStyle;
use crate::locale::{Catalog, PSEUDO_TAG, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::copy::Access;
use crate::ui::start::PowerRows;

fn every_catalog() -> impl Iterator<Item = &'static Catalog> {
    offered_languages().chain([PSEUDO_TAG]).map(|tag| Catalog::bundled(tag).expect("bundled"))
}

/// The PC with every row shown, Windows Terminal installed or not.
fn facts(windows_terminal: bool) -> QuickLinkFacts {
    QuickLinkFacts {
        battery: true,
        windows_terminal,
        power: PowerRows { hibernate: true, ..PowerRows::default() },
        sign_out: None,
    }
}

/// The menu's own rows' labels and keys; the power list's way back is
/// Hexway's and answers none.
fn keys(rows: &[FlyoutRow]) -> Vec<(String, Option<Access>)> {
    rows.iter()
        .filter_map(|row| match row {
            FlyoutRow::Action { action: MenuAction::QuickLink(_), label, access, .. } => Some((label.clone(), *access)),
            _ => None,
        })
        .collect()
}

#[test]
fn every_row_answers_its_own_key_in_every_language() {
    for catalog in every_catalog() {
        let tag = catalog.tag();
        for (scope, terminal) in [QuickLinkScope::Top, QuickLinkScope::Power].into_iter().flat_map(|scope| [(scope, true), (scope, false)]) {
            let shown = keys(&quick_link_rows(scope, &facts(terminal), catalog));
            for (index, (label, access)) in shown.iter().enumerate() {
                let access = access.unwrap_or_else(|| panic!("{tag} {label:?}: no key"));
                if let Some(at) = access.at {
                    assert_eq!(label.chars().nth(at), Some(access.letter), "{tag} {label:?}: the underline is off its letter");
                }
                for (other, theirs) in &shown[index + 1..] {
                    let shared = theirs.is_some_and(|theirs| access.answers(theirs.letter));
                    assert!(!shared, "{tag}: {label:?} and {other:?} share a key");
                }
            }
        }
    }
}

/// The items a list shows for `facts`, in order.
fn items(scope: QuickLinkScope, facts: &QuickLinkFacts) -> Vec<QuickLinkItem> {
    quick_link_rows(scope, facts, Catalog::english())
        .iter()
        .filter_map(|row| match row {
            FlyoutRow::Action { action: MenuAction::QuickLink(item), .. } => Some(*item),
            _ => None,
        })
        .collect()
}

#[test]
fn mobility_center_shows_with_a_battery_and_hibernate_where_offered() {
    let every = facts(true);
    let top = items(QuickLinkScope::Top, &every);
    let power = items(QuickLinkScope::Power, &every);
    assert!(top.contains(&QuickLinkItem::MobilityCenter) && power.contains(&QuickLinkItem::Hibernate));
    let no_battery = QuickLinkFacts { battery: false, ..every };
    let top_without = items(QuickLinkScope::Top, &no_battery);
    assert_eq!(top_without, top.iter().copied().filter(|item| *item != QuickLinkItem::MobilityCenter).collect::<Vec<_>>());
    let no_hibernate = QuickLinkFacts { power: PowerRows { hibernate: false, ..every.power }, ..every };
    let power_without = items(QuickLinkScope::Power, &no_hibernate);
    assert_eq!(power_without, power.iter().copied().filter(|item| *item != QuickLinkItem::Hibernate).collect::<Vec<_>>());
    // A PC Hexway knows nothing of: neither, and Windows PowerShell's names.
    let plain = QuickLinkFacts::default();
    assert!(!items(QuickLinkScope::Top, &plain).contains(&QuickLinkItem::MobilityCenter));
    assert!(!items(QuickLinkScope::Power, &plain).contains(&QuickLinkItem::Hibernate));
    let labels: Vec<String> = keys(&quick_link_rows(QuickLinkScope::Top, &plain, Catalog::english())).into_iter().map(|(label, _)| label).collect();
    assert!(labels.iter().any(|label| label == "Windows PowerShell (Admin)"), "{labels:?}");
    assert!(!labels.iter().any(|label| label.starts_with("Terminal")), "{labels:?}");
}

#[test]
fn a_row_standing_in_for_another_keeps_its_key() {
    for catalog in every_catalog() {
        for stand_in in LINK_ROWS.iter().filter(|row| row.shown == LinkCondition::WithoutTerminal) {
            let primary = LINK_ROWS
                .iter()
                .find(|row| row.item == stand_in.item && row.shown == LinkCondition::WithTerminal)
                .expect("the row it stands in for");
            let (own, theirs) = (catalog.access_label(stand_in.label).access(), catalog.access_label(primary.label).access());
            let same = own.zip(theirs).is_some_and(|(own, theirs)| own.answers(theirs.letter));
            assert!(same, "{}: {:?} answers {own:?}, {:?} {theirs:?}", catalog.tag(), stand_in.item, primary.item);
        }
    }
}

#[test]
fn every_label_fits_a_menu_row_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    for catalog in every_catalog() {
        for row in LINK_ROWS {
            let label = catalog.access_label(row.label);
            let opens = if row.item == QuickLinkItem::ShutDownOrSignOut { OPENS_ROOM } else { 0.0 };
            let needs = context.measure_text(label.text(), TextStyle::Body).width;
            assert!(
                PADDING * 2.0 + LABEL_INSET + needs + LABEL_END + opens <= MENU_WIDEST,
                "{} {:?} needs {needs}",
                catalog.tag(),
                label.text()
            );
        }
    }
}

#[test]
fn a_short_screen_scrolls_whole_rows_and_keeps_the_marked_one_shown() {
    let rows = quick_link_rows(QuickLinkScope::Top, &facts(true), Catalog::english());
    let mut menu = WindowFlyout::new(FlyoutKind::QuickLink, rows, BarStyle::Premium, None, Catalog::english()).without_mark();
    assert_eq!(menu.panel_size().height, 610.0, "eighteen rows of 32, two lines between groups");
    menu.fit_room(Some(320.0));
    let look = menu.row_look();
    assert!(look.actions_scroll && look.most_shown == 9, "{look:?}");
    assert!(menu.panel_size().height <= 320.0, "{}", menu.panel_size().height);
    menu.on_pointer(FlyoutPointer::Wheel(-3));
    assert_eq!(menu.scroll, 3);
    menu.fit_room(Some(400.0));
    assert_eq!(menu.scroll, 0, "a new room with no row marked starts at the top");
    menu.fit_room(Some(320.0));
    for _ in 0..12 {
        menu.on_key(FlyoutKey::Down);
    }
    let marked = menu.selected.expect("an arrow marks a row");
    assert!(menu.scroll <= marked && marked < menu.scroll + look.most_shown, "{marked} past {}", menu.scroll);
    menu.fit_room(Some(1000.0));
    assert!(!menu.row_look().actions_scroll && menu.scroll == 0, "a tall screen shows every row");
}
