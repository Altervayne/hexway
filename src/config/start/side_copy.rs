//! A tile copied into the side panel: the panel gains an action that runs
//! what the tile runs, and the tile stays where it is. A Hexway action, a
//! quick command or a routine goes in as itself; an app, a file, a folder or
//! a link goes in as the quick command opening it, made behind the scenes
//! under the tile's name in the same step when none does yet. It lands where
//! the drop showed, between two items or in an icon row, refused where the
//! row or the panel is full.

// -- Crate Imports --
use super::record_id::{IdDrawer, IdSource};
use super::runnable::{Runnable, ends_session};
use super::side_edits::{SideRefusal, written_side_items};
use super::side_list::{SideEdit, apply_side_edit};
use super::target::TileTarget;
use crate::config::look::{BandEntry, SideItem};
use crate::config::settings::{Edit, SettingsStore, StoreOperation};

/// Where a copy lands in the side panel, by the places Start shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideSpot {
    /// Before the shown item at this place, at the end past them.
    Between(usize),
    /// In the icon row `row`, before its icon `position`.
    InRow { row: usize, position: usize },
}

/// The quick command that opens `target` with nothing more, when one does.
pub fn command_opening(store: &SettingsStore, target: &TileTarget) -> Option<String> {
    let opens = |run: &Runnable| {
        matches!(run, Runnable::Open { target: held, arguments } if held == target && arguments.is_empty())
    };
    let commands = store.start().commands();
    commands.iter().find(|command| opens(&command.run)).map(|command| command.id.clone())
}

/// The operations that copy a tile running `target`, named `name`, into the
/// side panel at `spot`, Start showing its entries as `shows` says, and the
/// entry it adds. An app, a file, a folder or a link that a quick command
/// opens already goes in as that command. Refused for a `config.ini`
/// launcher, which no item runs, an action that ends the session, an entry
/// the panel shows already, and where the row or the panel is full.
pub fn copy_to_side(
    store: &SettingsStore,
    (target, name): (&TileTarget, &str),
    spot: SideSpot,
    shows: &dyn Fn(&BandEntry) -> bool,
    (source, held_ids): (&mut dyn IdSource, &[String]),
) -> Result<(Vec<StoreOperation>, BandEntry), SideRefusal> {
    let mut operations = Vec::new();
    let entry = match target {
        TileTarget::Builtin(token) if ends_session(token) => return Err(SideRefusal::EndsSession),
        TileTarget::Builtin(token) => BandEntry::Builtin(token.clone()),
        TileTarget::Command(id) => BandEntry::Command(id.clone()),
        TileTarget::Routine(id) => BandEntry::Routine(id.clone()),
        TileTarget::App(_) | TileTarget::Path(_) | TileTarget::Url(_) => match command_opening(store, target) {
            Some(id) => BandEntry::Command(id),
            None => {
                let id = IdDrawer::new(source, store.start().span_names(), held_ids).draw();
                operations.push(open_record(&id, target, name));
                BandEntry::Command(id)
            }
        },
        TileTarget::Launcher(_) => return Err(SideRefusal::Launcher),
    };
    let edit = match spot {
        SideSpot::Between(at) => SideEdit::Insert { at, item: SideItem::Action(entry.clone()) },
        SideSpot::InRow { row, position } => SideEdit::InsertIcon { row, position, entry: entry.clone() },
    };
    // Start shows the command made here as soon as it is written.
    let made = entry.clone();
    let edited = apply_side_edit(&written_side_items(store), &|held| *held == made || shows(held), &edit)?;
    operations.extend(Edit::SideItems(edited.items).operations());
    Ok((operations, entry))
}

/// The record of a quick command `command.<id>` opening `target`, named
/// `name` when it has one.
fn open_record(id: &str, target: &TileTarget, name: &str) -> StoreOperation {
    let section = format!("command.{id}");
    let name: String = name.chars().filter(|character| !character.is_control()).collect();
    let mut lines = vec![format!("[{section}]"), "kind = open".to_owned()];
    if !name.trim().is_empty() {
        lines.push(format!("name = {}", name.trim()));
    }
    lines.push(format!("target = {}", target.to_text()));
    StoreOperation::InsertRecord { section, lines, after: None }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SideSpot, copy_to_side};
    use crate::config::look::{BandEntry, SideItem};
    use crate::config::start::{IdSource, SideRefusal, TileTarget, written_side_items};
    use crate::config::store_from_text;

    struct Counting(u64);

    impl IdSource for Counting {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    fn every(_: &BandEntry) -> bool {
        true
    }

    #[test]
    fn an_app_tile_copies_in_as_a_command_opening_it_under_its_name() {
        let store = store_from_text("[start]\nside_items = builtin:lock, builtin:snip\n");
        let app = TileTarget::App("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".to_owned());
        let copied = copy_to_side(&store, (&app, "Calculator"), SideSpot::Between(1), &every, (&mut Counting(0), &[]));
        let (operations, entry) = copied.expect("copied");
        let after = store.with_operations(&operations).expect("applies").0;
        assert_eq!(entry, BandEntry::Command("00000001".to_owned()));
        assert_eq!(written_side_items(&after)[1], SideItem::Action(entry));
        let text = after.line_texts().join("\n");
        assert!(text.contains("name = Calculator") && text.contains("target = app:Microsoft.WindowsCalculator"), "{text}");
        assert_eq!(after.start().commands()[0].name, "Calculator", "the app command reads back");
    }

    #[test]
    fn an_action_or_a_routine_goes_in_as_itself_and_a_full_row_refuses() {
        let store = store_from_text("[start]\nside_items = icons: builtin:lock\n");
        let routine = TileTarget::Routine("work".to_owned());
        let spot = SideSpot::InRow { row: 0, position: 0 };
        let (operations, entry) = copy_to_side(&store, (&routine, "Work"), spot, &every, (&mut Counting(0), &[])).expect("copied");
        assert_eq!(entry, BandEntry::Routine("work".to_owned()));
        let after = store.with_operations(&operations).expect("applies").0;
        assert_eq!(written_side_items(&after)[0], SideItem::Icons(vec![entry, BandEntry::Builtin("lock".to_owned())]));
        let full = store_from_text("[start]\nside_items = icons: builtin:a builtin:b builtin:c builtin:d builtin:e\n");
        let lock = TileTarget::Builtin("lock".to_owned());
        let refused = copy_to_side(&full, (&lock, "Lock"), spot, &every, (&mut Counting(0), &[]));
        assert_eq!(refused.map(|_| ()), Err(SideRefusal::RowFull));
        let launcher = TileTarget::Launcher("launcher.files".to_owned());
        let refused = copy_to_side(&store, (&launcher, "Files"), SideSpot::Between(0), &every, (&mut Counting(0), &[]));
        assert_eq!(refused.map(|_| ()), Err(SideRefusal::Launcher));
    }

    #[test]
    fn a_session_action_and_an_entry_the_panel_shows_are_refused() {
        let store = store_from_text("[start]\nside_items = icons: builtin:lock\n");
        let copy = |target: &TileTarget| copy_to_side(&store, (target, "x"), SideSpot::Between(1), &every, (&mut Counting(0), &[]));
        for token in ["sign_out", "restart", "shut_down"] {
            let refused = copy(&TileTarget::Builtin(token.to_owned()));
            assert_eq!(refused.map(|_| ()), Err(SideRefusal::EndsSession), "{token}");
        }
        assert_eq!(copy(&TileTarget::Builtin("lock".to_owned())).map(|_| ()), Err(SideRefusal::Held));
    }

    #[test]
    fn an_app_a_command_opens_already_goes_in_as_that_command() {
        let text = "[start]\nside_items = builtin:lock\n[command.c1]\nkind = open\nname = Notes\ntarget = path:C:\\Notes\n";
        let store = store_from_text(text);
        let notes = TileTarget::Path(r"C:\Notes".to_owned());
        let copied = copy_to_side(&store, (&notes, "Notes"), SideSpot::Between(1), &every, (&mut Counting(0), &[]));
        let (operations, entry) = copied.expect("copied");
        assert_eq!(entry, BandEntry::Command("c1".to_owned()));
        let after = store.with_operations(&operations).expect("applies").0;
        assert_eq!(after.start().commands().len(), 1, "no second command");
        let again = copy_to_side(&after, (&notes, "Notes"), SideSpot::Between(0), &every, (&mut Counting(0), &[]));
        assert_eq!(again.map(|_| ()), Err(SideRefusal::Held));
    }
}
