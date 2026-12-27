//! Every state of the update's surfaces as pictures: the card and the line,
//! dark, light and on glass, in both styles and both languages, the window
//! with the notes and About's rows. Drawn off screen and written as PNGs into
//! the folder `HEXWAY_PICTURES` names, by hand; no window is made.

// -- Std Imports --
use std::path::PathBuf;
use std::time::Instant;

// -- Crate Imports --
use super::sample_tests::{AT, every_card, notice, offered, version};
use super::{
    AboutUpdates, CheckFailure, UpdateAct, UpdateCard, UpdateEvent, UpdateLine, UpdateState, Updated, card_face, details_face,
    details_size, line_words, update_line_size,
};
use crate::config::{BarStyle, UpdateNotice};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LayerKey, LayerPainter, LayerScene, LogicalSize, RenderContext, RenderDevice};
use crate::ui::bar::{png, wallpaper};
use crate::ui::glass_frame_tests::{Frame, every_glass, sheet};
use crate::ui::settings::{Page, SettingsPainter, SettingsView, UpdatesFacts, sample_settings};
use crate::ui::update::UPDATE_CARD_SIZE;

/// A drawing closure as a painter.
struct Drawn<F>(F);

impl<F: FnMut(&mut RenderContext<'_>) -> Result<(), RenderError>> LayerPainter for Drawn<F> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        (self.0)(context)
    }

    fn scene(&mut self) -> LayerScene {
        LayerScene { layers: Vec::new() }
    }

    fn paint_layer(&mut self, _key: LayerKey, _context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}

/// Dark, light, and what stands beside glass on each ground.
fn looks() -> Vec<(String, Palette)> {
    let mut all = vec![("dark".to_owned(), Palette::CORRIDOR), ("light".to_owned(), Palette::CORRIDOR_LIGHT)];
    let glass = every_glass().into_iter().filter(|(name, _)| name.starts_with("frosted") || name.starts_with("cobalt"));
    all.extend(glass.map(|(name, panel)| (format!("glass-{name}"), panel.opaque)));
    all
}

const STYLES: [(&str, BarStyle); 2] = [("premium", BarStyle::Premium), ("console", BarStyle::Console)];

struct Album {
    folder: PathBuf,
}

impl Album {
    fn write(&self, name: &str, rows: &[Vec<Frame>]) {
        let (mut all, mut wide, mut high) = (Vec::new(), 0, 0);
        for row in rows {
            let (pixels, width, height) = sheet(row, wallpaper);
            assert!(wide == 0 || wide == width, "{name}: rows of one width");
            all.extend(pixels);
            (wide, high) = (width, high + height);
        }
        std::fs::write(self.folder.join(format!("{name}.png")), png(&all, wide, high)).expect("written");
    }
}

fn settings(device: &RenderDevice, view: &mut SettingsView, palette: &Palette, size: LogicalSize) -> Frame {
    view.set_size(size);
    let mut painter = SettingsPainter { view, palette };
    // The second frame has the layout the first one settled.
    Frame::of(device, &mut painter, size, 144);
    Frame::of(device, &mut painter, size, 144)
}

#[test]
#[ignore = "writes pictures"]
fn the_updates_surfaces_as_pictures() {
    let album = Album { folder: PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder")) };
    let device = RenderDevice::new().expect("a render device");
    for (look, palette) in looks() {
        for (named, style) in STYLES {
            for tag in ["en", "fr"] {
                let catalog = Catalog::bundled(tag).expect("bundled");
                cards(&album, &device, (&look, palette), (named, style), catalog);
                details(&album, &device, (&look, palette), (named, style), catalog);
                about(&album, &device, (&look, palette), (named, style), catalog);
            }
            lines(&album, &device, (&look, palette), (named, style));
        }
    }
}

fn cards(album: &Album, device: &RenderDevice, (look, palette): (&str, Palette), (named, style): (&str, BarStyle), catalog: &Catalog) {
    let state = offered();
    let frames: Vec<Frame> = every_card()
        .into_iter()
        .map(|(_, shown)| {
            let face = card_face(&state, shown, catalog).expect("a face");
            let mut card = UpdateCard::default();
            let mut painter = Drawn(|context: &mut RenderContext<'_>| card.draw(context, (&palette, style), &face));
            Frame::of(device, &mut painter, UPDATE_CARD_SIZE, 144)
        })
        .collect();
    let mut frames = frames.into_iter();
    let mut rows = Vec::new();
    loop {
        let row: Vec<Frame> = frames.by_ref().take(4).collect();
        match row.len() {
            4 => rows.push(row),
            _ => break assert!(row.is_empty(), "the sheet is full"),
        }
    }
    album.write(&format!("card-{look}-{named}-{}", catalog.tag()), &rows);
}

fn lines(album: &Album, device: &RenderDevice, (look, palette): (&str, Palette), (named, style): (&str, BarStyle)) {
    let row = ["en", "fr"].map(|tag| {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let words = line_words(version("1.4.1"), catalog);
        let size = update_line_size(&device.text_core().measure_context(), &words, catalog);
        let mut line = UpdateLine::default();
        let mut painter = Drawn(|context: &mut RenderContext<'_>| line.draw(context, (&palette, style), &words, catalog));
        Frame::of(device, &mut painter, size, 144)
    });
    album.write(&format!("line-{look}-{named}"), &[row.into()]);
}

/// The notes of the version offered, skipped, on a copy that does not update
/// itself, after the update, and without any.
fn details(album: &Album, device: &RenderDevice, (look, palette): (&str, Palette), (named, style): (&str, BarStyle), catalog: &'static Catalog) {
    let now = Instant::now();
    let mut skipped = offered();
    skipped.act(UpdateAct::Skip, now);
    let mut portable = UpdateState::new(version("1.4.0"), false);
    portable.hear(UpdateEvent::Answered { at: AT, offer: Some(notice("1.4.1")) }, now);
    let mut bare = UpdateState::new(version("1.4.0"), true);
    bare.hear(UpdateEvent::Answered { at: AT, offer: Some(UpdateNotice { notes: String::new(), ..notice("1.4.1") }) }, now);
    let mut installed = UpdateState::new(version("1.4.1"), true);
    installed.hear(UpdateEvent::Updated(Updated { from: version("1.4.0"), at: AT, notice: notice("1.4.1") }), now);
    let mut row = Vec::new();
    for (state, act) in [
        (&mut offered(), UpdateAct::Details),
        (&mut skipped, UpdateAct::Details),
        (&mut portable, UpdateAct::Details),
        (&mut installed, UpdateAct::WhatIsNew),
        (&mut bare, UpdateAct::Details),
    ] {
        state.act(act, now);
        let face = details_face(state.details().expect("the notes"), AT.day, catalog);
        let size = details_size(&face, 1000.0);
        let mut view = SettingsView::update_window(sample_settings(), style, catalog, face);
        row.push(settings(device, &mut view, &palette, size));
    }
    album.write(&format!("details-{look}-{named}-{}", catalog.tag()), &[row]);
}

fn about(album: &Album, device: &RenderDevice, (look, palette): (&str, Palette), (named, style): (&str, BarStyle), catalog: &'static Catalog) {
    let new = version("1.4.1");
    let all = [
        AboutUpdates::NeverChecked,
        AboutUpdates::Asking,
        AboutUpdates::UpToDate { at: AT },
        AboutUpdates::Found { version: new, at: Some(AT), under_way: false },
        AboutUpdates::Skipped { version: new },
        AboutUpdates::FoundElsewhere { version: new },
        AboutUpdates::Failed { at: AT, why: CheckFailure::NoConnection },
        AboutUpdates::Updated { from: version("1.4.0"), at: AT },
    ];
    let size = LogicalSize { width: 960.0, height: 560.0 };
    let frames = all.map(|about| {
        let mut model = sample_settings();
        model.installed = true;
        model.version = if matches!(about, AboutUpdates::Updated { .. }) { "1.4.1" } else { "1.4.0" }.to_owned();
        // Off in the first alone, as it is before anyone answered.
        model.settings.updates.check = about != AboutUpdates::NeverChecked;
        model.updates = Some(UpdatesFacts { about, today: AT.day });
        let mut view = SettingsView::new(model, style, catalog);
        view.go_to(Page::About);
        settings(device, &mut view, &palette, size);
        view.show_update_rows();
        settings(device, &mut view, &palette, size)
    });
    let mut frames = frames.into_iter();
    let rows: Vec<Vec<Frame>> = (0..4).map(|_| frames.by_ref().take(2).collect()).collect();
    album.write(&format!("about-{look}-{named}-{}", catalog.tag()), &rows);
}
