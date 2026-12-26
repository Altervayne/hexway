//! A search result opened with the keyboard: whatever row it is, the focus
//! rests on the first control that row draws, so the next key acts on it.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::config::{BarStyle, ConfigFile, Edit, reload_config_file};
use crate::locale::Catalog;
use crate::render::theme::{Ground, Palette};
use crate::render::{LogicalRect, RenderDevice};
use crate::ui::settings::SettingsView;
use crate::ui::settings::geometry::SETTINGS_SIZE;
use crate::ui::settings::glass_harness::{LENS, chosen_view, drawn, view};
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::pages::Page;
use crate::ui::settings::row_rule::{revealer, row_shown};
use crate::ui::settings::rows::{RowId, home_of, page_rows};
use crate::ui::settings::search::{SearchHit, searched};
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::{model_on_screens, model_with};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

/// Every row a search can offer in `view`, on its home page.
fn offered(view: &SettingsView) -> Vec<SearchHit> {
    let screen = view.selected_screen();
    let mut hits: Vec<SearchHit> = Vec::new();
    for page in Page::ALL.into_iter().filter(|page| *page != Page::GetStarted) {
        for spec in page_rows(page) {
            let elsewhere = home_of(spec.id).is_some_and(|home| home != page);
            let row = revealer(&view.model, screen, spec.id).map_or(spec.id, |by| by.row);
            let known = hits.iter().any(|hit| hit.spec.id == spec.id);
            if !known && searched(spec.id) && !elsewhere && row_shown(&view.model, page, screen, row) {
                hits.push(SearchHit { spec: *spec, page, matched: None });
            }
        }
    }
    hits
}

/// The first control row `row` draws, past what only speaks of the row: its
/// info button, its lock's line, its links and its reset.
fn first_control(view: &SettingsView, row: RowId) -> Option<Target> {
    let bounds = view.layout.row(row)?.bounds;
    let by = view.regions().viewport.top - view.scroll;
    let aside = |target: Target| {
        matches!(target, Target::Info(_) | Target::LockOpen(_) | Target::Link(..) | Target::Reset(_) | Target::GoToScreens(_) | Target::Scrollbar)
    };
    let inside = |middle: f32| middle >= bounds.top + by && middle <= bounds.bottom + by;
    let viewport = view.regions().viewport;
    let stops = view.hits.iter().filter(|(at, target)| {
        inside((at.top + at.bottom) / 2.0) && at.left >= viewport.left && !aside(*target) && view.is_focus_stop(*target)
    });
    let across = |(a, _): &&(LogicalRect, Target), (b, _): &&(LogicalRect, Target)| a.top.total_cmp(&b.top).then(a.left.total_cmp(&b.left));
    stops.min_by(across).map(|(_, target)| *target)
}

#[test]
fn a_result_puts_the_focus_on_the_first_control_of_its_row() {
    let device = RenderDevice::new().expect("a render device");
    let with = |keys: &str| {
        let config: ConfigFile = reload_config_file(Some(keys.as_bytes())).expect("the file reads");
        SettingsView::new(model_with(&config), BarStyle::Premium, Catalog::english())
    };
    let lens = "[look]\nstyle = glass\nmaterial = lens\n";
    let views: [(&str, &dyn Fn() -> SettingsView); 6] = [
        ("as installed", &|| with("")),
        ("two screens", &|| SettingsView::new(model_on_screens(&ConfigFile::default(), 2), BarStyle::Premium, Catalog::english())),
        ("lens", &|| view(lens)),
        ("a lens colour of its own", &|| view(&format!("{lens}lens_colour = #123456\n"))),
        ("colours of its own", &|| chosen_view("[colors]\naccent = #3080C0\nlight_surfaces = fog\n", Ground::Light)),
        ("values between the choices", &|| view("[look]\nform = dock\nthickness = 51\n")),
    ];
    let mut astray = Vec::new();
    for (name, make) in views {
        for hit in offered(&make()) {
            let mut view = make();
            view.set_size(SETTINGS_SIZE);
            let row = revealer(&view.model, view.selected_screen(), hit.spec.id).map_or(hit.spec.id, |by| by.row);
            view.search_hits = vec![hit.clone()];
            view.activate(Target::Result(0), Instant::now());
            drawn(&device, &mut view, (SETTINGS_SIZE, 100), &Palette::CORRIDOR);
            let first = first_control(&view, row);
            if first.is_some() && (view.focus != first || !view.focus_visible) {
                astray.push(format!("{name}: {:?} lands on {:?}, not on {first:?}", hit.spec.id, view.focus));
            }
        }
    }
    assert!(astray.is_empty(), "{} astray:\n{}", astray.len(), astray.join("\n"));
}

#[test]
fn right_after_the_lens_colour_is_found_moves_its_colour() {
    let device = RenderDevice::new().expect("a render device");
    let mut lens = view("[look]\nstyle = glass\nmaterial = lens\n");
    lens.set_size(SETTINGS_SIZE);
    lens.search_hits = offered(&lens).into_iter().filter(|hit| hit.spec.id == LENS).collect();
    lens.activate(Target::Result(0), Instant::now());
    drawn(&device, &mut lens, (SETTINGS_SIZE, 100), &Palette::CORRIDOR);
    let right = StartKeyEvent::Pressed { key: StartKey::Right, modifiers: StartModifiers::default(), repeat: false };
    let moved = lens.on_key(right, Instant::now()).action;
    assert!(matches!(&moved, SettingsAction::Commit { edits, .. } if matches!(edits[..], [Edit::LensColour(_)])), "{moved:?}");
}
