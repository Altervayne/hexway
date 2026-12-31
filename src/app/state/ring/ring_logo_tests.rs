//! The logo an item wears in the open ring, and what stands behind it and
//! behind the card's held drag in the application, read from its source: the
//! application itself is not built in a test.

// -- Crate Imports --
use super::resolve_tests::known;
use crate::app::windows::app_lookup::AppLookup;
use crate::config::{Module, ModuleSet, store_from_text};
use crate::ui::{ModuleLogo, QuickAction, action_logo};

/// The source of `name`'s body in `source`.
fn body<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("{name} is defined"));
    &source[start..start + source[start..].find("\n    }").expect("closed")]
}

#[test]
fn an_action_or_a_command_running_one_wears_its_module_s_logo() {
    let store = store_from_text(
        "[command.c]\nname = Grab\nkind = action\naction = snip_window\n[ring_item.a]\nslot = 1\ntarget = builtin:measure\n\
         [ring_item.b]\nslot = 2\ntarget = command.c\n[ring_item.d]\nslot = 3\ntarget = builtin:lock\n\
         [ring_item.e]\nslot = 4\ntarget = builtin:snip\n",
    );
    let lookup = AppLookup::default();
    let worn = |not_added| -> Vec<Option<ModuleLogo>> {
        let known = super::resolve::Known { not_added, ..known(&store, &lookup, &[]) };
        store.ring().picks().map(|(_, pick)| known.logo_of(pick.target.as_ref())).collect()
    };
    let logo = |action| action_logo(action, ModuleSet::NONE);
    let (snap, span) = (logo(QuickAction::SnipWindow), logo(QuickAction::Measure));
    assert!(snap.is_some() && span.is_some() && snap != span);
    assert_eq!(worn(ModuleSet::NONE), [span, snap, None, snap]);
    let without = ModuleSet::NONE.with(Module::Hexsnap);
    assert_eq!(worn(without), [span, snap, None, None], "its own actions keep the logo, with the reason");
}

#[test]
fn the_open_ring_shows_the_logo_and_a_held_drag_is_timed_by_the_window() {
    let content = include_str!("content.rs");
    assert!(body(content, "ring_items").contains("self.ring_pick_face("));
    assert!(body(content, "ring_pick_face").contains("self.ring_target_face("));
    assert!(body(content, "ring_target_face").contains("known.logo_of(target)"));
    assert!(include_str!("../settings_lifecycle.rs").contains("instance.view.picture_frame("));
    assert!(include_str!("../event_handler.rs").contains("self.on_picture_timer(window, timer)"));
    let timer = body(include_str!("../settings_surface.rs"), "on_picture_timer");
    let held = timer.find("instance.view.ring_hold_due(").expect("told");
    assert!(held < timer.find("window.invalidate_all();").expect("drawn"), "drawn after it opened");
}
