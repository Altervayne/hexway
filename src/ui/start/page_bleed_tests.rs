//! The grid's foot, drawn on a real device off screen and through the
//! pointer: on the last row a tab panel's well, its grip and its focus ring,
//! and a tile's focus ring, draw whole inside the page's bleed and nothing
//! of the page reaches the page bar; the grip answers only where the page
//! draws; the bleed stays off the page bar at every row count; an open
//! folder's panel stays above the page bar.

#[cfg(test)]
mod tests {
    use crate::config::PanelSide;
    use crate::render::theme::Palette;
    use crate::render::{LayerPainter, LogicalPoint, LogicalRect, RenderDevice};
    use crate::ui::start::drag::drag_harness::Harness;
    use crate::ui::start::geometry::{PAGE_BLEED, StartGeometry};
    use crate::ui::start::layers::{PAGE_KEYS, page_layer_bounds};
    use crate::ui::start::{START_SIZE, StartPainter, Target, start_size};

    /// The side of the square the page draws into: the whole frame.
    const SIDE: usize = 860;

    /// An 8 x 2 panel with one empty tab on the last two rows, and a medium
    /// tile beside it.
    const LAST_ROW: &str = "[page.p1]\norder = 1\n\
        [container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 10\nsize = 8x2\n\
        [tab.one]\nparent = container.c\norder = 1\nname = One\n\
        [tile.t]\nparent = page.p1\norder = 2\ncol = 10\nrow = 10\nsize = medium\ntarget = app:T!App\nlabel = T\n";

    /// The page's pixels, the frame's square at 96 DPI, premultiplied BGRA.
    fn page_pixels(harness: &mut Harness) -> Vec<u8> {
        let device = RenderDevice::new().expect("a render device");
        let palette = Palette::CORRIDOR;
        let mut painter = StartPainter { start: &mut harness.start, palette: &palette };
        let pixels = device.draw_pixels(SIDE as u32, 96, |context| painter.paint_layer(PAGE_KEYS[0], context));
        pixels.expect("drawn").bytes().to_vec()
    }

    fn pixel(pixels: &[u8], x: f32, y: f32) -> [u8; 4] {
        let at = (y as usize * SIDE + x as usize) * 4;
        [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
    }

    /// Whether the pixel is the accent's orange, near enough for blending.
    fn orange(pixel: [u8; 4]) -> bool {
        pixel[3] > 200 && pixel[2] > 200 && pixel[0] < 100
    }

    fn nothing_from(pixels: &[u8], row: usize) -> bool {
        pixels[row * SIDE * 4..].chunks(4).all(|pixel| pixel[3] == 0)
    }

    #[test]
    fn the_last_rows_well_grip_and_focus_rings_draw_whole_above_the_page_bar() {
        let geometry = StartGeometry::of(START_SIZE, PanelSide::Right);
        let clip = page_layer_bounds(geometry.body, geometry.column);
        assert!(clip.bottom <= geometry.bar.top, "the bleed stays off the page bar");
        let mut harness = Harness::new(LAST_ROW, true);
        let well = harness.start.strip_of(0).expect("the strip is measured").well;
        assert_eq!(well.bottom, geometry.body.bottom + 4.0);
        let middle = ((well.left + well.right) / 2.0).floor();

        // The grip strokes the well's corner, inside it, down to its foot.
        let pixels = page_pixels(&mut harness);
        let grip = pixel(&pixels, well.right - 18.0, well.bottom - 1.0);
        let fill = pixel(&pixels, well.right - 18.0, well.bottom - 8.0);
        assert!(grip[3] == 255 && grip[2] > fill[2] + 40, "the grip below the grid's foot: {grip:?}");
        // The page's dot on the gutter crossing at the well's foot is left
        // to the well, so nothing peeks out under its edge.
        assert_eq!(pixel(&pixels, well.left + 96.0, well.bottom)[3], 0, "no dot under the well");
        assert!(nothing_from(&pixels, clip.bottom as usize));

        // The panel's ring: 3 outside the well, 2 wide.
        harness.start.focus = Some(Target::Tile(0));
        let pixels = page_pixels(&mut harness);
        assert!(orange(pixel(&pixels, middle, well.bottom + 3.0)), "the panel's ring under its well");
        assert!(nothing_from(&pixels, clip.bottom as usize));

        // A last-row tile's ring.
        harness.start.focus = Some(Target::Tile(1));
        let tile = harness.start.item_places()[1].1;
        let pixels = page_pixels(&mut harness);
        assert!(orange(pixel(&pixels, (tile.left + tile.right) / 2.0, tile.bottom + 3.0)), "the tile's ring under it");
        assert!(nothing_from(&pixels, clip.bottom as usize));

        // The console's brackets, under the panel's corner.
        harness.start.style = crate::config::BarStyle::Console;
        harness.start.focus = Some(Target::Tile(0));
        let pixels = page_pixels(&mut harness);
        assert!(orange(pixel(&pixels, well.left + 2.0, well.bottom + 2.0)), "the bracket's foot");
        assert!(nothing_from(&pixels, clip.bottom as usize));
    }

    #[test]
    fn the_grip_answers_only_where_the_page_draws() {
        let harness = Harness::new(LAST_ROW, true);
        let well = harness.start.strip_of(0).expect("the strip is measured").well;
        let geometry = StartGeometry::of(START_SIZE, PanelSide::Right);
        let clip = page_layer_bounds(geometry.body, geometry.column);
        let grip = harness.start.hits.iter().find(|(_, hit)| *hit == Target::Grip(0)).map(|(bounds, _)| *bounds);
        let grip = grip.expect("edit mode's grip answers");
        assert_eq!(grip.bottom, clip.bottom, "cut where the page stops drawing");
        let inside = LogicalPoint { x: well.right - 2.0, y: well.bottom - 2.0 };
        assert_eq!(harness.start.hit_test(inside), Some(Target::Grip(0)));
        let below = LogicalPoint { x: well.right - 2.0, y: clip.bottom + 1.0 };
        assert_ne!(harness.start.hit_test(below), Some(Target::Grip(0)));
    }

    #[test]
    fn the_bleed_never_reaches_the_page_bar_at_any_row_count() {
        for rows in 1..=12 {
            for side in [PanelSide::Left, PanelSide::Right] {
                let geometry = StartGeometry::of(start_size(rows), side);
                let bleed = geometry.body.bottom + PAGE_BLEED;
                assert!(bleed <= geometry.bar.top, "{rows}: bleed {bleed}, page bar {}", geometry.bar.top);
            }
        }
    }

    #[test]
    fn an_open_folders_panel_stays_above_the_page_bar() {
        // A folder on the eighth row: its panel would fit under it only by
        // touching the page bar.
        let text = "[page.p1]\norder = 1\n\
            [folder.f]\nparent = page.p1\norder = 1\ncol = 0\nrow = 7\nsize = medium\nname = Box\n\
            [tile.a]\nparent = folder.f\norder = 1\nsize = medium\ntarget = app:A!App\nlabel = A\n\
            [tile.b]\nparent = folder.f\norder = 2\nsize = medium\ntarget = app:B!App\nlabel = B\n";
        let mut harness = Harness::new(text, false);
        harness.start.open_folder(0);
        let bar = StartGeometry::of(START_SIZE, PanelSide::Right).bar;
        let panel: LogicalRect = harness.start.folder_panel_rect().expect("the panel shows");
        assert!(panel.bottom <= bar.top - 8.0, "{panel:?}");
        let tile = harness.start.item_places()[0].1;
        assert!(panel.bottom <= tile.top, "it opens above the folder");
    }
}
