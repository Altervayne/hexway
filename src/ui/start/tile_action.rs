//! The action a built-in tile names, and what a tile says while the module
//! its action needs is not added: it is dimmed, a tip gives the module, and a
//! click runs as ever, to where the run chip says it.

// -- Crate Imports --
use super::{Start, Target};
use crate::config::{Module, StartItem, StartTile, TileTarget};
use crate::ui::copy::not_added_reason;
use crate::ui::widget::QuickAction;

/// The action a builtin tile names.
pub(super) fn builtin_action(name: &str) -> Option<QuickAction> {
    match name {
        "lock" => Some(QuickAction::Lock),
        "show_desktop" => Some(QuickAction::ShowDesktop),
        "snip" => Some(QuickAction::Snip),
        "snip_region" => Some(QuickAction::SnipRegion), "snip_window" => Some(QuickAction::SnipWindow),
        "snip_screen" => Some(QuickAction::SnipScreen), "snip_all_screens" => Some(QuickAction::SnipAllScreens),
        "snip_text" => Some(QuickAction::SnipText), "snip_video" => Some(QuickAction::SnipVideo),
        "measure" => Some(QuickAction::Measure),
        "pick_colour" => Some(QuickAction::PickColour),
        "settings" => Some(QuickAction::OpenSettings),
        "hexway_config" => Some(QuickAction::OpenHexwayConfig),
        "hexway_settings" => Some(QuickAction::OpenHexwaySettings),
        "terminal" => Some(QuickAction::Terminal),
        "terminal_admin" => Some(QuickAction::TerminalAdmin),
        "control_panel" => Some(QuickAction::ControlPanel),
        _ => None,
    }
}

impl Start {
    /// The module a tile's action, its own or its quick command's, waits
    /// for, not added.
    pub(super) fn tile_lacks(&self, tile: &StartTile) -> Option<Module> {
        let commands = &self.runs.commands;
        match tile.target.as_ref()? {
            TileTarget::Builtin(name) => builtin_action(name)?.needs().lacks(commands.not_added),
            target => commands.lacks(commands.find(target)?),
        }
    }

    /// The tip over the tile `target` while its module is not added: its name,
    /// which a small tile does not show, and the module.
    pub(super) fn tile_tip(&self, target: Target) -> Option<Vec<String>> {
        let tile = match target {
            Target::Tile(_) | Target::Inner(..) => match self.spot_item(target.spot()?)? {
                StartItem::Tile(tile) => tile,
                _ => return None,
            },
            Target::FolderItem(inner) => match self.open_folder_item()? {
                StartItem::Folder { tiles, .. } => tiles.get(inner)?,
                _ => return None,
            },
            _ => return None,
        };
        let module = self.tile_lacks(tile)?;
        Some(vec![tile.label.clone(), not_added_reason(module).render(self.catalog)])
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::builtin_action;
    use crate::config::{Module, ModuleSet, SNAP_BUILTINS, StartItem, StartTile, TileSize, TileTarget};
    use crate::ui::QuickAction;
    use crate::ui::start::commands::{CommandKind, StartCommand};
    use crate::ui::start::start_tests::opened;
    use crate::ui::start::{Start, StartAction, StartRun, Target};

    #[test]
    fn every_hexsnap_token_a_tile_may_name_runs_its_own_action() {
        let actions = [
            QuickAction::SnipRegion,
            QuickAction::SnipWindow,
            QuickAction::SnipScreen,
            QuickAction::SnipAllScreens,
            QuickAction::SnipText,
            QuickAction::SnipVideo,
        ];
        for (token, action) in SNAP_BUILTINS.iter().zip(actions) {
            assert_eq!(builtin_action(token), Some(action), "{token}");
        }
        assert_eq!(builtin_action("snip_everything"), None);
    }

    fn tile(target: TileTarget) -> StartTile {
        StartTile {
            size: TileSize::Medium,
            label: "Pick colour".to_owned(),
            target: Some(target),
            locked: false,
            record: Some("tile.pick".to_owned()),
            label_from_app: false,
            default_name: None,
            target_path: None,
            appearance: Default::default(),
        }
    }

    /// Start with a quick command running "Pick colour" and one opening a
    /// file, `not_added` not added.
    fn start(items: Vec<StartItem>, not_added: ModuleSet) -> Start {
        let mut start = opened(items);
        let command = |id: &str, kind| StartCommand {
            target: TileTarget::Command(id.to_owned()),
            name: id.to_owned(),
            line: String::new(),
            kind,
            steps: 0,
            usable: true,
            search: None,
            path: None,
            app: None,
        };
        start.runs.commands.commands =
            vec![command("pick", CommandKind::Action(Some(QuickAction::PickColour))), command("notes", CommandKind::Open)];
        start.runs.commands.not_added = not_added;
        start
    }

    #[test]
    fn a_tile_of_a_module_not_added_says_which_and_leads_to_where_that_is_said() {
        let without = ModuleSet::NONE.with(Module::Hexpick);
        let builtin = tile(TileTarget::Builtin("pick_colour".to_owned()));
        let command = tile(TileTarget::Command("pick".to_owned()));
        let quick = StartAction::Run(StartRun::Quick(QuickAction::PickColour));
        for held in [&builtin, &command] {
            let mut start = start(vec![StartItem::Tile(held.clone())], without);
            assert_eq!(start.tile_lacks(held), Some(Module::Hexpick));
            assert_eq!(start.tile_tip(Target::Tile(0)), Some(vec!["Pick colour".to_owned(), "Hexpick is not added".to_owned()]));
            assert_eq!(start.activate_tile(held).action, quick, "nothing asked first, nothing remembered");
        }
        let mut whole = start(vec![StartItem::Tile(builtin.clone())], ModuleSet::NONE);
        assert_eq!((whole.tile_lacks(&builtin), whole.tile_lacks(&command)), (None, None));
        assert_eq!(whole.tile_tip(Target::Tile(0)), None, "the module is back: the tile as it was");
        assert_eq!(whole.activate_tile(&builtin).action, quick);
        assert!(matches!(whole.activate_tile(&command).action, StartAction::Run(StartRun::Command { .. })));
    }

    #[test]
    fn a_tile_that_needs_no_module_never_waits_for_one() {
        let mut start = start(Vec::new(), ModuleSet::ALL);
        for target in [
            TileTarget::Builtin("snip".to_owned()),
            TileTarget::Builtin("lock".to_owned()),
            TileTarget::Command("notes".to_owned()),
            TileTarget::Command("gone".to_owned()),
            TileTarget::Path("C:\\a".to_owned()),
        ] {
            assert_eq!(start.tile_lacks(&tile(target.clone())), None, "{target:?}");
        }
        assert_eq!(
            start.activate_tile(&tile(TileTarget::Builtin("snip".to_owned()))).action,
            StartAction::Run(StartRun::Quick(QuickAction::Snip)),
            "Windows' own opens"
        );
    }
}

