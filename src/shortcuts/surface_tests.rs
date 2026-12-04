//! The window keys' table: each is fixed, has keys, sits under its window's
//! prefix and shares none with another key of the same window, and the
//! converter's hint row runs in the table's order with Esc first and never
//! dropped.

// -- Crate Imports --
use super::{Binding, Combo, KeyRef, SURFACE_KEYS, Scope, Surface, key_by_id};

#[test]
fn a_surface_key_is_fixed_has_keys_and_no_two_in_one_window_share_one() {
    for (index, def) in SURFACE_KEYS.iter().enumerate() {
        let Scope::Surface(window) = def.scope else {
            panic!("{} is not surface-scoped", def.id);
        };
        assert_eq!(def.binding, Binding::Fixed, "{}", def.id);
        assert!(!def.keys.is_empty(), "{} answers no key", def.id);
        assert!(def.hint.is_none() || window == Surface::Converter, "{}: only the converter has a hint row", def.id);
        assert!(def.id.starts_with(match window {
            Surface::Start => "start.",
            Surface::Settings => "settings.",
            Surface::Editor => "editor.",
            Surface::Converter => "converter.",
            Surface::Video => "video.",
        }));
        for other in &SURFACE_KEYS[index + 1..] {
            if other.scope == def.scope {
                for combo in def.keys {
                    assert!(!other.keys.contains(combo), "{} and {} share {combo:?}", def.id, other.id);
                }
            }
        }
    }
}

#[test]
fn the_converters_hints_run_in_the_order_the_row_shows_them_and_escape_leads_and_is_never_dropped() {
    let hinted: Vec<(&str, u8)> = SURFACE_KEYS
        .iter()
        .filter(|def| def.scope == Scope::Surface(Surface::Converter))
        .filter_map(|def| def.hint.map(|hint| (def.id, hint.priority)))
        .collect();
    assert_eq!(
        hinted,
        [("converter.close", 0), ("converter.copy", 1), ("converter.swap", 2), ("converter.category", 3)],
        "Esc first at priority 0, then the rest in the order they are dropped from the last"
    );
    let close = key_by_id("converter.close").expect("an entry");
    assert_eq!(close.keys, [Combo::bare(KeyRef::Escape)]);
    for (def, hint) in SURFACE_KEYS.iter().filter_map(|def| def.hint.map(|hint| (def, hint))) {
        assert!(hint.modes.is_empty() && hint.stages.is_empty() && hint.kept.is_empty(), "{}", def.id);
    }
    assert!(key_by_id("converter.search").is_some_and(|def| def.hint.is_none()), "Ctrl+F is listed, not hinted");
}

#[test]
fn the_start_key_that_opens_the_converter_is_ctrl_enter_and_is_not_in_a_hint_row() {
    let open = key_by_id("start.open_converter").expect("an entry");
    assert_eq!(open.scope, Scope::Surface(Surface::Start));
    assert_eq!(open.keys, [Combo::with(super::Mods::CONTROL, KeyRef::Enter)]);
    assert!(open.hint.is_none());
}
