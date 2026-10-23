//! Whom the picker picks for: a tile, an app wherever Hexway shows it, a
//! hive, or the person's picture in Start's side panel (`account_subject`). A
//! tile that opens an app or a program can pick for that app everywhere in
//! place of itself; the app's choice is one edit of Start's history, as a
//! tile's is, its Reset brings the app's own icon back, and a picture there
//! always sits in the icon box.

// -- Crate Imports --
use super::{ImagePicker, NOWHERE, PickStatus, PickerTab};
use crate::config::{
    AppIconTarget, IconMode, LayoutEdit, StartTile, TileAppearance, TileIcon, TileSize, TileTarget,
    app_icon_for,
};
use crate::ui::start::app_faces::target_of;
use crate::ui::start::drag::Spot;
use crate::ui::start::{Start, StartAction, StartOutcome};

/// What the open picker picks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui::start) enum PickerSubject {
    /// A tile, by its place: on the page or in the tab a panel shows, and in
    /// a folder there when it is in one.
    Tile {
        spot: Spot,
        folder_index: Option<usize>,
    },
    /// An app or a program, with its name.
    App { target: AppIconTarget, name: String },
    /// A hive, by id, with its name and the look it shows now.
    Hive {
        id: String,
        name: String,
        look: TileAppearance,
    },
    /// The picture Start shows for the person, and the look it shows now.
    Account { look: TileAppearance },
}

impl Start {
    /// Open the picker for the app or program `target`, named `name`: what
    /// it picks shows for that app wherever Hexway shows it.
    pub fn open_app_picker(&mut self, target: AppIconTarget, name: String) -> StartOutcome {
        let original = self.app_look(&target);
        let tab = match original.icon {
            Some(TileIcon::Image(_)) => PickerTab::Image,
            _ => PickerTab::Glyphs,
        };
        self.close_menu();
        self.picker.open = Some(ImagePicker {
            subject: PickerSubject::App { target, name },
            everywhere: true,
            original,
            original_app: None,
            tab,
            status: PickStatus::Idle,
            transient: None,
            drag: None,
            stage_fit: NOWHERE,
            zoom_track: NOWHERE,
        });
        self.motion.menu_changed();
        StartOutcome::redraw(true)
    }

    /// Open the picker for the hive `id`, named `name` and showing `look`:
    /// what it picks shows on the hive's button.
    pub fn open_hive_picker(&mut self, id: String, name: String, look: TileAppearance) -> StartOutcome {
        let tab = match look.icon {
            Some(TileIcon::Image(_)) => PickerTab::Image,
            _ => PickerTab::Glyphs,
        };
        self.close_menu();
        self.picker.open = Some(ImagePicker {
            subject: PickerSubject::Hive {
                id,
                name,
                look: look.clone(),
            },
            everywhere: false,
            original: look,
            original_app: None,
            tab,
            status: PickStatus::Idle,
            transient: None,
            drag: None,
            stage_fit: NOWHERE,
            zoom_track: NOWHERE,
        });
        self.motion.menu_changed();
        StartOutcome::redraw(true)
    }

    /// The app the picker could pick for everywhere: the one it picks for,
    /// or the one its tile opens.
    pub(super) fn picker_target(&self) -> Option<AppIconTarget> {
        match &self.picker.open.as_ref()?.subject {
            PickerSubject::App { target, .. } => Some(target.clone()),
            PickerSubject::Tile { .. } => target_of(self.picker_tile()?.target.as_ref()),
            PickerSubject::Hive { .. } | PickerSubject::Account { .. } => None,
        }
    }

    /// The edit `look` makes on a hive's picker, the look kept to show it
    /// until the hive is drawn again.
    pub(super) fn hive_icon_edit(&mut self, look: &TileAppearance) -> Option<StartOutcome> {
        let Some(PickerSubject::Hive { id, look: shown, .. }) =
            self.picker.open.as_mut().map(|picker| &mut picker.subject)
        else {
            return None;
        };
        *shown = TileAppearance {
            mode: IconMode::Icon,
            ..look.clone()
        };
        let icon = look.icon.clone().map(|icon| (icon, look.shape));
        let hive = id.clone();
        Some(StartOutcome::action(StartAction::HiveIcon { hive, icon }))
    }

    /// Whether the picker offers to pick for its tile's app everywhere.
    pub(super) fn scope_offered(&self) -> bool {
        let Some(picker) = self.picker.open.as_ref() else {
            return false;
        };
        matches!(picker.subject, PickerSubject::Tile { .. }) && self.picker_target().is_some()
    }

    /// The look the app's chosen icon makes, or none chosen.
    pub(super) fn app_look(&self, target: &AppIconTarget) -> TileAppearance {
        match app_icon_for(&self.layout.app_icons, target) {
            Some(held) => TileAppearance {
                icon: Some(held.icon.clone()),
                shape: held.shape,
                from_app: true,
                ..TileAppearance::default()
            },
            None => TileAppearance::default(),
        }
    }

    /// The tile a hive's picker shows: the hive at medium size, in its look.
    pub(super) fn hive_tile(name: &str, look: &TileAppearance) -> StartTile {
        StartTile {
            size: TileSize::Medium,
            label: name.to_owned(),
            target: None,
            locked: false,
            record: None,
            label_from_app: false,
            default_name: None,
            target_path: None,
            appearance: look.clone(),
        }
    }

    /// The tile an app's picker shows: the app at medium size, in its look.
    pub(super) fn app_tile(&self, target: &AppIconTarget, name: &str) -> StartTile {
        StartTile {
            size: TileSize::Medium,
            label: name.to_owned(),
            target: Some(match target {
                AppIconTarget::App(name) => TileTarget::App(name.clone()),
                AppIconTarget::Path(path) => TileTarget::Path(path.clone()),
            }),
            locked: false,
            record: None,
            label_from_app: false,
            default_name: None,
            target_path: None,
            appearance: self.app_look(target),
        }
    }

    /// The edit `look` makes when the picker picks for the app everywhere.
    pub(super) fn app_icon_edit(&self, look: &TileAppearance) -> Option<StartOutcome> {
        let picker = self.picker.open.as_ref()?;
        if !picker.everywhere {
            return None;
        }
        let target = self.picker_target()?;
        let name = self.picker_tile().map(|tile| tile.label).unwrap_or_default();
        let icon = look.icon.clone().map(|icon| (icon, look.shape));
        Some(StartOutcome::action(StartAction::Edit(LayoutEdit::SetAppIcon {
            target,
            icon,
            name,
        })))
    }

    /// The look the picker shows for the app everywhere: a picture always in
    /// the icon box.
    pub(super) fn everywhere_look(&self) -> Option<TileAppearance> {
        let target = self.picker_target()?;
        let mut look = self.app_look(&target);
        look.mode = IconMode::Icon;
        Some(look)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::PickerHit;
    use crate::config::{AppIconTarget, LayoutEdit, StartItem, StartTile, TileIcon, TileSize, TileTarget};
    use crate::ui::start::StartAction;
    use crate::ui::start::drag::Spot;
    use crate::ui::start::start_tests::opened;

    fn code_tile() -> StartItem {
        StartItem::Tile(StartTile {
            size: TileSize::Medium,
            label: "Code".to_owned(),
            target: Some(TileTarget::App("Pkg!Code".to_owned())),
            locked: false,
            record: Some("tile.t1".to_owned()),
            label_from_app: false,
            default_name: None,
            target_path: None,
            appearance: Default::default(),
        })
    }

    #[test]
    fn a_pick_for_everywhere_is_the_apps_icon_and_one_for_the_tile_is_the_tiles() {
        let mut start = opened(vec![code_tile()]);
        start.open_picker(Spot::page(0), None);
        assert!(start.scope_offered());
        let tile = start.picker_click(PickerHit::Glyph(0));
        assert!(matches!(tile.action, StartAction::Edit(LayoutEdit::SetAppearance { .. })));
        start.picker_click(PickerHit::Scope(true));
        let everywhere = start.picker_click(PickerHit::Glyph(1));
        let StartAction::Edit(LayoutEdit::SetAppIcon { target, icon, name }) = everywhere.action else {
            panic!("an app icon edit");
        };
        assert_eq!(target, AppIconTarget::App("Pkg!Code".to_owned()));
        assert!(matches!(icon, Some((TileIcon::Glyph(_), _))));
        assert_eq!(name, "Code");
    }

    #[test]
    fn an_apps_picker_offers_no_scope_and_always_picks_everywhere() {
        let mut start = opened(Vec::new());
        start.open_app_picker(AppIconTarget::Path("C:/x.exe".to_owned()), "X".to_owned());
        assert!(!start.scope_offered());
        let picked = start.picker_click(PickerHit::Letters);
        assert!(matches!(
            picked.action,
            StartAction::Edit(LayoutEdit::SetAppIcon { icon: Some((TileIcon::Letters(_), _)), .. })
        ));
    }
}
