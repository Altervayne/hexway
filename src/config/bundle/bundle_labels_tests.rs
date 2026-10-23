//! A setup file's groups and labels: sizes read and held inside their
//! class's bounds before they are written, a label's text through the
//! label's normalization, a label anywhere but on a page left out, every
//! layout class taken out when the file's pages replace the person's, and an
//! app already in one of the person's groups never pinned twice.

use super::ImportMode;
use super::bundle_hostile_tests::{applied, import_with, written};
use crate::config::start::{Footprint, StartItem, resolve_start_layout};
use crate::config::store_from_text;

const HEAD: &str = "[export]\nschema = 1\nparts = look, bar, start, commands, keyboard\n";

#[test]
fn hostile_sizes_are_held_inside_their_bounds_and_written_as_their_class_spells_them() {
    let store = store_from_text("");
    let text = format!(
        "{HEAD}[page.q]\norder = 1\n\
         [folder.huge]\nparent = page.q\norder = 1\nsize = 99999x99999\n\
         [folder.none]\nparent = page.q\norder = 2\nsize = 0x0\n\
         [folder.odd]\nparent = page.q\norder = 3\nsize = 3x2x1\n\
         [folder.token]\nparent = page.q\norder = 4\nsize = 4X2\n\
         [label.minus]\nparent = page.q\norder = 5\nsize = -1x2\ntext = Minus\n\
         [label.wide]\nparent = page.q\norder = 6\nsize = 30x1\ntext = Wide\n"
    );
    let plan = import_with(&store, &text, &[], ImportMode::AddPages);
    let lines = written(&plan);
    for kept in ["size = 12x12", "size = 1x1", "size = wide", "size = 12x1"] {
        assert!(lines.contains(kept), "{kept} in {lines}");
    }
    for gone in ["99999", "0x0", "3x2x1", "-1x2", "30x1"] {
        assert!(!lines.contains(gone), "{gone} left in {lines}");
    }
    let layout = resolve_start_layout(applied(&store, &plan).start(), &[]);
    let shown: Vec<Footprint> = layout.pages.iter().flat_map(|page| &page.items).map(StartItem::footprint).collect();
    assert!(shown.iter().all(|footprint| footprint.columns <= 12 && footprint.rows <= 12), "{shown:?}");
}

#[test]
fn a_label_s_text_loses_its_controls_and_a_label_off_a_page_stays_out() {
    let store = store_from_text("");
    let text = format!(
        "{HEAD}[page.q]\norder = 1\n[folder.g]\nparent = page.q\norder = 1\n\
         [label.head]\nparent = page.q\norder = 2\ntext = \tWork\u{B}and play\u{1F}\n\
         [label.blank]\nparent = page.q\norder = 3\ntext = \u{7}\n\
         [label.in_group]\nparent = folder.g\ntext = Never\n"
    );
    let plan = import_with(&store, &text, &[], ImportMode::AddPages);
    let lines = written(&plan);
    assert!(lines.contains("text = Work and play"), "{lines}");
    assert!(!lines.contains("Never"), "{lines}");
    let layout = resolve_start_layout(applied(&store, &plan).start(), &[]);
    let texts: Vec<String> = layout
        .pages
        .iter()
        .flat_map(|page| &page.items)
        .filter_map(|item| match item {
            StartItem::Label(label) => Some(label.text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["Work and play", ""], "a blank text is a divider");
}

#[test]
fn replacing_the_pages_takes_out_every_layout_class() {
    let store = store_from_text(
        "[page.p]\norder = 1\n[folder.f]\nparent = page.p\norder = 1\n\
         [label.l]\nparent = page.p\norder = 2\ntext = Mine\n\
         [tile.t]\nparent = folder.f\norder = 1\ntarget = app:Mine!App\n",
    );
    let text = format!("{HEAD}[page.q]\norder = 1\n");
    let plan = import_with(&store, &text, &[], ImportMode::ReplacePages);
    let after = applied(&store, &plan);
    for record in ["[page.p]", "[folder.f]", "[label.l]", "[tile.t]"] {
        assert!(!after.line_texts().iter().any(|line| line == record), "{record} still there");
    }
}

#[test]
fn an_app_already_in_one_of_the_person_s_groups_is_not_pinned_twice() {
    let store = store_from_text(
        "[page.p]\norder = 1\n[folder.f]\nparent = page.p\norder = 1\n\
         [tile.t]\nparent = folder.f\norder = 1\ntarget = app:Mail!App\n",
    );
    let text = format!(
        "{HEAD}[page.q]\norder = 1\n[tile.again]\nparent = page.q\norder = 1\ntarget = app:Mail!App\n"
    );
    let plan = import_with(&store, &text, &[], ImportMode::AddPages);
    assert_eq!(plan.tiles, 0, "{}", written(&plan));
}
