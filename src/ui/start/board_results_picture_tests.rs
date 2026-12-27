//! What Start finds for the clipboard history, written as pictures: before an
//! answer, off, kept with its pause, and paused with its resume.

// -- Crate Imports --
use super::converter_entry_tests::{start_with, typed};
use super::glass_tests::sample_tests::whole;
use super::{Start, StartActionEntry};
use crate::config::BarStyle;
use crate::locale::{Catalog, TextKey};
use crate::render::RenderDevice;
use crate::render::theme::Palette;
use crate::ui::bar::{png, wallpaper};
use crate::ui::copy::{
    BOARD_TITLE, CLIPBOARD_OFF_NOTE, CLIPBOARD_WELCOME_NOTE, PAUSE_CLIPBOARD_ACTION, RESUME_CLIPBOARD_ACTION,
};
use crate::ui::glass_frame_tests::{every_glass, sheet};
use crate::ui::widget::QuickAction;

/// The results in the language `tag`, the clipboard history's note and the
/// action after it as given.
fn results(tag: &str, style: BarStyle, note: Option<TextKey>, act: Option<(TextKey, QuickAction)>) -> Start {
    let catalog = Catalog::bundled(tag).expect("bundled");
    let mut start = start_with(tag, &["Clipchamp"]);
    start.style = style;
    let entry = |name, action, note: Option<TextKey>| StartActionEntry {
        label: catalog.text(name).to_owned(),
        action,
        confirm: None,
        keywords: String::new(),
        note: note.map(|note| catalog.text(note).to_owned()),
    };
    start.actions.push(entry(BOARD_TITLE, QuickAction::ClipboardHistory, note));
    start.actions.extend(act.map(|(name, action)| entry(name, action, None)));
    typed(&mut start, if tag == "fr" { "presse" } else { "clipboard" });
    start
}

/// Writes them in Premium, Console and frosted glass on both grounds into
/// the folder `HEXWAY_PICTURES` names.
#[test]
#[ignore = "writes pictures"]
fn the_clipboard_history_s_results_are_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let device = RenderDevice::new().expect("a render device");
    let states = [
        ("asks", Some(CLIPBOARD_WELCOME_NOTE), None),
        ("off", Some(CLIPBOARD_OFF_NOTE), None),
        ("on", None, Some((PAUSE_CLIPBOARD_ACTION, QuickAction::PauseClipboard))),
        ("paused", None, Some((RESUME_CLIPBOARD_ACTION, QuickAction::ResumeClipboard))),
    ];
    let glasses: Vec<_> = every_glass().into_iter().filter(|(name, _)| name.starts_with("frosted")).collect();
    for tag in ["en", "fr"] {
        for (state, note, act) in states {
            let mut frames = Vec::new();
            for palette in [Palette::CORRIDOR, Palette::CORRIDOR_LIGHT] {
                for style in [BarStyle::Premium, BarStyle::Console] {
                    frames.push(whole(&device, &mut results(tag, style, note, act), &palette, None, 96));
                }
            }
            for (_, glass) in &glasses {
                frames.push(whole(&device, &mut results(tag, BarStyle::Premium, note, act), &glass.opaque, Some(glass), 96));
            }
            let (rows, width, height) = sheet(&frames, wallpaper);
            std::fs::write(folder.join(format!("start-board-{state}-{tag}.png")), png(&rows, width, height)).expect("written");
        }
    }
}
