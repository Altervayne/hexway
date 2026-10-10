//! The Routines page laid out with a routine open and a step expanded, and
//! with a quick command of each kind open, in every language and at the
//! window's default and least widths: every control stays in its row, and
//! the zone templates fit the picker's width.

// -- Crate Imports --
use super::{every_catalog, lay_out_every_page, rows};
use crate::config::{editor_records, store_from_text};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::settings::editor::{EditorItem, EditorModel, template_widths};
use crate::ui::settings::geometry::{Regions, SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings::test_model;

const FILE: &str = "\
[routine.r1]
name = Start work
[routine_step.r1.s1]
order = 1
kind = run
program = C:\\Program Files\\Microsoft VS Code\\Code.exe
argument.1 = F:\\Dev\\hexway
[command.open]
kind = open
target = path:F:\\Dev
[command.run]
kind = run
program = cargo.exe
[command.action]
kind = action
action = lock
[command.search]
kind = search
query = notes
";

fn models() -> Vec<SettingsModel> {
    let store = store_from_text(FILE);
    let item = |section: &str| EditorItem {
        section: section.to_owned(),
        name: section.to_owned(),
        line: "Opens F:\\Dev\\hexway in a window of its own, placed on the left".to_owned(),
        usable: true,
    };
    let editor = EditorModel {
        records: editor_records(&store),
        routines: vec![item("routine.r1")],
        commands: ["open", "run", "action", "search"]
            .iter()
            .map(|kind| item(&format!("command.{kind}")))
            .collect(),
        ..EditorModel::default()
    };
    let mut open = Vec::new();
    for section in [
        "routine.r1",
        "command.open",
        "command.run",
        "command.action",
        "command.search",
    ] {
        let mut model = test_model::model_on_screens(&Default::default(), 2);
        model.editor = editor.clone();
        model.editor.view.selected = Some(section.to_owned());
        model.editor.view.expanded = Some("routine_step.r1.s1".to_owned());
        open.push(model);
    }
    open
}

#[test]
fn an_open_routine_and_every_kind_of_command_keep_their_controls_in_their_rows() {
    for catalog in every_catalog() {
        for size in [SETTINGS_SIZE, SETTINGS_MINIMUM_SIZE] {
            for model in models() {
                for layout in lay_out_every_page(&model, catalog, size) {
                    for row in rows(&layout) {
                        assert!(
                            row.control.right <= row.bounds.right + 0.5
                                && row.control.left >= row.bounds.left,
                            "{} at {}: {:?} control {:?} outside {:?}",
                            catalog.tag(),
                            size.width,
                            row.spec.id,
                            row.control,
                            row.bounds
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn every_zone_template_fits_the_least_column_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str| measure_context.measure_text(text, TextStyle::Caption).width;
    let column = Regions::of(SETTINGS_MINIMUM_SIZE).column_width - 32.0;
    for catalog in every_catalog() {
        let widest = template_widths(&measure, catalog)
            .into_iter()
            .fold(0.0, f32::max);
        assert!(
            widest <= column,
            "{}: {widest} over {column}",
            catalog.tag()
        );
    }
}
