//! The sizes the dock asks its icons at. Whether an icon has a plate of its
//! own shows only once it is here, so each is asked for twice: filling its
//! tile, and at the size it stands at on the neutral plate.

// -- Crate Imports --
use super::lay::lay_out;
use super::metrics::{IconStep, tile_rect};
use crate::render::LogicalRect;
use crate::ui::bar::Bar;
use crate::ui::bar::layout::Zone;

impl Bar {
    /// The icons' sides the row needs for the list as it stands now, which
    /// the next frame lays out: at its step, or at every step before the
    /// first frame, while the dock's length is not known.
    pub(in crate::ui::bar) fn dock_icon_sides(&self) -> Vec<f32> {
        let steps = if self.bar_size.width > 0.0 {
            let layout = lay_out(&self.spec, self.bar_size, &self.modules_for(Zone::Start), &self.window_list_input());
            vec![layout.dock_plate().map_or(IconStep::default(), |(_, step)| step)]
        } else {
            IconStep::ALL.to_vec()
        };
        steps.into_iter().flat_map(|step| [step.icon(), step.standing_icon()]).collect()
    }

    /// The box the Start button's picture is made for, its element drawn at
    /// `visual`: on the dock its tile.
    pub(in crate::ui::bar) fn start_picture_box(&self, visual: LogicalRect) -> LogicalRect {
        self.layout.dock_plate().map_or(visual, |(_, step)| tile_rect(visual, step))
    }
}
