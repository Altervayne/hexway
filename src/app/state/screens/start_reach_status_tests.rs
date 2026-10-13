//! The status net in the weighing: while Hexway replaces the Windows taskbar,
//! a change that takes the tray, quick settings, the clock or the bell off
//! the last bar the pointer can reach that shows them all is refused, and
//! the same change applies when Hexway runs beside the Windows taskbar, or
//! when another bar still shows them all.

// -- Crate Imports --
use super::start_reach::Verdict;
use super::start_reach_tests::World;
use crate::config::{BarEdit, BarModule, BarProfile, store_from_text};

#[test]
fn taking_a_status_module_off_the_last_bar_with_them_all_is_refused_while_hexway_replaces_the_taskbar() {
    let store = store_from_text("");
    for module in [BarModule::Tray, BarModule::QuickSettings, BarModule::Clock, BarModule::Bell] {
        let mut world = World::new(true);
        let operations = world.edit(&store, 0, BarEdit::Module(module, false));
        assert_eq!(world.model().verdict(&store, &operations, None), Verdict::Apply, "beside the taskbar: {module:?}");
        world.status_net = true;
        assert_eq!(world.model().verdict(&store, &operations, None), Verdict::RefuseStatus, "{module:?}");
    }
}

#[test]
fn another_bar_with_every_status_module_lets_the_change_apply() {
    let store = store_from_text(
        "[screen.aa]\ndevice_path = path0\n[screen.bb]\ndevice_path = path1\n\
         [bar.b1]\nscreen = screen.aa\nprofile = main\n\
         [bar.b2]\nscreen = screen.bb\nprofile = main\n",
    );
    let mut world = World::new(true);
    world.status_net = true;
    let operations = world.edit(&store, 0, BarEdit::Module(BarModule::Tray, false));
    assert_eq!(world.model().verdict(&store, &operations, None), Verdict::Apply);
    let both = world.edit(&store, 1, BarEdit::Profile(BarProfile::Minimal));
    let after = super::start_reach_tests::applied(&store, &operations);
    assert_eq!(world.model().verdict(&after, &both, None), Verdict::RefuseStatus, "then the other bar is the last");
}

#[test]
fn a_bar_that_never_showed_them_all_is_not_held_to_it() {
    let store = store_from_text("[screen.aa]\ndevice_path = path0\n[bar.b1]\nscreen = screen.aa\nprofile = secondary\n");
    let mut world = World::new(true);
    world.status_net = true;
    assert!(!world.model().status_shown(&store));
    let operations = world.edit(&store, 0, BarEdit::Module(BarModule::Bell, false));
    assert_eq!(world.model().verdict(&store, &operations, None), Verdict::Apply);
}
