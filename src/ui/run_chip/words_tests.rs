//! No chip cuts its words: every text of both catalogs, placeholders filled
//! with a long name, is drawn on the run chip and on a notice chip with their
//! widest buttons, and every line is written whole. The longest lines are
//! drawn again at every scale, in both styles.

// -- Crate Imports --
use super::{LineOffer, RunChip, RunChipMode, RunChipView};
use crate::config::{BarStyle, Module};
use crate::locale::{Catalog, offered_languages};
use crate::render::theme::Palette;
use crate::render::{DpiScale, RenderContext, RenderDevice, TextStyle, WrittenText, texts_of};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{NoticeButton, NoticeChip};

/// What stands in a placeholder.
const NAME: &str = "Visual Studio Code";
/// A text shorter than this takes one line on any chip.
const SHORT: usize = 40;
/// Screen widths in DIPs: 1366 at 200 percent, and 1920 at 100.
const SCREENS: [f32; 2] = [683.0, 1920.0];

fn filled(text: &str) -> String {
    let mut parts = text.split('{');
    let mut filled = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        filled.push_str(NAME);
        filled.push_str(part.split_once('}').map_or(part, |(_, after)| after));
    }
    filled
}

/// Draw a window `size` DIPs large at `dpi` and return what it wrote.
fn written(device: &RenderDevice, (width, height): (f32, f32), dpi: u32, paint: impl FnOnce(&mut RenderContext<'_>)) -> Vec<WrittenText> {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let pixels = (scale.logical_to_physical(width) as u32, scale.logical_to_physical(height) as u32);
    let (drawn, texts) = texts_of(|| {
        device.draw_pixels_at(pixels, dpi, |context| {
            paint(context);
            Ok(())
        })
    });
    drawn.expect("drawn");
    texts
}

/// Every line written is as wide as its words, and together they say `said`.
fn whole(device: &RenderDevice, texts: &[WrittenText], said: &[&str], label: &str) {
    let measure = device.text_core().measure_context();
    for text in texts {
        let needed = measure.measure_text(&text.text, TextStyle::Caption).width;
        assert!(text.bounds.width() >= needed - 0.01 && !text.cut, "{label}: {:?} has {}, needs {needed}", text.text, text.bounds.width());
    }
    let squeezed = |text: &str| text.replace(' ', "");
    let all: String = texts.iter().map(|text| squeezed(&text.text)).collect();
    let said: String = said.iter().map(|text| squeezed(text)).collect();
    assert!(all.contains(&said), "{label}: {said} is not all there: {all}");
}

fn run_chip(device: &RenderDevice, catalog: &'static Catalog, mode: RunChipMode, style: BarStyle, (screen, dpi): (f32, u32)) -> (Vec<WrittenText>, f32) {
    let view = RunChipView { name: Phrase::verbatim(NAME), stations: Vec::new(), step: 1, mode, pulsing: false };
    let mut chip = RunChip::default();
    chip.set_view(Some(view), style, catalog);
    let size = chip.window_size(&device.text_core().measure_context(), screen);
    assert!(size.0 <= screen, "{size:?} on {screen}");
    let texts = written(device, size, dpi, |context| chip.draw(context, &Palette::CORRIDOR).expect("the chip"));
    (texts, size.1)
}

fn notice_chip(device: &RenderDevice, line: &str, labels: &[&str], style: BarStyle, (screen, dpi): (f32, u32)) -> Vec<WrittenText> {
    let buttons = labels.iter().map(|label| NoticeButton { label: (*label).to_owned(), accent: false }).collect();
    let mut chip = NoticeChip::new(line.to_owned(), buttons, style);
    let size = chip.window_size(&device.text_core().measure_context(), screen);
    assert!(size.0 <= screen, "{size:?} on {screen}");
    written(device, size, dpi, |context| chip.draw(context, &Palette::CORRIDOR).expect("the notice"))
}

fn ended(line: &str, offer: Option<LineOffer>) -> RunChipMode {
    RunChipMode::Ended { line: Phrase::verbatim(line), failed: true, offer, swatch: Some((1, 2, 3)), note: None }
}

/// The button sets a notice chip is made with.
fn button_sets(catalog: &Catalog) -> Vec<Vec<&str>> {
    let words = |keys: &[crate::locale::TextKey]| keys.iter().map(|key| catalog.text(*key)).collect::<Vec<_>>();
    vec![
        Vec::new(),
        words(&[copy::KEEP_BUTTON, copy::BRING_BACK_BUTTON]),
        words(&[copy::GUARD_KEEP, copy::GUARD_REVERT]),
        words(&[copy::MOVE_BAR_CANCEL]),
        words(&[copy::NOTICE_SETTINGS, copy::NOTICE_CLOSE]),
    ]
}

#[test]
fn no_text_of_either_language_is_cut_on_a_chip() {
    let device = RenderDevice::new().expect("a render device");
    let offers = [LineOffer::HideTaskbarAgain, LineOffer::ModuleCard(Module::Hexpick), LineOffer::KeepOff];
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let sets = button_sets(catalog);
        let mut texts: Vec<(&str, String)> = catalog.every_text();
        texts.retain(|(_, text)| text.chars().count() >= SHORT);
        for (at, (key, text)) in texts.iter().enumerate() {
            let line = filled(text);
            let label = format!("{tag} {key}");
            let screen = (SCREENS[at % 2], 96);
            let (drawn, height) = run_chip(&device, catalog, ended(&line, Some(offers[at % 3])), BarStyle::Premium, screen);
            whole(&device, &drawn, &[&line], &label);
            assert!(height <= 3.0 * 16.0 + 16.0 + 32.0 + 16.0, "{label}: three lines at most");
            whole(&device, &notice_chip(&device, &line, &sets[1 + at % 4], BarStyle::Premium, screen), &[&line], &label);
        }
    }
}

#[test]
fn the_longest_lines_stay_whole_at_every_scale_in_both_styles() {
    let device = RenderDevice::new().expect("a render device");
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let sets = button_sets(catalog);
        let trials = [copy::REPLACE_TRIAL, copy::REPLACE_UPDATE_TRIAL].map(|key| catalog.fill(key, ["15"]));
        let texts = catalog.every_text();
        let longest = |prefix: &str| {
            let under = texts.iter().filter(|(key, _)| key.starts_with(prefix));
            filled(&under.max_by_key(|(_, text)| text.chars().count()).expect("a text").1)
        };
        let (reason, running, taskbar) = (longest("routine."), longest("routine.waiting"), longest("taskbar."));
        let paused = format!("{NAME} 2/5: {reason}");
        for dpi in [96, 120, 144, 168, 192] {
            for style in [BarStyle::Premium, BarStyle::Console] {
                for screen in SCREENS {
                    let label = format!("{tag} {dpi} {style:?} {screen}");
                    for line in &trials {
                        whole(&device, &notice_chip(&device, line, &sets[1], style, (screen, dpi)), &[line], &label);
                    }
                    let mode = RunChipMode::Paused { notice: Phrase::verbatim(paused.as_str()), seconds_left: 30 };
                    whole(&device, &run_chip(&device, catalog, mode, style, (screen, dpi)).0, &[&paused], &label);
                    let mode = ended(&taskbar, Some(LineOffer::RetryTaskbar));
                    whole(&device, &run_chip(&device, catalog, mode, style, (screen, dpi)).0, &[&taskbar], &label);
                    // A step under way keeps the routine's name short, not its line.
                    let mode = RunChipMode::Running { line: Phrase::verbatim(running.as_str()) };
                    let (drawn, _) = run_chip(&device, catalog, mode, style, (screen, dpi));
                    let lines: Vec<WrittenText> = drawn.into_iter().filter(|text| text.text != NAME && text.text != "1/0").collect();
                    whole(&device, &lines, &[&running], &label);
                }
            }
        }
    }
}
