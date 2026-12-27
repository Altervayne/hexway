//! The modules' pages and their list in the rail as pictures, by hand: each
//! look on both grounds beside each other, in English and French, at the two
//! widths.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::config::{BarStyle, Exclusion, Module, ModuleSet};
use crate::locale::Catalog;
use crate::platform::{ComApartment, ImagePixels, encode_image};
use crate::render::{LogicalSize, RenderDevice};
use crate::render::theme::{Ground, Palette};
use crate::ui::hexboard::BoardPause;
use crate::ui::settings::editor::WindowChoice;
use crate::ui::settings::glass_harness::{chosen_view, drawn};
use crate::ui::settings::module_rows::BoardRow;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::shortcut_list::sample_tests::sample_lines;
use crate::ui::settings::target::Target;
use crate::ui::settings::{
    LineState, ListGroup, ModulesModel, SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE, SettingsView, ShortcutsModel,
};
use crate::ui::start::StartKeyEvent;

/// `rows` of pictures of one size, as one picture.
fn tiled(rows: &[Vec<ImagePixels>]) -> ImagePixels {
    let mut pixels = Vec::new();
    for row in rows {
        for y in 0..row[0].height() as usize {
            for picture in row {
                let stride = picture.width() as usize * 4;
                pixels.extend_from_slice(&picture.bytes()[y * stride..(y + 1) * stride]);
            }
        }
    }
    let first = &rows[0][0];
    ImagePixels::new(first.width() * rows[0].len() as u32, first.height() * rows.len() as u32, pixels).expect("whole rows")
}

/// What a picture shows past its page.
type Setup = fn(&mut SettingsView);

/// Two of the four, for the cards' two states side by side.
const TWO: ModuleSet = ModuleSet::NONE.with(Module::Hexsnap).with(Module::Hexboard);

fn as_it_opens(_: &mut SettingsView) {}

fn closed(view: &mut SettingsView) {
    view.model.modules.list_closed = true;
}

fn closed_there(view: &mut SettingsView) {
    view.activate(Target::Fold(Page::Modules), Instant::now());
    view.focus = Some(Target::Fold(Page::Modules));
    view.focus_visible = true;
}

fn how_to_add(view: &mut SettingsView) {
    view.activate(Target::ModuleButton(Module::Hexspan), Instant::now());
}

fn led_to(view: &mut SettingsView) {
    let _ = view.show_module_card(Module::Hexpick);
}

fn found(view: &mut SettingsView) {
    view.focus = Some(Target::Search);
    for letter in "hexpick".chars() {
        view.on_key(StartKeyEvent::Character(letter), Instant::now());
    }
}

fn unread(view: &mut SettingsView) {
    view.model.modules.unread = true;
}

fn shortcuts(view: &mut SettingsView) {
    let mut lines = sample_lines();
    lines.retain(|line| !matches!(line.group, ListGroup::Hexspan | ListGroup::Hexpick) || line.hotkey().is_some());
    for line in &mut lines {
        match line.group {
            ListGroup::Hexspan => line.state = LineState::NotAdded(Module::Hexspan),
            ListGroup::Hexpick => line.state = LineState::NotAdded(Module::Hexpick),
            _ => {}
        }
    }
    view.model.shortcuts = ShortcutsModel::new(lines);
    view.activate(Target::Link(RowId::MeasureHotkey, Page::Keyboard), Instant::now());
}

/// Whether copies are kept, and the space a few take.
fn keeping(view: &mut SettingsView) {
    let facts = &mut view.model.screen_tools.board;
    facts.keeps = true;
    facts.stored = Some((142, 38 << 20));
    facts.exclusions = [("KeePassXC", "KeePassXC.exe"), ("Vault", "vault.exe")]
        .map(|(name, process)| Exclusion { id: process.to_owned(), process: process.to_owned(), name: Some(name.to_owned()) })
        .to_vec();
}

fn asked_to_keep(view: &mut SettingsView) {
    view.model.screen_tools.board.stored = Some((0, 0));
    view.activate(Target::Toggle(RowId::Board(BoardRow::Keep)), Instant::now());
}

fn paused_beside_windows(view: &mut SettingsView) {
    keeping(view);
    let facts = &mut view.model.screen_tools.board;
    facts.windows_history = true;
    facts.paused = Some((BoardPause::HalfHour, "Paused until 14:30".to_owned()));
    view.activate(Target::Button(RowId::Board(BoardRow::Clear)), Instant::now());
}

fn adding_an_app(view: &mut SettingsView) {
    keeping(view);
    view.model.editor.windows = [("Firefox", "firefox.exe"), ("Notepad", "Notepad.exe"), ("Code", "Code.exe")]
        .map(|(name, process)| WindowChoice {
            title: String::new(),
            app_name: name.to_owned(),
            process: process.to_owned(),
            app_user_model_id: None,
            explorer_folder: None,
            window: 0,
            process_id: 0,
        })
        .to_vec();
    view.activate(Target::Button(RowId::Board(BoardRow::AddApp)), Instant::now());
}

/// Writes one picture of `page`: premium, console and glass across, dark over
/// light.
fn write_shot(device: &RenderDevice, name: &str, tag: &str, size: LogicalSize, (page, added, set_up): (Page, ModuleSet, Setup)) {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let rows = [Ground::Dark, Ground::Light].map(|ground| {
        let looks = [(BarStyle::Premium, ""), (BarStyle::Console, ""), (BarStyle::Premium, "[look]\nstyle = glass\n")];
        looks.map(|(style, look)| {
            let mut view = chosen_view(look, ground);
            let solid = if ground == Ground::Dark { Palette::CORRIDOR } else { Palette::CORRIDOR_LIGHT };
            let palette = view.model.colours.glass.map_or(solid, |glass| glass.grounds[usize::from(ground == Ground::Light)]);
            view.set_catalog(Catalog::bundled(tag).expect("bundled"));
            view.set_style(style);
            view.model.modules = ModulesModel::new(added, false, false);
            view.go_to(page);
            set_up(&mut view);
            drawn(device, &mut view, (size, 100), &palette)
        })
        .to_vec()
    });
    let png = encode_image(&tiled(&rows)).expect("encoded");
    std::fs::write(folder.join(format!("{name}-{tag}-{}.png", size.width)), png).expect("written");
}

/// Writes Hexboard's page, whole, in each of its states, into the folder
/// `HEXWAY_PICTURES` names.
/// Run by hand: `cargo test --lib -- --ignored hexboard_s_page_is_written`.
#[test]
#[ignore = "writes pictures"]
fn hexboard_s_page_is_written_as_pictures() {
    let _apartment = ComApartment::enter_single_threaded();
    let device = RenderDevice::new().expect("a render device");
    let shots: [(&str, Setup); 5] = [
        ("board-off", as_it_opens),
        ("board-ask", asked_to_keep),
        ("board-on", keeping),
        ("board-paused", paused_beside_windows),
        ("board-adding", adding_an_app),
    ];
    for tag in ["en", "fr"] {
        for size in [LogicalSize { height: 1700.0, ..SETTINGS_SIZE }, LogicalSize { height: 1700.0, ..SETTINGS_MINIMUM_SIZE }] {
            for (shot, set_up) in shots {
                write_shot(&device, shot, tag, size, (Page::Hexboard, ModuleSet::ALL, set_up));
            }
        }
        write_shot(&device, "board-opens", tag, SETTINGS_SIZE, (Page::Hexboard, ModuleSet::ALL, keeping));
    }
}

/// Writes Modules in each of its states, each module's page, the results and
/// the shortcuts of modules not added: premium, console and glass across, dark
/// over light, into the folder
/// `HEXWAY_PICTURES` names.
/// Run by hand: `cargo test --lib -- --ignored the_modules_pages_are_written`.
#[test]
#[ignore = "writes pictures"]
fn the_modules_pages_are_written_as_pictures() {
    let _apartment = ComApartment::enter_single_threaded();
    let device = RenderDevice::new().expect("a render device");
    let shots: [(&str, Page, ModuleSet, Setup); 13] = [
        ("modules", Page::Modules, ModuleSet::ALL, as_it_opens),
        ("hexpick", Page::Hexpick, ModuleSet::ALL, as_it_opens),
        ("hexsnap", Page::Hexsnap, ModuleSet::ALL, as_it_opens),
        ("hexspan", Page::Hexspan, ModuleSet::ALL, as_it_opens),
        ("closed", Page::Modules, ModuleSet::ALL, closed),
        ("closed-there", Page::Hexsnap, ModuleSet::ALL, closed_there),
        ("none", Page::Modules, ModuleSet::NONE, as_it_opens),
        ("two", Page::Modules, TWO, as_it_opens),
        ("how", Page::Modules, TWO, how_to_add),
        ("led-to", Page::Bar, TWO, led_to),
        ("search", Page::Bar, TWO, found),
        ("unread", Page::Modules, TWO, unread),
        ("shortcuts", Page::Keyboard, TWO, shortcuts),
    ];
    for tag in ["en", "fr"] {
        for size in [SETTINGS_SIZE, SETTINGS_MINIMUM_SIZE] {
            for (shot, page, added, set_up) in shots {
                write_shot(&device, shot, tag, size, (page, added, set_up));
            }
        }
    }
}
