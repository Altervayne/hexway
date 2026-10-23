//! A setup file's tab panels: exported with the layout, imported under the
//! pages the import wrote with every parent remapped, a panel anywhere but on
//! a page or a tab anywhere but in a panel left out with what sits in it, a
//! cell checked against its own tab's grid, a tab's name through the tabs'
//! normalization, every layout class taken out when the file's pages replace
//! the person's, and an app already in one of the person's tabs never pinned
//! twice.

use super::bundle_hostile_tests::{applied, import_with, written};
use super::{BundlePart, ImportMode, LeftOut, export_bundle};
use crate::config::start::{StartItem, resolve_start_layout};
use crate::config::store_from_text;

const HEAD: &str = "[export]\nschema = 1\nparts = look, bar, start, commands, keyboard\n";

#[test]
fn a_panel_and_its_tabs_travel_with_the_layout() {
    let store = store_from_text(
        "[page.p]\norder = 1\n[container.c]\nparent = page.p\norder = 1\ncol = 0\nrow = 0\nsize = 6x4\n\
         [tab.t]\nparent = container.c\norder = 1\nname = Proton\n\
         [tile.m]\nparent = tab.t\norder = 1\ncol = 0\nrow = 0\nsize = medium\ntarget = app:Mail!App\n",
    );
    let plan = export_bundle(&store, &BundlePart::DEFAULT, &[], None, "2026-10-10T00:00:00Z");
    for line in ["[container.c]", "[tab.t]", "name = Proton", "parent = tab.t"] {
        assert!(plan.text.contains(line), "{line} in {}", plan.text);
    }
}

#[test]
fn an_import_remaps_every_parent_and_leaves_out_what_sits_where_a_panel_does_not_allow() {
    let store = store_from_text("");
    let text = format!(
        "{HEAD}[page.q]\norder = 1\n\
         [container.c]\nparent = page.q\norder = 1\ncol = 0\nrow = 0\nsize = 99x99\n\
         [tab.t]\nparent = container.c\norder = 1\nname = \tWeb\u{B}& Storage\n\
         [tile.in_tab]\nparent = tab.t\norder = 1\ncol = 10\nrow = 5\nsize = medium\ntarget = app:Edge!App\n\
         [folder.g]\nparent = tab.t\norder = 2\nsize = medium\n\
         [label.l]\nparent = tab.t\norder = 3\ntext = Below\n\
         [container.nested]\nparent = tab.t\n\
         [tab.loose]\nparent = page.q\n\
         [tile.on_panel]\nparent = container.c\ntarget = app:Loose!App\n\
         [tile.in_loose]\nparent = tab.loose\ntarget = app:Lost!App\n"
    );
    let plan = import_with(&store, &text, &[], ImportMode::AddPages);
    let lines = written(&plan);
    assert!(lines.contains("size = 12x12"), "{lines}");
    assert!(lines.contains("name = Web & Storage"), "{lines}");
    assert!(!lines.contains("Loose") && !lines.contains("Lost"), "{lines}");
    let unresolved: usize = plan
        .left_out
        .iter()
        .map(|left| match left {
            LeftOut::Unresolved(count) => *count,
            _ => 0,
        })
        .sum();
    assert_eq!(unresolved, 4, "the nested panel, the loose tab and the two tiles: {:?}", plan.left_out);
    let layout = resolve_start_layout(applied(&store, &plan).start(), &[]);
    let panel = layout
        .pages
        .iter()
        .flat_map(|page| &page.items)
        .find_map(|item| match item {
            StartItem::Panel(panel) => Some(panel),
            _ => None,
        })
        .expect("the panel arrived");
    assert_eq!(panel.tabs.len(), 1);
    assert_eq!(panel.tabs[0].items.len(), 3, "the tile, the group and the label");
    let cell = panel.tabs[0].cells[0];
    assert_eq!((cell.column, cell.row), (10, 5), "a cell its tab's grid holds keeps it");
}

#[test]
fn a_cell_off_its_tab_s_grid_is_left_out_and_the_item_takes_a_free_one() {
    let store = store_from_text("");
    let text = format!(
        "{HEAD}[page.q]\norder = 1\n[container.c]\nparent = page.q\norder = 1\nsize = 4x3\n\
         [tab.t]\nparent = container.c\norder = 1\n\
         [tile.far]\nparent = tab.t\norder = 1\ncol = 10\nrow = 6\nsize = medium\ntarget = app:Far!App\n"
    );
    let plan = import_with(&store, &text, &[], ImportMode::AddPages);
    let lines = written(&plan);
    assert!(!lines.contains("\"col = 10\""), "{lines}");
    let layout = resolve_start_layout(applied(&store, &plan).start(), &[]);
    let panel = layout
        .pages
        .iter()
        .flat_map(|page| &page.items)
        .find_map(|item| match item {
            StartItem::Panel(panel) => Some(panel),
            _ => None,
        })
        .expect("the panel arrived");
    let cell = panel.tabs[0].cells[0];
    assert_eq!((cell.column, cell.row), (0, 0), "the tab's first free cell");
}

#[test]
fn replacing_the_pages_takes_out_panels_and_tabs_and_an_app_in_a_tab_is_not_pinned_twice() {
    let store = store_from_text(
        "[page.p]\norder = 1\n[container.c]\nparent = page.p\norder = 1\n\
         [tab.t]\nparent = container.c\norder = 1\n\
         [tile.m]\nparent = tab.t\norder = 1\ntarget = app:Mail!App\n",
    );
    let again = format!("{HEAD}[page.q]\norder = 1\n[tile.again]\nparent = page.q\norder = 1\ntarget = app:Mail!App\n");
    let plan = import_with(&store, &again, &[], ImportMode::AddPages);
    assert_eq!(plan.tiles, 0, "{}", written(&plan));
    let plan = import_with(&store, &format!("{HEAD}[page.q]\norder = 1\n"), &[], ImportMode::ReplacePages);
    let after = applied(&store, &plan);
    for record in ["[container.c]", "[tab.t]", "[tile.m]"] {
        assert!(!after.line_texts().iter().any(|line| line == record), "{record} still there");
    }
}
