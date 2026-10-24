//! The grid's foot, drawn on a real device off screen and through the
//! pointer: on the last row a tab panel's well, its grip and its focus ring,
//! and a tile's focus ring, draw whole inside the page's bleed and nothing
//! of the page reaches the page bar; the grip answers only where the page
//! draws; the bleed stays off the page bar at every row count; an open
//! folder's panel stays above the page bar, and draws its edge tiles' focus
//! rings whole on every side at every scale, scrolled or not, and none of a
//! focused tile out of view; a search cleared by any key paints the page
//! again as it shows, though it was painted empty under the results.

#[cfg(test)]
mod tests {
    use crate::config::PanelSide;
    use crate::render::theme::Palette;
    use crate::render::{LayerPainter, LogicalPoint, LogicalRect, RenderDevice};
    use crate::ui::start::drag::drag_harness::Harness;
    use crate::ui::start::folder_panel::FOLDER_BODY_TOP;
    use crate::ui::start::geometry::{PAGE_BLEED, StartGeometry};
    use crate::ui::start::layers::{PAGE_KEYS, page_layer_bounds};
    use crate::ui::start::layers_arrange::OVERLAY_KEY;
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

    /// A group of `count` medium tiles on the first cell of the page.
    fn group_of(count: usize) -> String {
        let mut text = String::from(
            "[page.p1]\norder = 1\n[folder.f]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = medium\nname = Box\n",
        );
        for index in 0..count {
            text.push_str(&format!(
                "[tile.g{index}]\nparent = folder.f\norder = {}\nsize = medium\ntarget = app:G{index}!App\nlabel = G{index}\n",
                index + 1
            ));
        }
        text
    }

    /// The open group's layer drawn at `dpi` into a square wide enough for
    /// Start at that scale, its side in pixels, and the scale.
    fn panel_pixels(harness: &mut Harness, dpi: u32) -> (Vec<u8>, usize, f32) {
        let scale = dpi as f32 / 96.0;
        let side = (SIDE as f32 * scale).ceil() as usize;
        let device = RenderDevice::new().expect("a render device");
        let palette = Palette::CORRIDOR;
        let mut painter = StartPainter { start: &mut harness.start, palette: &palette };
        let pixels = device.draw_pixels(side as u32, dpi, |context| painter.paint_layer(OVERLAY_KEY, context));
        (pixels.expect("drawn").bytes().to_vec(), side, scale)
    }

    /// Whether the pixel under the DIP point `(x, y)`, or one beside it, is
    /// the accent's orange: a stroke at a fractional scale lands on whole
    /// pixels near its place.
    fn orange_at(drawn: &(Vec<u8>, usize, f32), x: f32, y: f32) -> bool {
        let (pixels, side, scale) = drawn;
        let (column, row) = ((x * scale) as usize, (y * scale) as usize);
        (row - 1..=row + 1).any(|row| {
            (column - 1..=column + 1).any(|column| {
                let at = (row * side + column) * 4;
                orange([pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]])
            })
        })
    }

    #[test]
    fn an_open_groups_edge_tiles_draw_their_focus_rings_whole_at_every_scale() {
        // Two rows: the first full, the second holding one tile.
        let mut harness = Harness::new(&group_of(5), false);
        harness.start.open_folder(0);
        harness.refresh_hits();
        let body = harness.start.folder_body_rect().expect("the panel shows");
        let panel = harness.start.folder_panel_rect().expect("the panel shows");
        for dpi in [96, 120, 144, 168] {
            for style in [crate::config::BarStyle::Premium, crate::config::BarStyle::Console] {
                harness.start.style = style;
                // The first row's last tile: its ring's top and right.
                harness.start.focus = Some(Target::FolderItem(3));
                let tile = harness.start.folder_item_rect(3).expect("in view");
                let drawn = panel_pixels(&mut harness, dpi);
                let (top, right) = match style {
                    crate::config::BarStyle::Premium => (
                        orange_at(&drawn, (tile.left + tile.right) / 2.0, tile.top - 3.0),
                        orange_at(&drawn, tile.right + 3.0, (tile.top + tile.bottom) / 2.0),
                    ),
                    crate::config::BarStyle::Console => (
                        orange_at(&drawn, tile.right - 2.0, tile.top - 2.0),
                        orange_at(&drawn, tile.right + 2.0, tile.top + 2.0),
                    ),
                };
                assert!(top, "the first row's ring at its top, {style:?} at {dpi}");
                assert!(right, "the last column's ring at its right, {style:?} at {dpi}");
                // The last row's first tile: its ring's bottom and left.
                harness.start.focus = Some(Target::FolderItem(4));
                let tile = harness.start.folder_item_rect(4).expect("in view");
                let drawn = panel_pixels(&mut harness, dpi);
                let (bottom, left) = match style {
                    crate::config::BarStyle::Premium => (
                        orange_at(&drawn, (tile.left + tile.right) / 2.0, tile.bottom + 3.0),
                        orange_at(&drawn, tile.left - 3.0, (tile.top + tile.bottom) / 2.0),
                    ),
                    crate::config::BarStyle::Console => (
                        orange_at(&drawn, tile.left + 2.0, tile.bottom + 2.0),
                        orange_at(&drawn, tile.left - 2.0, tile.bottom - 2.0),
                    ),
                };
                assert!(bottom, "the last row's ring at its foot, {style:?} at {dpi}");
                assert!(left, "the first column's ring at its left, {style:?} at {dpi}");
            }
        }
        // The rings stay on the panel: the clip is its width, the page's bleed
        // round the rows, under its header.
        assert!(body.left == panel.left && body.right == panel.right);
        assert_eq!(body.top, panel.top + FOLDER_BODY_TOP - PAGE_BLEED);
        let last_row = harness.start.folder_item_rect(4).expect("in view");
        assert_eq!(body.bottom, last_row.bottom + PAGE_BLEED);
        assert!(body.top >= panel.top + 40.0 && body.bottom <= panel.bottom, "{body:?} in {panel:?}");
    }

    /// Whether no pixel strictly inside the DIP band from `top` to `bottom`,
    /// across `left` to `right`, is the accent's orange.
    fn no_orange_in(drawn: &(Vec<u8>, usize, f32), (left, right): (f32, f32), (top, bottom): (f32, f32)) -> bool {
        let (pixels, side, scale) = drawn;
        let rows = (top * scale).ceil() as usize + 1..(bottom * scale).floor() as usize - 1;
        let columns = (left * scale).ceil() as usize..(right * scale).floor() as usize;
        rows.into_iter().all(|row| {
            columns.clone().all(|column| {
                let at = (row * side + column) * 4;
                !orange([pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]])
            })
        })
    }

    #[test]
    fn a_focused_tile_out_of_view_draws_no_ring_in_the_bleed_above_or_below() {
        // Four rows, three in view: the fourth hidden below.
        let mut harness = Harness::new(&group_of(16), false);
        harness.start.open_folder(0);
        harness.refresh_hits();
        let panel = harness.start.folder_panel_rect().expect("the panel shows");
        let across = (panel.left, panel.right);
        harness.start.focus = Some(Target::FolderItem(12));
        let body = harness.start.folder_body_rect().expect("the panel shows");
        let below = (body.bottom - PAGE_BLEED, body.bottom);
        // Scrolled a row down: the first row hidden above.
        let mut scrolled = Harness::new(&group_of(16), false);
        scrolled.start.open_folder(0);
        scrolled.start.scroll_folder(-120);
        scrolled.refresh_hits();
        scrolled.start.focus = Some(Target::FolderItem(0));
        let body = scrolled.start.folder_body_rect().expect("the panel shows");
        let above = (body.top, body.top + PAGE_BLEED);
        for dpi in [96, 144] {
            let drawn = panel_pixels(&mut scrolled, dpi);
            assert!(no_orange_in(&drawn, across, above), "above the rows at {dpi}");
            let drawn = panel_pixels(&mut harness, dpi);
            assert!(no_orange_in(&drawn, across, below), "below the rows at {dpi}");
        }
        assert_eq!(scrolled.start.arrange.folder.map(|open| open.scroll), Some(96.0), "the focus moves nothing");
        // An arrow from the hidden tile brings the next one into view.
        let outcome = scrolled.start.on_key_at(
            crate::ui::start::StartKeyEvent::Pressed {
                key: crate::ui::start::StartKey::Right,
                modifiers: Default::default(),
                repeat: false,
            },
            scrolled.now,
        );
        scrolled.apply(outcome);
        assert_eq!(scrolled.start.focus, Some(Target::FolderItem(1)));
        assert_eq!(scrolled.start.arrange.folder.map(|open| open.scroll), Some(0.0), "scrolled back into view");
        let shown = scrolled.start.folder_item_rect(1).expect("in view");
        let drawn = panel_pixels(&mut scrolled, 96);
        assert!(orange_at(&drawn, (shown.left + shown.right) / 2.0, shown.top - 3.0), "and its ring shows");
    }

    #[test]
    fn a_scrolled_group_draws_its_first_row_in_view_whole_and_nothing_of_the_row_above() {
        // Four rows, three in view, scrolled a row down.
        let mut harness = Harness::new(&group_of(16), false);
        harness.start.open_folder(0);
        harness.start.scroll_folder(-120);
        harness.refresh_hits();
        harness.start.focus = Some(Target::FolderItem(4));
        let shown = harness.start.folder_item_rect(4).expect("the second row");
        let gone = harness.start.folder_item_rect(0).expect("the first row");
        let body = harness.start.folder_body_rect().expect("the panel shows");
        for dpi in [96, 144] {
            let drawn = panel_pixels(&mut harness, dpi);
            assert!(orange_at(&drawn, (shown.left + shown.right) / 2.0, shown.top - 3.0), "at {dpi}");
        }
        assert_eq!(gone.bottom, body.top, "the row above ends where the clip begins");
        // Only the rows in view answer the pointer.
        let answers = |index| harness.start.hits.iter().any(|(_, hit)| *hit == Target::FolderItem(index));
        assert!(!answers(0) && answers(4) && answers(15));
    }

    /// The page layer of the scene `harness` builds now.
    fn page_layer(harness: &mut Harness) -> crate::render::LayerSpec {
        let scene = harness.start.build_scene(&Palette::CORRIDOR);
        let key = PAGE_KEYS[harness.start.motion.page_slot];
        *scene.layers.iter().find(|layer| layer.key == key).expect("the page layer")
    }

    #[test]
    fn a_search_cleared_by_any_key_paints_the_page_again_and_shows_it() {
        use crate::render::MotionScale;
        use crate::ui::start::start_tests::press;
        use crate::ui::start::{StartKey, StartKeyEvent};
        let character = |harness: &mut Harness, text: &str| {
            for typed in text.chars() {
                harness.start.on_key(StartKeyEvent::Character(typed));
            }
        };
        let backspaces = |harness: &mut Harness| {
            while !harness.start.query.text().is_empty() {
                harness.start.on_key(press(StartKey::Backspace, false));
            }
        };
        let clear = |harness: &mut Harness, by_selection: bool| {
            if !by_selection {
                return backspaces(harness);
            }
            harness.start.on_key(press(StartKey::SelectAll, false));
            harness.start.on_key(press(StartKey::Delete, false));
        };
        for scale in [MotionScale::Full, MotionScale::Off] {
            for (way, by_selection) in [("backspace", false), ("select all, delete", true)] {
                let mut harness = Harness::new(LAST_ROW, false);
                harness.start.motion.scale = scale;
                assert_eq!(page_layer(&mut harness).opacity, 1.0);
                character(&mut harness, "ter");
                assert_eq!(page_layer(&mut harness).opacity, 0.0, "{way}: results over the page");
                // An icon arriving for a result paints the hidden page, empty.
                harness.start.icons_arrived();
                assert!(page_layer(&mut harness).dirty);
                assert!(nothing_from(&page_pixels(&mut harness), 0), "{way}: the page paints empty under results");
                clear(&mut harness, by_selection);
                assert!(harness.start.query.text().is_empty(), "{way}");
                let back = page_layer(&mut harness);
                assert_eq!((back.opacity, back.dirty), (1.0, true), "{way} {scale:?}: the page paints again as it shows");
                let tile = harness.start.item_places()[1].1;
                let drawn = pixel(&page_pixels(&mut harness), (tile.left + tile.right) / 2.0, (tile.top + tile.bottom) / 2.0);
                assert!(drawn[3] > 0, "{way}: the tile draws: {drawn:?}");
                assert!(!page_layer(&mut harness).dirty, "{way}: once");
            }
        }
        // All apps paints the page empty too, and back from it the page
        // paints again.
        let mut harness = Harness::new(LAST_ROW, false);
        page_layer(&mut harness);
        harness.start.open_all_apps();
        page_layer(&mut harness);
        harness.start.icons_arrived();
        assert!(page_layer(&mut harness).dirty);
        assert!(nothing_from(&page_pixels(&mut harness), 0), "the page paints empty under All apps");
        // However All apps goes, not only through its own close.
        harness.start.arrange.all_apps = None;
        let back = page_layer(&mut harness);
        assert_eq!((back.opacity, back.dirty), (1.0, true), "back from All apps, the page paints again");

        // Typed and cleared before a scene was built: the page never hid.
        let mut harness = Harness::new(LAST_ROW, false);
        page_layer(&mut harness);
        character(&mut harness, "t");
        backspaces(&mut harness);
        assert_eq!(page_layer(&mut harness).opacity, 1.0);
    }
}
