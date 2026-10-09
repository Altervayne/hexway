//! The image picker, inside Start over the dimmed page: a tile's own icon or
//! picture. Its tabs are Glyphs (Hexway's glyphs, bare or on an object-colour
//! plate, or letters), Image (the system's Open dialog, then the picture in
//! the icon box under a mask, or filling the tile around a focal point at a
//! zoom), and Recent (the pictures picked lately). Every choice applies at
//! once as one undoable layout edit; a drag on the crop stage or the zoom is
//! one edit when it ends. Esc puts back what the tile had when the picker
//! opened; Done or Enter keeps what it has now.

pub(super) use draw::PICKER_KEY;

// Submodules.
mod controls;
mod crop;
mod draw;
mod image_tab;
mod input;
mod tabs;

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{Start, StartAction, StartOutcome};
use crate::config::{
    IconMode, IconShape, LayoutEdit, StartItem, StartTile, TileAppearance, TileIcon, TileSize,
};
use crate::locale::TextKey;
use crate::render::LogicalRect;
use super::start_menu_copy::{TAB_GLYPHS, TAB_IMAGE, TAB_RECENT};

/// The picker's tabs, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PickerTab {
    Glyphs,
    Image,
    Recent,
}

impl PickerTab {
    pub(super) const ALL: [PickerTab; 3] = [PickerTab::Glyphs, PickerTab::Image, PickerTab::Recent];

    pub(super) fn label(self) -> TextKey {
        match self {
            PickerTab::Glyphs => TAB_GLYPHS,
            PickerTab::Image => TAB_IMAGE,
            PickerTab::Recent => TAB_RECENT,
        }
    }
}

/// What the picker's controls are, for the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PickerHit {
    Tab(usize),
    Glyph(usize),
    /// A plate colour; 0 is no plate.
    Plate(usize),
    Letters,
    Choose,
    Mode(IconMode),
    Shape(IconShape),
    Stage,
    Zoom,
    Recenter,
    Remove,
    Recent(usize),
    Reset,
    Done,
    Panel,
    Scrim,
}

/// What the Image tab says while a picture is on its way, or why one was
/// refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PickStatus {
    Idle,
    Preparing,
    Refused(String),
}

/// An open picker.
#[derive(Clone, Debug)]
pub(super) struct ImagePicker {
    /// The tile, by its place: on the page, and in a folder when it is in one.
    pub(super) index: usize,
    pub(super) folder_index: Option<usize>,
    /// What the tile had when the picker opened, for Esc.
    pub(super) original: TileAppearance,
    pub(super) tab: PickerTab,
    pub(super) status: PickStatus,
    /// A drag on the crop stage or the zoom: the look it shows until it ends.
    pub(super) transient: Option<TileAppearance>,
    pub(super) drag: Option<crop::CropDrag>,
    /// Where the letterboxed picture and the zoom track were drawn last.
    pub(super) stage_fit: LogicalRect,
    pub(super) zoom_track: LogicalRect,
}

/// The picker and what it remembers between opens.
#[derive(Debug, Default)]
pub(super) struct PickerState {
    pub(super) open: Option<ImagePicker>,
    /// The pictures picked lately, newest first.
    pub(super) recent: Vec<String>,
}

const RECENT_KEPT: usize = 16;

const NOWHERE: LogicalRect = LogicalRect {
    left: 0.0,
    top: 0.0,
    right: 0.0,
    bottom: 0.0,
};

impl Start {
    /// Open the picker for the tile at `index` on the page (or `inner` in the
    /// open folder).
    pub(in crate::ui::start) fn open_picker(
        &mut self,
        index: usize,
        folder_index: Option<usize>,
    ) -> StartOutcome {
        let Some(tile) = self.picker_tile_at(index, folder_index) else {
            return StartOutcome::unchanged();
        };
        let tab = match tile.appearance.icon {
            Some(TileIcon::Image(_)) => PickerTab::Image,
            _ => PickerTab::Glyphs,
        };
        self.close_menu();
        self.picker.open = Some(ImagePicker {
            index,
            folder_index,
            original: tile.appearance.clone(),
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

    /// The tile a place names now.
    fn picker_tile_at(&self, index: usize, folder_index: Option<usize>) -> Option<StartTile> {
        match (self.current_items().get(index)?, folder_index) {
            (StartItem::Tile(tile), None) => Some(tile.clone()),
            (StartItem::Folder { tiles, .. }, Some(inner)) => tiles.get(inner).cloned(),
            _ => None,
        }
    }

    /// The tile the open picker is for, as the layout has it now.
    pub(super) fn picker_tile(&self) -> Option<StartTile> {
        let picker = self.picker.open.as_ref()?;
        self.picker_tile_at(picker.index, picker.folder_index)
    }

    /// The look the picker shows: a drag's, else the tile's.
    pub(super) fn picker_look(&self) -> Option<TileAppearance> {
        let picker = self.picker.open.as_ref()?;
        match &picker.transient {
            Some(look) => Some(look.clone()),
            None => self.picker_tile().map(|tile| tile.appearance),
        }
    }

    /// The size the tile shows at.
    pub(super) fn picker_size(&self) -> TileSize {
        self.picker_tile()
            .map_or(TileSize::Medium, |tile| tile.size)
    }

    /// Apply `look` to the tile as one edit.
    pub(super) fn apply_look(&mut self, look: TileAppearance) -> StartOutcome {
        let Some(picker) = self.picker.open.as_mut() else {
            return StartOutcome::unchanged();
        };
        picker.transient = None;
        let (index, folder_index) = (picker.index, picker.folder_index);
        let Some(item) = self.address_of(index, folder_index) else {
            return StartOutcome::unchanged();
        };
        self.motion.menu_repaint();
        StartOutcome::action(StartAction::Edit(LayoutEdit::SetAppearance {
            item,
            appearance: look,
        }))
    }

    /// Close the picker, keeping what the tile has.
    pub(super) fn close_picker(&mut self) -> StartOutcome {
        self.picker.open = None;
        self.motion.menu_changed();
        StartOutcome::redraw(true)
    }

    /// Esc: put back what the tile had, and close.
    pub(super) fn cancel_picker(&mut self) -> StartOutcome {
        let original = self
            .picker
            .open
            .as_ref()
            .map(|picker| picker.original.clone());
        let unchanged =
            original.as_ref() == self.picker_tile().map(|tile| tile.appearance).as_ref();
        let outcome = match original {
            Some(look) if !unchanged => self.apply_look(look),
            _ => StartOutcome::redraw(true),
        };
        self.picker.open = None;
        self.motion.menu_changed();
        outcome
    }

    /// The system's Open dialog is about to ask for a picture.
    pub(super) fn choose_picture(&mut self) -> StartOutcome {
        if let Some(picker) = self.picker.open.as_mut() {
            picker.status = PickStatus::Idle;
        }
        StartOutcome::action(StartAction::PickPicture)
    }

    /// Whether the picker's tile is large, so a picture filling it is stored
    /// at the larger size.
    pub fn picker_wants_large(&self) -> bool {
        self.picker.open.is_some() && self.picker_size() == TileSize::Large
    }

    /// A picture was picked and is being prepared.
    pub fn picture_preparing(&mut self) -> bool {
        match self.picker.open.as_mut() {
            Some(picker) => {
                picker.status = PickStatus::Preparing;
                picker.tab = PickerTab::Image;
                self.motion.menu_repaint();
                true
            }
            None => false,
        }
    }

    /// The picked picture is stored as `name`, or was refused for `reason`.
    /// A stored one goes on the tile: filling a wide or large tile, in the
    /// icon box of a smaller one.
    pub fn picture_imported(
        &mut self,
        imported: Result<String, String>,
        _now: Instant,
    ) -> StartOutcome {
        let size = self.picker_size();
        let Some(picker) = self.picker.open.as_mut() else {
            return StartOutcome::unchanged();
        };
        match imported {
            Ok(name) => {
                picker.status = PickStatus::Idle;
                self.picker.recent.retain(|recent| *recent != name);
                self.picker.recent.insert(0, name.clone());
                self.picker.recent.truncate(RECENT_KEPT);
                let mut look = self.picker_look().unwrap_or_default();
                let had_picture = matches!(look.icon, Some(TileIcon::Image(_)));
                look.icon = Some(TileIcon::Image(name));
                if !had_picture {
                    look.mode = match size {
                        TileSize::Wide | TileSize::Large => IconMode::Fill,
                        _ => IconMode::Icon,
                    };
                    look.focus = (50, 50);
                    look.zoom = 100;
                }
                self.apply_look(look)
            }
            Err(reason) => {
                picker.status = PickStatus::Refused(reason);
                self.motion.menu_repaint();
                StartOutcome::redraw(true)
            }
        }
    }
}
