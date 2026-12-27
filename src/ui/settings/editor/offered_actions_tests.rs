//! The actions a step or a command is offered: none of a module that is not
//! added, but the one it already holds, which names the module.

// -- Crate Imports --
use super::draw_choices::choice_lines;
use super::model::{ActionChoice, EditorModel};
use super::rows::{EditorRow, Field};
use super::values::offered_actions;
use crate::config::{Module, editor_records, store_from_text};
use crate::locale::Catalog;
use crate::ui::copy::builtin_name;
use crate::ui::settings::rows::RowId;

#[test]
fn an_action_whose_module_is_not_added_is_offered_only_where_a_step_already_holds_it() {
    let store = store_from_text("[routine.r]\nname = Work\n[routine_step.r.a]\norder = 1\nkind = action\naction = pick_colour\n\
        [routine_step.r.b]\norder = 2\nkind = action\naction = lock\n");
    let choice = |token, not_added| ActionChoice { token, name: builtin_name(token).expect("a name"), not_added };
    let mut model = EditorModel { records: editor_records(&store), ..EditorModel::default() };
    model.view.selected = Some("routine.r".to_owned());
    model.actions = vec![choice("pick_colour", Some(Module::Hexpick)), choice("lock", None)];
    let field = |step| RowId::Editor(EditorRow::StepField(step, Field::Action));
    let lines = |model: &EditorModel, id| choice_lines(model, id, "", Catalog::english());
    let line = |name: &str, chosen, said: &str| (name.to_owned(), chosen, said.to_owned());
    let lock = line("Lock", false, "");
    assert_eq!(lines(&model, field(0)), [line("Pick colour", true, "Hexpick is not added"), lock.clone()]);
    assert_eq!(lines(&model, field(1)), [line("Lock", true, "")]);
    assert_eq!(lines(&model, RowId::Editor(EditorRow::Draft)), std::slice::from_ref(&lock), "a new step");
    let picked = |id| offered_actions(&model, id).first().map(|action| action.token);
    assert_eq!((picked(field(0)), picked(field(1))), (Some("pick_colour"), Some("lock")), "a pick takes the line it shows");
    model.actions[0].not_added = None;
    assert_eq!(lines(&model, field(1)).len(), 2, "offered again with the module");
}
