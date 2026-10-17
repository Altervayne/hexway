//! The image picker, inside Start over the dimmed page: a tile's own icon or
//! picture. Its tabs are Glyphs (Hexway's glyphs, bare or on an object-colour
//! plate, or letters), Image (the system's Open dialog, then the picture in
//! the icon box under a mask, or filling the tile around a focal point at a
//! zoom), and Recent (the pictures picked lately). Every choice applies at
//! once as one undoable layout edit; a drag on the crop stage or the zoom is
//! one edit when it ends. Esc puts back what the tile had when the picker
//! opened; Done or Enter keeps what it has now. It can pick for an app
//! everywhere Hexway shows it as well (`subject`).

pub(super) use draw::PICKER_KEY;

// Submodules.
mod account_subject;
mod applying;
mod controls;
mod crop;
mod draw;
mod image_tab;
mod input;
mod subject;
mod tabs;
mod zoom_row;

pub(super) use subject::PickerSubject;
pub(in crate::ui) use crop::{CropDrag, STAGE_HEIGHT, STAGE_WIDTH, box_frame, dragged_focus, letterbox, zoom_at};

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{Start, StartOutcome};
use crate::config::{IconMode, IconShape, StartItem, StartTile, TileAppearance, TileIcon, TileSize};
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
    /// Pick for this tile, or for its app everywhere.
    Scope(bool),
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
    pub(super) subject: PickerSubject,
    /// It picks for the app everywhere, not for its tile alone.
    pub(super) everywhere: bool,
    /// What the tile had when the picker opened, for Esc, and what its app
    /// had.
    pub(super) original: TileAppearance,
    pub(super) original_app: Option<TileAppearance>,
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
        let everywhere = tile.appearance.from_app;
        let original_app = super::app_faces::target_of(tile.target.as_ref())
            .map(|target| self.app_look(&target));
        let original = match tile.appearance.from_app {
            true => TileAppearance::default(),
            false => tile.appearance.clone(),
        };
        self.close_menu();
        self.picker.open = Some(ImagePicker {
            subject: PickerSubject::Tile {
                index,
                folder_index,
            },
            everywhere,
            original,
            original_app,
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

    /// The tile the open picker is for, as the layout has it now: an app's
    /// as its own medium tile.
    pub(super) fn picker_tile(&self) -> Option<StartTile> {
        match &self.picker.open.as_ref()?.subject {
            PickerSubject::Tile {
                index,
                folder_index,
            } => self.picker_tile_at(*index, *folder_index),
            PickerSubject::App { target, name } => Some(self.app_tile(target, name)),
            PickerSubject::Hive { name, look, .. } => Some(Start::hive_tile(name, look)),
            PickerSubject::Account { look, .. } => Some(Start::hive_tile("", look)),
        }
    }

    /// The look the picker shows: a drag's, else the app's when it picks for
    /// the app everywhere, else the tile's.
    pub(super) fn picker_look(&self) -> Option<TileAppearance> {
        let picker = self.picker.open.as_ref()?;
        match &picker.transient {
            Some(look) => Some(look.clone()),
            None if picker.everywhere => self.everywhere_look(),
            None => self.picker_tile().map(|tile| tile.appearance),
        }
    }

    /// The size the tile shows at.
    pub(super) fn picker_size(&self) -> TileSize {
        self.picker_tile()
            .map_or(TileSize::Medium, |tile| tile.size)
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
                        _ if self.picking_for_account() => IconMode::Fill,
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
