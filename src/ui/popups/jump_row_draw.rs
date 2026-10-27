//! A jump list in a window button's menu, in the app's well: a recessed
//! plate of the base surface under the app's rows, the menu's own rows left
//! on the panel's glass. The header opens it with the app's icon, from its
//! button, and its name as the app writes it. A heading is a caption over
//! its section in the lower 20 DIPs of its row, 8 DIPs in, in the secondary
//! text colour and never the accent; Console's in its capitals.

// -- Crate Imports --
use super::flyout::WindowFlyout;
use super::flyout_kind::JUMP_ROW;
use super::row_boxes::well_rows;
use super::rows::{BLOCK_GAP, CATEGORY_ROW, JUMP_HEADER_ROW, WELL_INSET};
use crate::config::BarStyle;
use crate::jump::SectionHeights;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::copy::console_upper;
use crate::ui::start::{IconOf, icon_key};

/// The heading's inset, and the height its words sit in at the row's foot.
const INSET: f32 = 8.0;
const TEXT_HEIGHT: f32 = 20.0;
/// The header's icon, `INSET` in; its name follows in the label column.
const ICON_SIDE: f32 = 16.0;
/// The well's corner.
const WELL_RADIUS: f32 = 8.0;

/// A jump list's rows, so a menu is fitted before it is built: the well's
/// padding is its inset on the side of the menu's own rows and the gap past
/// it, its inset on the panel's side lying in the panel's own padding.
pub const JUMP_HEIGHTS: SectionHeights =
    SectionHeights { row: JUMP_ROW, heading: CATEGORY_ROW, header: JUMP_HEADER_ROW, padding: WELL_INSET + BLOCK_GAP };

impl WindowFlyout {
    /// The app's well in `panel`: the whole panel 4 in for a submenu that is
    /// all the app's while it shows its own rows, else round the header and
    /// the jump list's rows, 4 in from the panel's sides and 4 out from them.
    pub(super) fn well_rect(&self, panel: LogicalRect) -> Option<LogicalRect> {
        let sides = LogicalRect { left: panel.left + WELL_INSET, right: panel.right - WELL_INSET, ..panel };
        if self.well && self.earlier.is_empty() {
            return Some(LogicalRect { top: panel.top + WELL_INSET, bottom: panel.bottom - WELL_INSET, ..sides });
        }
        let (first, last) = well_rows(&self.rows)?;
        let held: Vec<LogicalRect> =
            self.boxes().into_iter().filter(|(index, _)| (first..=last).contains(index)).map(|(_, rect)| rect).collect();
        let (top, bottom) = (held.first()?.top, held.last()?.bottom);
        Some(LogicalRect { top: top - WELL_INSET, bottom: bottom + WELL_INSET, ..sides })
    }

    /// Draw the well `bounds`, under its rows.
    pub(super) fn draw_jump_well(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let shape = self.plate(bounds, WELL_RADIUS);
        context.fill_shape(&shape, Fill::Solid(palette.surface_base))?;
        context.outline_shape(&shape, palette.stroke_subtle)
    }

    /// Draw the app's header `name` in the row `bounds`, its icon in the
    /// column once decoded and nothing in its place till then.
    pub(super) fn draw_jump_header(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (name, icon): (&str, Option<&IconOf>),
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let middle = (bounds.top + bounds.bottom) / 2.0;
        if let Some(of) = icon {
            let pixels = context.dpi_scale().logical_to_physical(ICON_SIDE).max(1) as u32;
            let at = LogicalRect {
                left: bounds.left + INSET,
                top: middle - ICON_SIDE / 2.0,
                right: bounds.left + INSET + ICON_SIDE,
                bottom: middle + ICON_SIDE / 2.0,
            };
            context.draw_image(icon_key(of, pixels), at, 1.0)?;
        }
        let words = LogicalRect { left: bounds.left + self.label_inset(), right: bounds.right - INSET, ..bounds };
        context.draw_text(name, TextStyle::Body, words, palette.text_primary, TextAlignment::Leading)
    }

    /// Draw the heading `text` in the row `bounds`.
    pub(super) fn draw_category(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        text: &str,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let words = LogicalRect { left: bounds.left + INSET, top: bounds.bottom - TEXT_HEIGHT, ..bounds };
        let (text, style) = match self.style {
            BarStyle::Console => (console_upper(text), TextStyle::Label),
            _ => (text.to_owned(), TextStyle::CaptionStrong),
        };
        context.draw_text(&text, style, words, palette.text_secondary, TextAlignment::Leading)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::flyout::{FlyoutKind, WindowFlyout};
    use super::super::flyout_events::FlyoutKey;
    use super::super::flyout_submenu::HoverAt;
    use super::super::menu_action::MenuAction;
    use super::super::rows::FlyoutRow;
    use super::JUMP_HEIGHTS;
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::render::{LogicalPoint, LogicalRect};

    fn action(action: MenuAction, separated: bool) -> FlyoutRow {
        FlyoutRow::Action { action, label: "row".to_owned(), note: None, separated, confirm: None, access: None }
    }

    fn heading(text: &str) -> FlyoutRow {
        FlyoutRow::Category { text: text.to_owned() }
    }

    fn flyout(rows: Vec<FlyoutRow>, jump_rows: bool) -> WindowFlyout {
        WindowFlyout::new(FlyoutKind::Menu, rows, BarStyle::Premium, None, Catalog::english()).with_jump_rows(jump_rows)
    }

    fn menu(jump_rows: bool) -> WindowFlyout {
        let rows = vec![
            FlyoutRow::JumpHeader { name: "Browser".to_owned(), icon: None },
            heading("Recent"),
            action(MenuAction::JumpItem(0), false),
            action(MenuAction::JumpMore(0), false),
            heading("Tasks"),
            action(MenuAction::JumpItem(1), false),
            action(MenuAction::CloseWindow, false),
        ];
        flyout(rows, jump_rows)
    }

    fn heights(menu: &WindowFlyout) -> Vec<f32> {
        menu.boxes().iter().map(|(_, rect)| rect.height()).collect()
    }

    /// The panel of `menu` in its window, as it draws.
    fn panel(menu: &WindowFlyout) -> LogicalRect {
        let size = menu.panel_size();
        LogicalRect { left: 8.0, top: 8.0, right: 8.0 + size.width, bottom: 8.0 + size.height }
    }

    #[test]
    fn a_menu_carrying_a_jump_list_has_32_dip_rows_under_its_header_and_headings_never_marked() {
        let jump = menu(true);
        assert_eq!(heights(&jump), [32.0, 28.0, 32.0, 32.0, 28.0, 32.0, 32.0], "the header 32, a heading under it 28");
        assert_eq!(jump.marked(), Some(2), "neither the header nor a heading takes the mark");
        assert_eq!((jump.label_inset(), menu(false).label_inset()), (36.0, 12.0), "the icon column, ours included");
        assert_eq!(heights(&menu(false))[2], 36.0, "a menu without one keeps its rows");
    }

    #[test]
    fn the_well_wraps_the_app_s_rows_4_in_and_the_fit_counts_all_it_adds() {
        let jump = menu(true);
        let (boxes, panel) = (jump.boxes(), panel(&jump));
        let well = jump.well_rect(panel).expect("a well");
        assert_eq!((well.left, well.right), (panel.left + 4.0, panel.right - 4.0), "4 in from the panel's sides");
        assert_eq!((well.top, well.bottom), (panel.top + 4.0, boxes[5].1.bottom + 4.0), "4 round its rows");
        assert_eq!(boxes[6].1.top - well.bottom, 8.0, "the gap to the menu's own rows");
        let own = flyout(vec![action(MenuAction::CloseWindow, false)], true);
        assert!(own.well_rect(panel).is_none(), "no jump list, no well");
        let added = JUMP_HEIGHTS.header + JUMP_HEIGHTS.padding + 2.0 * JUMP_HEIGHTS.heading + 3.0 * JUMP_HEIGHTS.row;
        assert_eq!(jump.size().height - own.size().height, added, "the fit ladder counts what the menu grows by");
    }

    #[test]
    fn a_more_submenu_is_all_well_until_an_item_s_choices_show_and_the_item_cascade_has_none() {
        let mut jump = menu(true);
        let opener = jump.row_of(MenuAction::JumpMore(0)).expect("the more row");
        jump.open_well_child(vec![action(MenuAction::JumpItem(5), false)], opener, true);
        let well = |jump: &WindowFlyout| jump.child().and_then(|child| child.well_rect(panel(child)));
        let child_panel = jump.child().map(panel).expect("open");
        let inset = LogicalRect {
            left: child_panel.left + 4.0,
            top: child_panel.top + 4.0,
            right: child_panel.right - 4.0,
            bottom: child_panel.bottom - 4.0,
        };
        assert_eq!(well(&jump), Some(inset), "the whole panel, 4 in");
        jump.child_mut().expect("open").show_rows(vec![action(MenuAction::JumpRemove(5), false)]);
        assert_eq!(well(&jump), None, "an item's choices sit on the glass");
        jump.on_key(FlyoutKey::Escape);
        assert_eq!(well(&jump), Some(inset), "back to the rest of the section");
        let opener = jump.row_of(MenuAction::JumpItem(0)).expect("the item");
        jump.close_child();
        jump.open_child(vec![action(MenuAction::JumpRemove(0), false)], opener, false);
        assert_eq!(well(&jump), None, "the item cascade sits on the glass");
    }

    #[test]
    fn an_item_s_own_submenu_keeps_the_rows_and_counts_its_item_as_its_opener() {
        let mut jump = menu(true);
        let opener = jump.row_of(MenuAction::JumpItem(0)).expect("the item");
        let rect = jump.row_rect(MenuAction::JumpItem(0)).expect("shown");
        let middle = LogicalPoint { x: (rect.left + rect.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 };
        assert_eq!(jump.hover_at(middle), HoverAt::OtherRow, "an item opens nothing of its own");
        jump.open_child(vec![action(MenuAction::JumpRemove(0), false)], opener, false);
        assert_eq!(jump.hover_at(middle), HoverAt::Opener, "its own submenu stays while the pointer is on it");
        assert!(jump.child().is_some_and(|child| child.jump_rows));
        assert!(MenuAction::JumpMore(0).opens_submenu() && !MenuAction::JumpItem(0).opens_submenu());
    }

    #[test]
    fn an_item_s_choices_in_place_of_a_more_submenu_s_rows_step_back_on_esc_then_close() {
        let mut jump = menu(true);
        let opener = jump.row_of(MenuAction::JumpMore(0)).expect("the more row");
        jump.open_well_child(vec![action(MenuAction::JumpItem(5), false)], opener, true);
        let choices =vec![action(MenuAction::JumpItem(5), false), action(MenuAction::JumpRemove(5), false)];
        jump.child_mut().expect("open").show_rows(choices);
        jump.on_key(FlyoutKey::Escape);
        let back = jump.child().map(|child| child.row_of(MenuAction::JumpRemove(5)).is_none());
        assert_eq!(back, Some(true), "Esc steps back to the rest of the section");
        jump.on_key(FlyoutKey::Escape);
        assert!(jump.child().is_none(), "then closes it");
    }
}
