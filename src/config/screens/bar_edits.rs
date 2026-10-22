//! Per-screen edits as store operations. A screen's first edit makes its
//! records: the screen record when the file has none for it (left out of the
//! step, since another record may come to name it), then a bar record holding
//! the screen, the edge the bar has now, and the edited key, so nothing is
//! written for a screen until the person changes it. Choosing Main takes
//! `main` off every other bar; choosing Custom copies the modules shown now,
//! in their order, into the zone lists; a module switch or move edits those
//! lists, keeping every token it cannot read. Forgetting a screen removes its bar
//! record, and the screen record too when nothing else names it.

// -- Crate Imports --
use super::bar_keys::{BarProfile, KEY_CENTER, KEY_EDGE, KEY_END, KEY_ENABLED, KEY_PROFILE, KEY_START};
use super::bar_lineup::BarLineup;
use super::bar_modules::{BarModule, BarZones, zone_text};
use super::bar_record::KEY_SCREEN;
use super::pop_out_keys::{
    BarVisibility, HiddenLook, IslandsReveal, KEY_ATTENTION_REVEAL, KEY_CORRIDOR_ON_LINE,
    KEY_HIDDEN_LOOK, KEY_HIDE_DELAY, KEY_ISLANDS_REVEAL, KEY_KEEP_STATUS_VISIBLE,
    KEY_REVEAL_DELAY, KEY_VISIBILITY,
};
use crate::config::LineKind;
use crate::config::classify_line;
use crate::config::docking::DockEdge;
use crate::config::hives::{SeenScreen, record_screens};
use crate::config::look::{BarForm, BarWidth, KEY_FORM, KEY_THICKNESS, KEY_WIDTH};
use crate::config::settings::{SettingsStore, StoreOperation};
use crate::config::start::{IdDrawer, IdSource};
use crate::config::values::edge_name;
use crate::config::windows::{BarAlignment, KEY_ALIGNMENT, KEY_WINDOW_SCOPE, WindowScope};

// #########
// # Edits #
// #########

/// One change to a screen's bar. `None` is "General": the key goes, so the
/// singleton applies again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BarEdit {
    Enabled(bool),
    Edge(DockEdge),
    Form(Option<BarForm>),
    /// In whole DIPs; the resolver clamps it.
    Thickness(Option<u32>),
    Width(Option<BarWidth>),
    WindowScope(Option<WindowScope>),
    Alignment(Option<BarAlignment>),
    Profile(BarProfile),
    /// A module switched on or off on a custom bar.
    Module(BarModule, bool),
    /// A module moved past the one beside it in its zone, toward the zone's
    /// end when `true`.
    MoveModule(BarModule, bool),
    Visibility(BarVisibility),
    /// `None` rests by edge.
    RevealDelay(Option<u32>),
    HideDelay(u32),
    HiddenLook(HiddenLook),
    CorridorOnLine(bool),
    AttentionReveal(bool),
    IslandsReveal(IslandsReveal),
    KeepStatusVisible(bool),
}

/// The screen an edit is for, as it stands now.
#[derive(Clone, Debug, PartialEq)]
pub struct BarTarget {
    /// The screen as a capture records it: its record, if the file has one,
    /// and its clues.
    pub screen: SeenScreen,
    /// The edge its bar has now, written when the bar record is made.
    pub edge: DockEdge,
    /// What its bar shows now, zone by zone, copied in order when it turns
    /// Custom.
    pub lineup: BarLineup,
}

/// Where new ids come from, and the ids no new record may take.
pub struct IdContext<'a> {
    pub source: &'a mut dyn IdSource,
    pub held_ids: &'a [String],
}

/// The operations that make `edit` on `target`'s bar.
pub fn bar_edit_operations(
    store: &SettingsStore,
    target: &BarTarget,
    edit: BarEdit,
    ids: IdContext<'_>,
) -> Vec<StoreOperation> {
    let mut drawer = IdDrawer::new(ids.source, store.start().span_names(), ids.held_ids);
    let mut operations = Vec::new();
    let existing = target
        .screen
        .record
        .as_ref()
        .and_then(|screen| store.bars().iter().find(|bar| bar.screen == *screen));
    let entries = bar_entries(edit, existing.and_then(|bar| bar.keys.zones.clone()), target);
    match existing {
        Some(bar) => {
            let section = format!("bar.{}", bar.id);
            for (key, value) in entries {
                operations.push(match value {
                    Some(value) => StoreOperation::SetKey {
                        section: section.clone(),
                        key: key.to_owned(),
                        value,
                    },
                    None => StoreOperation::RemoveKey {
                        section: section.clone(),
                        key: key.to_owned(),
                    },
                });
            }
        }
        None => {
            let screen = record_screens(
                std::slice::from_ref(&target.screen),
                &mut drawer,
                &mut operations,
            )
            .remove(0);
            let id = drawer.draw();
            let mut lines = vec![
                format!("[bar.{id}]"),
                format!("{KEY_SCREEN} = screen.{screen}"),
            ];
            if !entries.iter().any(|(key, _)| *key == KEY_EDGE) {
                lines.push(format!("{KEY_EDGE} = {}", edge_name(target.edge)));
            }
            lines.extend(
                entries
                    .into_iter()
                    .filter_map(|(key, value)| Some(format!("{key} = {}", value?))),
            );
            operations.push(StoreOperation::InsertRecord {
                section: format!("bar.{id}"),
                lines,
                after: None,
            });
        }
    }
    if edit == BarEdit::Profile(BarProfile::Main) {
        for other in store.bars().iter().filter(|bar| {
            bar.keys.profile == Some(BarProfile::Main)
                && Some(&bar.screen) != target.screen.record.as_ref()
        }) {
            operations.push(StoreOperation::RemoveKey {
                section: format!("bar.{}", other.id),
                key: KEY_PROFILE.to_owned(),
            });
        }
    }
    operations
}

/// The keys `edit` writes on a bar, each with its value or `None` to take it
/// out. `zones` are the bar's own lists, when it has them.
fn bar_entries(
    edit: BarEdit,
    zones: Option<BarZones>,
    target: &BarTarget,
) -> Vec<(&'static str, Option<String>)> {
    let zone_entries = |zones: &BarZones| {
        vec![
            (KEY_START, Some(zone_text(&zones.start))),
            (KEY_CENTER, Some(zone_text(&zones.center))),
            (KEY_END, Some(zone_text(&zones.end))),
        ]
    };
    match edit {
        // The default is on, so turning a bar back on takes the key out.
        BarEdit::Enabled(on) => vec![(KEY_ENABLED, (!on).then(|| "false".to_owned()))],
        BarEdit::Edge(edge) => vec![(KEY_EDGE, Some(edge_name(edge).to_owned()))],
        BarEdit::Form(form) => vec![(KEY_FORM, form.map(|form| form.token().to_owned()))],
        BarEdit::Thickness(thickness) => {
            vec![(KEY_THICKNESS, thickness.map(|value| value.to_string()))]
        }
        BarEdit::Width(width) => vec![(KEY_WIDTH, width.map(|width| width.token().to_owned()))],
        BarEdit::WindowScope(scope) => {
            vec![(KEY_WINDOW_SCOPE, scope.map(|scope| scope.token().to_owned()))]
        }
        BarEdit::Alignment(alignment) => vec![(KEY_ALIGNMENT, alignment.map(|alignment| alignment.token().to_owned()))],
        BarEdit::Profile(BarProfile::Custom) => {
            let zones = zones.unwrap_or_else(|| target.lineup.zones());
            let mut entries = vec![(KEY_PROFILE, Some(BarProfile::Custom.token().to_owned()))];
            entries.extend(zone_entries(&zones));
            entries
        }
        BarEdit::Profile(profile) => vec![(KEY_PROFILE, Some(profile.token().to_owned()))],
        BarEdit::Visibility(visibility) => {
            vec![(KEY_VISIBILITY, Some(visibility.token().to_owned()))]
        }
        BarEdit::RevealDelay(delay) => vec![(KEY_REVEAL_DELAY, delay.map(|value| value.to_string()))],
        BarEdit::HideDelay(delay) => vec![(KEY_HIDE_DELAY, Some(delay.to_string()))],
        BarEdit::HiddenLook(look) => vec![(KEY_HIDDEN_LOOK, Some(look.token().to_owned()))],
        BarEdit::CorridorOnLine(on) => vec![(KEY_CORRIDOR_ON_LINE, Some(on.to_string()))],
        BarEdit::AttentionReveal(on) => vec![(KEY_ATTENTION_REVEAL, Some(on.to_string()))],
        BarEdit::IslandsReveal(reveal) => {
            vec![(KEY_ISLANDS_REVEAL, Some(reveal.token().to_owned()))]
        }
        BarEdit::KeepStatusVisible(on) => vec![(KEY_KEEP_STATUS_VISIBLE, Some(on.to_string()))],
        BarEdit::Module(module, on) => {
            let zones = zones
                .unwrap_or_else(|| target.lineup.zones())
                .switched(module, on);
            let mut entries = vec![(KEY_PROFILE, Some(BarProfile::Custom.token().to_owned()))];
            entries.extend(zone_entries(&zones));
            entries
        }
        BarEdit::MoveModule(module, later) => {
            let zones = zones.unwrap_or_else(|| target.lineup.zones()).moved(module, later);
            let mut entries = vec![(KEY_PROFILE, Some(BarProfile::Custom.token().to_owned()))];
            entries.extend(zone_entries(&zones));
            entries
        }
    }
}

// ##########
// # Forget #
// ##########

/// The operations that forget the screen record `screen`: its bar record
/// goes, and so does the screen record unless another record names it. The
/// second value is whether the screen record stays because of that.
pub fn forget_screen(store: &SettingsStore, screen: &str) -> (Vec<StoreOperation>, bool) {
    let bar_sections: Vec<String> = store
        .bars()
        .iter()
        .filter(|bar| bar.screen == screen)
        .map(|bar| format!("bar.{}", bar.id))
        .collect();
    let mut operations: Vec<StoreOperation> = bar_sections
        .iter()
        .map(|section| StoreOperation::RemoveRecord {
            section: section.clone(),
        })
        .collect();
    let named = names_screen(store, screen, &bar_sections);
    if !named {
        operations.push(StoreOperation::RemoveRecord {
            section: format!("screen.{screen}"),
        });
    }
    (operations, named)
}

/// Whether any entry outside `except` and the screen record itself names
/// `screen.<id>`.
fn names_screen(store: &SettingsStore, screen: &str, except: &[String]) -> bool {
    let reference = format!("screen.{screen}");
    let mut section = String::new();
    for line in store.line_texts() {
        match classify_line(&line) {
            LineKind::Header(Ok(name)) => section = name.to_ascii_lowercase(),
            LineKind::Entry(Ok((_, value))) => {
                let skipped = section == reference || except.contains(&section);
                let names = value
                    .split(|character: char| character == ',' || character.is_whitespace())
                    .any(|token| token.eq_ignore_ascii_case(&reference));
                if names && !skipped {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarEdit, BarTarget, IdContext, bar_edit_operations, forget_screen};
    use crate::config::docking::DockEdge;
    use crate::config::hives::SeenScreen;
    use crate::config::screens::{
        BarLineup, BarModule, BarModules, BarProfile, ConnectedScreen, ZoneEntry, zone_text,
    };
    use crate::config::settings::SettingsStore;
    use crate::config::start::IdSource;
    use crate::config::store_from_text;

    struct Counting(u64);

    impl IdSource for Counting {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    const FILE: &str = "[screen.aa]\nedid_product = A0B4\n[bar.b1]\nscreen = screen.aa\n\
                        edge = left\nprofile = main\n";

    fn target(record: Option<&str>) -> BarTarget {
        BarTarget {
            screen: SeenScreen {
                record: record.map(str::to_owned),
                clues: ConnectedScreen {
                    product: Some("C0C4".to_owned()),
                    ..ConnectedScreen::default()
                },
                name: Some("Wide".to_owned()),
            },
            edge: DockEdge::Top,
            lineup: BarLineup::home(BarModules::of(&[BarModule::StartButton, BarModule::Clock])),
        }
    }

    fn applied(store: &SettingsStore, target: &BarTarget, edit: BarEdit) -> SettingsStore {
        let operations = bar_edit_operations(
            store,
            target,
            edit,
            IdContext {
                source: &mut Counting(0),
                held_ids: &[],
            },
        );
        store.with_operations(&operations).expect("it applies").0
    }

    #[test]
    fn a_first_edit_makes_the_screen_and_its_bar_with_the_edge_it_has_now() {
        let store = store_from_text(FILE);
        let edited = applied(&store, &target(None), BarEdit::Width(Some(crate::config::BarWidth::Wide)));
        assert_eq!(edited.screens().len(), 2);
        let bar = &edited.bars()[1];
        assert_eq!(bar.screen, edited.screens()[1].id);
        assert_eq!(bar.keys.edge, Some(DockEdge::Top));
        assert_eq!(bar.keys.width, Some(crate::config::BarWidth::Wide));
        assert_eq!(bar.keys.profile, None);
    }

    #[test]
    fn an_edit_on_a_recorded_bar_sets_or_takes_out_its_key() {
        let store = store_from_text(FILE);
        let edited = applied(&store, &target(Some("aa")), BarEdit::Enabled(false));
        assert_eq!(edited.bars()[0].keys.enabled, Some(false));
        let back = applied(&edited, &target(Some("aa")), BarEdit::Enabled(true));
        assert_eq!(back.bars()[0].keys.enabled, None);
        assert_eq!(back.line_texts(), store.line_texts());
    }

    #[test]
    fn choosing_main_takes_it_off_every_other_bar() {
        let store = store_from_text(FILE);
        let edited = applied(&store, &target(None), BarEdit::Profile(BarProfile::Main));
        assert_eq!(edited.bars()[0].keys.profile, None);
        assert_eq!(edited.bars()[1].keys.profile, Some(BarProfile::Main));
    }

    #[test]
    fn custom_copies_what_shows_and_a_switch_keeps_unread_tokens() {
        let store = store_from_text(
            "[screen.aa]\nedid_product = A0B4\n[bar.b1]\nscreen = screen.aa\nedge = left\n\
             profile = custom\nstart = start_button, zz_unread\nend = clock\n",
        );
        let edited = applied(
            &store,
            &target(Some("aa")),
            BarEdit::Module(BarModule::Windows, true),
        );
        let zones = edited.bars()[0].keys.zones.clone().expect("zones");
        assert_eq!(zone_text(&zones.start), "start_button, zz_unread, windows");
        let fresh = applied(
            &store_from_text(""),
            &target(None),
            BarEdit::Profile(BarProfile::Custom),
        );
        let zones = fresh.bars()[0].keys.zones.clone().expect("zones");
        assert_eq!(zones.start, [ZoneEntry::Module(BarModule::StartButton)]);
        assert_eq!(zone_text(&zones.end), "clock");
    }

    #[test]
    fn forgetting_keeps_a_screen_another_record_names() {
        let store = store_from_text(FILE);
        let (operations, kept) = forget_screen(&store, "aa");
        assert!(!kept);
        let forgotten = store.with_operations(&operations).expect("applies").0;
        assert!(forgotten.screens().is_empty() && forgotten.bars().is_empty());
        let named = store_from_text(&format!(
            "{FILE}[routine.r1]\nname = R\n[routine_step.r1.s1]\norder = 1\nscreen = screen.AA\n"
        ));
        let (operations, kept) = forget_screen(&named, "aa");
        assert!(kept);
        assert_eq!(operations.len(), 1);
    }
}
