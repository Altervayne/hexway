//! Pictures of the panel in every state, for the eye: both styles, glass, the
//! light and the dark ground, English and French. Written as PNGs into the
//! folder `HEXWAY_PICTURES` names, by hand.

// -- Std Imports --
use std::path::Path;
use std::sync::Arc;

// -- Crate Imports --
use super::act_states_harness::act_states;
use super::board_harness::{CLOCK, COLOUR, FILES, IMAGE, LINK, MISSING, RICH, TEXT, sample_panel};
use super::{BOARD_SIZE, BoardFile, BoardPanel, BoardPhase, BoardPreview, WinVOffer, board_preview_key, board_thumb_key};
use crate::config::{BarStyle, DockEdge, PanelFilter};
use crate::hexboard::Listed;
use crate::locale::Catalog;
use crate::platform::{ComApartment, ImagePixels};
use crate::render::RenderDevice;
use crate::render::LogicalSize;
use crate::render::theme::Palette;
use crate::ui::bar::{png, wallpaper};
use crate::ui::settings_copy::WORKS_WHILE_REPLACING;
use crate::ui::glass_frame_tests::{Frame, every_glass, sheet};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};
use crate::ui::status::PanelFrame;

const SCRIPT: &str = "fn route(day: u8) -> Route {\n    match day {\n        0 => Route::Coast,\n        1 | 3 => Route::Ridge,\n\n        // The ferry does not sail on day 5.\n        5 => Route::None,\n        _ => Route::Town,\n    }\n}\n\nfn main() {\n    println!(\"{:?}\", route(1));\n}\n// end\n";

fn picture(width: u32, height: u32) -> ImagePixels {
    let bytes = (0..height).flat_map(|y| {
        (0..width).flat_map(move |x| {
            let ridge = height as f32 * (0.62 + 0.18 * (x as f32 / width as f32 * 9.0).sin());
            if (y as f32) < ridge { [214, 178, 130 + (y * 90 / height) as u8, 255] } else { [92, 107, 47, 255] }
        })
    });
    ImagePixels::new(width, height, bytes.collect()).expect("sized")
}

/// Every state: its name and the panel in it.
fn states(style: BarStyle, catalog: &'static Catalog) -> Vec<(&'static str, BoardPanel)> {
    let text = |start: &str, lines| BoardPreview::Text { start: start.to_owned(), lines };
    let on = |id: u64, preview: BoardPreview| {
        let mut panel = sample_panel(style, catalog);
        panel.select(Some(id));
        panel.set_preview(id, preview);
        panel
    };
    let bare = || BoardPanel::new(BoardPhase::Waiting, PanelFilter::All, CLOCK, catalog, style);
    let typed = |words: &str| {
        let mut panel = sample_panel(style, catalog);
        for letter in words.chars() {
            panel.on_board_key(StartKeyEvent::Character(letter));
        }
        panel
    };
    let file = |name: &str, gone| BoardFile { name: name.to_owned(), gone };
    let mut welcome = bare();
    welcome.show_welcome();
    welcome.offer_win_v(Some(WinVOffer::default()));
    let mut waits = bare();
    waits.show_welcome();
    waits.offer_win_v(Some(WinVOffer { chosen: None, waits: Some(WORKS_WHILE_REPLACING) }));
    waits.step_welcome(false);
    let mut empty = bare();
    empty.set_listed(Arc::new(Listed::default()));
    let mut found = typed("ridge");
    found.set_preview(FILES, BoardPreview::Files { files: vec![file("ridge-01.jpg", false), file("contact-sheet.pdf", false)], count: 4 });
    let mut hidden = on(IMAGE, BoardPreview::Image);
    hidden.set_hidden(true, true);
    let mut shown = sample_panel(style, catalog);
    shown.set_hidden(true, true);
    let control = StartModifiers { control: true, ..StartModifiers::default() };
    shown.on_board_key(StartKeyEvent::Pressed { key: StartKey::Select, modifiers: control, repeat: false });
    let mut gone = on(MISSING, BoardPreview::Files { files: vec![file("old-floorplan.pdf", true)], count: 1 });
    gone.say_gone();
    let mut late = bare();
    while !late.tick(CLOCK) {}
    // Turned until the row chosen is cut at the panel's foot.
    let mut corner = on(MISSING, BoardPreview::Files { files: vec![file("old-floorplan.pdf", true)], count: 1 });
    corner.fit_within(LogicalSize { width: 1200.0, height: 440.0 });
    let lines = corner.lines.len();
    let last = corner.layout().line_rects(&corner.lines, 0.0).nth(lines - 1).expect("placed");
    corner.scroll = last.top - corner.layout().list().0.bottom + 26.0;
    let mut all = vec![
        ("welcome", welcome),
        ("welcome-waits", waits),
        ("waiting", bare()),
        ("late", late),
        ("corner", corner),
        ("list", on(TEXT, text("Meeting moved to 15:30, room Cedar", 1))),
        ("long", on(TEXT, text(SCRIPT, 240))),
        ("link", on(LINK, text("https://fieldnotes.example/winter-routes", 1))),
        ("colour", on(COLOUR, text("#2F7F6B", 1))),
        ("image", on(IMAGE, BoardPreview::Image)),
        ("files", on(FILES, BoardPreview::Files { files: vec![file("ridge-01.jpg", false), file("ridge-02.jpg", true), file("ridge-03.jpg", false), file("contact-sheet.pdf", false)], count: 4 })),
        ("rich", on(RICH, text("Item\tQty\tPrice\nTrays\t40\t62.00\nCompost\t2\t18.50", 3))),
        ("missing", gone),
        ("search", found),
        ("nomatch", typed("zebra")),
        ("empty", empty),
        ("presenting", hidden),
        ("presenting-one", shown),
    ];
    all.extend(act_states(style, catalog));
    all
}

fn write(folder: &Path, name: &str, frame: &Frame, behind: fn(f32, f32) -> [f32; 3]) {
    let (rows, width, height) = sheet(std::slice::from_ref(frame), behind);
    std::fs::write(folder.join(format!("{name}.png")), png(&rows, width, height)).expect("written");
}

#[test]
#[ignore = "writes pictures to look at, run by hand"]
fn the_clipboard_history_is_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var_os("HEXWAY_PICTURES").expect("HEXWAY_PICTURES names a folder"));
    let _apartment = ComApartment::enter_single_threaded();
    let device = RenderDevice::new().expect("a render device");
    device.upload_image(board_thumb_key(IMAGE), &picture(57, 33)).expect("uploads");
    device.upload_image(board_preview_key(IMAGE), &picture(484, 272)).expect("uploads");
    let glasses = every_glass();
    let draw = |panel: &mut BoardPanel, palette: &Palette| {
        let context = device.text_core().measure_context();
        // The smaller one stands free, on its round corners.
        let free = panel.size.height < BOARD_SIZE.height;
        let (flush, seam, height) = if free { (None, None, 440.0) } else { (Some(DockEdge::Bottom), Some(28.0), 800.0) };
        panel.set_frame(PanelFrame { flush, seam, focused: true, ..panel.frame() });
        panel.fit_within(LogicalSize { width: 1200.0, height });
        panel.fit_text(&|text, style| context.measure_text(text, style).width);
        Frame::of(&device, &mut panel.painter(palette), panel.size(), 144)
    };
    for tag in ["en", "fr"] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for (ground, palette) in [("dark", Palette::CORRIDOR), ("light", Palette::CORRIDOR_LIGHT)] {
            for (style, look) in [(BarStyle::Premium, "premium"), (BarStyle::Console, "console")] {
                for (state, mut panel) in states(style, catalog) {
                    let frame = draw(&mut panel, &palette);
                    write(&folder, &format!("{state}-{look}-{ground}-{tag}"), &frame, wallpaper);
                }
            }
        }
        for (name, glass) in glasses.iter().filter(|(name, _)| ["frosted-dark", "amber-light"].contains(&name.as_str())) {
            for (state, mut panel) in states(BarStyle::Premium, catalog) {
                let frame = PanelFrame { glass: Some(glass.clone()), ..panel.frame() };
                panel.set_frame(frame);
                let frame = draw(&mut panel, &glass.opaque);
                write(&folder, &format!("{state}-glass-{name}-{tag}"), &frame, wallpaper);
            }
        }
    }
}
