//! The side panel as a list in Settings > Start, top to bottom as the panel
//! runs: a line per action with its grip, glyph and name; an icon row as a
//! head over its icons, set in; a divider as a rule; an item this build
//! cannot read as its words, kept where it is. The focused line shows its
//! tools, each named while the pointer or the focus rests on it. An item is
//! moved by dragging its line (8 DIP to lift), an action let go over an
//! icon row joining it. "+ Add" follows the list. When `config.ini` sets
//! the side panel, the list only shows it.

// -- Crate Imports --
use super::SettingsView;
use super::band_line_draw::JOIN_INDENT;
use super::band_model::{BandCascade, BandLine};
use super::control_size::BAND_ROW;
use super::copy;
use super::row_controls::RowButton;
use super::rows::RowId;
use super::target::Target;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext};
use crate::ui::controls::{BUTTON_HEIGHT, ButtonKind, button_width, draw_corner_ticks};

/// How far a press moves before its line lifts.
pub(in crate::ui) const LIFT_DISTANCE: f32 = 8.0;
/// The "+ Add" menu's width, and each cascade's.
pub(in crate::ui) const BAND_MENU_WIDTH: f32 = 280.0;

/// A line being dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct BandDrag {
    pub(in crate::ui) from: usize,
    pub(in crate::ui) pressed_y: f32,
    pub(in crate::ui) y: f32,
    pub(in crate::ui) lifted: bool,
}

/// The list's own state: "+ Add" open, with the cascade open in it; a line
/// being dragged; whether the focused line scrolls into view at the next
/// layout.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::ui) struct BandEditing {
    pub(in crate::ui) menu: bool,
    pub(in crate::ui) cascade: Option<BandCascade>,
    pub(in crate::ui) drag: Option<BandDrag>,
    pub(in crate::ui) reveal: bool,
}

/// The line under `y` (window DIPs), given the list's first line's top.
pub(in crate::ui) fn drop_index(top: f32, y: f32, count: usize) -> usize {
    let row = ((y - top) / BAND_ROW).floor().max(0.0) as usize;
    row.min(count.saturating_sub(1))
}

/// The first and last of the lines of the item `index`.
fn item_span(lines: &[BandLine], index: usize) -> Option<(usize, usize)> {
    let held = |line: &BandLine| line.place().is_some_and(|(at, _)| at == index);
    Some((lines.iter().position(held)?, lines.iter().rposition(held)?))
}

/// Where the line `from` would land let go over the line `onto`: the top or
/// bottom of the place it takes, set in when an action joins an icon row.
/// `None` when it stays where it is.
fn drop_mark(lines: &[BandLine], from: usize, onto: usize) -> Option<(usize, bool, f32)> {
    let (index, _) = lines.get(from)?.place()?;
    let (to, _) = lines.get(onto)?.place()?;
    let action = matches!(lines.get(from), Some(BandLine::Action { .. }));
    match lines.get(onto)? {
        BandLine::Icon { .. } if action => Some((onto, false, JOIN_INDENT)),
        BandLine::IconRow { .. } if action => Some((item_span(lines, to)?.1, true, JOIN_INDENT)),
        _ if to < index => Some((item_span(lines, to)?.0, false, 0.0)),
        _ if to > index => Some((item_span(lines, to)?.1, true, 0.0)),
        _ => None,
    }
}

impl SettingsView {
    /// Draw the list in `bounds`.
    pub(in crate::ui) fn draw_band_list(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        locked: bool,
    ) -> Result<(), RenderError> {
        let count = self.model.band.len();
        let drag = self.band.drag.filter(|drag| drag.lifted);
        let lifted = drag.and_then(|drag| self.model.band.get(drag.from)?.place()).map(|(index, _)| index);
        let line_box = |at: f32| LogicalRect {
            top: bounds.top + at * BAND_ROW,
            bottom: bounds.top + (at + 1.0) * BAND_ROW,
            ..bounds
        };
        for at in 0..count {
            let place = self.model.band[at].place().map(|(index, _)| index);
            if lifted.is_none() || place != lifted {
                self.draw_band_line(context, palette, line_box(at as f32), at, drag.is_some())?;
            }
        }
        if let Some(drag) = drag {
            let onto = drop_index(bounds.top, drag.y, count);
            if let Some((at, below, indent)) = drop_mark(&self.model.band, drag.from, onto) {
                let line_y = line_box(at as f32).top + if below { BAND_ROW } else { 0.0 };
                let mark = LogicalRect {
                    left: bounds.left + 8.0 + indent,
                    top: line_y - 1.0,
                    right: bounds.right - 8.0,
                    bottom: line_y + 1.0,
                };
                context.fill_rect(mark, palette.accent)?;
            }
            let row = line_box((drag.y - bounds.top) / BAND_ROW - 0.5);
            context.fill_shape(&self.plate(row, 6.0), Fill::Solid(palette.surface_control))?;
            draw_corner_ticks(context, palette, row)?;
            self.draw_band_line(context, palette, row, drag.from, true)?;
        }
        let add_top = bounds.top + count as f32 * BAND_ROW + 8.0;
        let add_label = self.catalog.text(copy::ADD_TO_BAND);
        let add_width = button_width(context, add_label, false);
        let add = LogicalRect {
            left: bounds.left,
            top: add_top,
            right: bounds.left + add_width,
            bottom: add_top + BUTTON_HEIGHT,
        };
        let button = RowButton {
            label: add_label,
            target: Target::BandAdd,
            kind: ButtonKind::Plain,
            disabled: locked,
        };
        self.draw_row_button(context, palette, add, button)?;
        if self.band.menu && !locked {
            self.draw_band_menu(context, palette, add)?;
        }
        Ok(())
    }

    /// Whether `config.ini` sets the side panel.
    pub(in crate::ui) fn band_locked(&self) -> bool {
        self.model
            .settings
            .is_locked(crate::config::SettingKey::StartSideItems)
    }

    /// Close "+ Add" and its cascade.
    pub(in crate::ui) fn close_band_menu(&mut self) {
        self.band.menu = false;
        self.band.cascade = None;
    }

    /// After a layout: scroll the focused line into view once an edit asked
    /// for it and the line is there.
    pub(in crate::ui) fn reveal_band_line(&mut self) {
        if !self.band.reveal {
            return;
        }
        let Some(Target::BandRow(at)) = self.focus else {
            self.band.reveal = false;
            return;
        };
        let Some(row) = self.layout.row(RowId::Band).filter(|_| at < self.model.band.len()) else {
            return;
        };
        self.band.reveal = false;
        let top = row.control.top + at as f32 * BAND_ROW;
        self.scroll_into_view(LogicalRect { top, bottom: top + BAND_ROW + 16.0, ..row.control });
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::{BandEntry, BarStyle, Edit, PanelSide, SideItem, reload_config_file};
    use crate::locale::Catalog;
    use crate::ui::settings::band_model::{BandCascade, BandChoice, BandLine, BandOffer, band_lines};
    use crate::ui::settings::band_tools::{BandTool, EmptyItem};
    use crate::ui::settings::model::SettingsModel;
    use crate::ui::settings::outcome::SettingsAction;
    use crate::ui::settings::rows::RowId;
    use crate::ui::settings::target::Target;
    use crate::ui::settings::test_model::{model, model_with};
    use crate::ui::settings::{SettingsOutcome, SettingsView};
    use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};
    use std::time::Instant;

    fn builtin(token: &str) -> BandEntry {
        BandEntry::Builtin(token.to_owned())
    }

    fn chip(entry: &BandEntry) -> BandChoice {
        let token = match entry {
            BandEntry::Builtin(token) => token.clone(),
            other => other.text(),
        };
        BandChoice {
            entry: entry.clone(),
            copy_label: crate::ui::copy::builtin_name(&token),
            label: token,
            item: None,
        }
    }

    fn with_items(mut model: SettingsModel, items: Vec<SideItem>) -> SettingsModel {
        model.band = band_lines(&items, &chip);
        model.settings.start_side_items = items;
        model
    }

    fn view_of(items: Vec<SideItem>) -> SettingsView {
        SettingsView::new(with_items(model(), items), BarStyle::Premium, Catalog::english())
    }

    /// The items a commit writes, its step's words and whether it is said.
    fn committed(outcome: SettingsOutcome) -> (Vec<SideItem>, String, bool) {
        let SettingsAction::Commit { label, edits, announce, .. } = outcome.action else {
            panic!("a commit, not {:?}", outcome.action);
        };
        let [Edit::SideItems(items)] = &edits[..] else {
            panic!("one side panel edit, not {edits:?}");
        };
        (items.clone(), label.render(Catalog::english()), announce)
    }

    fn key(view: &mut SettingsView, key: StartKey, alt: bool) -> SettingsOutcome {
        let modifiers = StartModifiers { alt, ..StartModifiers::default() };
        view.on_key(StartKeyEvent::Pressed { key, modifiers, repeat: false }, Instant::now())
    }

    #[test]
    fn the_list_runs_as_the_panel_with_icons_set_in_and_unreadable_items_kept() {
        let items = vec![
            SideItem::Action(builtin("lock")),
            SideItem::Icons(vec![builtin("snip"), builtin("show_desktop")]),
            SideItem::Divider,
            SideItem::Unreadable("bad".to_owned()),
            SideItem::Icons(Vec::new()),
        ];
        let places: Vec<_> = band_lines(&items, &chip).iter().map(BandLine::place).collect();
        let expected = [Some((0, None)), Some((1, None)), Some((1, Some(0))), Some((1, Some(1)))];
        assert_eq!(places[..4], expected);
        assert_eq!(places[4..], [Some((2, None)), None, Some((3, None))], "the unreadable item names no place");
    }

    #[test]
    fn a_side_panel_config_ini_sets_is_neither_edited_nor_moved() {
        let config = reload_config_file(Some(b"[start]\nband = builtin:lock, builtin:snip\n")).expect("the file reads");
        let items = vec![SideItem::Action(builtin("lock")), SideItem::Action(builtin("snip"))];
        let mut model = with_items(model_with(&config), items);
        model.band_choices = vec![BandOffer { cascade: BandCascade::Tools, choice: chip(&builtin("show_desktop")) }];
        let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
        let now = Instant::now();
        assert_eq!(view.activate(Target::BandTool(0, BandTool::Remove), now).action, SettingsAction::None);
        assert_eq!(view.activate(Target::BandChoice(0), now).action, SettingsAction::None);
        assert_eq!(view.activate(Target::BandInsert(EmptyItem::Divider), now).action, SettingsAction::None);
        view.focus = Some(Target::BandRow(0));
        assert_eq!(key(&mut view, StartKey::Down, true).action, SettingsAction::None);
        assert_eq!(key(&mut view, StartKey::Delete, false).action, SettingsAction::None);
    }

    #[test]
    fn a_removed_action_is_named_by_its_copy_said_with_undo_and_the_focus_takes_the_next() {
        let mut view = view_of(vec![SideItem::Action(builtin("snip")), SideItem::Divider]);
        view.focus = Some(Target::BandRow(0));
        let (items, words, announce) = committed(key(&mut view, StartKey::Delete, false));
        assert_eq!(items, [SideItem::Divider]);
        assert_eq!(words, "Removed Snip from the side panel");
        assert!(announce);
        assert_eq!(view.focus, Some(Target::BandRow(0)));
    }

    #[test]
    fn show_as_an_icon_joins_the_row_above_and_with_its_name_comes_back_after_it() {
        let mut view = view_of(vec![SideItem::Icons(vec![builtin("lock")]), SideItem::Action(builtin("snip"))]);
        let (items, words, _) = committed(view.activate(Target::BandTool(2, BandTool::AsIcon), Instant::now()));
        assert_eq!(items, [SideItem::Icons(vec![builtin("lock"), builtin("snip")])]);
        assert_eq!(words, "Showed Snip as an icon");
        assert_eq!(view.focus, Some(Target::BandRow(2)), "on the icon it became");
        let mut view = view_of(items);
        let (items, words, _) = committed(view.activate(Target::BandTool(1, BandTool::WithName), Instant::now()));
        assert_eq!(items, [SideItem::Icons(vec![builtin("snip")]), SideItem::Action(builtin("lock"))]);
        assert_eq!(words, "Showed Lock with its name");
        assert_eq!(view.focus, Some(Target::BandRow(2)));
    }

    #[test]
    fn alt_with_an_arrow_moves_the_focused_line_and_the_focus_follows() {
        let items = vec![SideItem::Divider, SideItem::Icons(vec![builtin("lock")]), SideItem::Action(builtin("snip"))];
        let mut view = view_of(items);
        view.focus = Some(Target::BandRow(0));
        let (items, words, announce) = committed(key(&mut view, StartKey::Down, true));
        assert_eq!(items[1], SideItem::Divider);
        assert_eq!(words, "Moved a divider in the side panel");
        assert!(!announce);
        assert_eq!(view.focus, Some(Target::BandRow(2)), "the divider's line under the row and its icon");
        let mut view = view_of(vec![SideItem::Action(builtin("lock")), SideItem::Action(builtin("snip"))]);
        view.focus = Some(Target::BandRow(0));
        assert_eq!(key(&mut view, StartKey::Up, true).action, SettingsAction::None, "the first goes no higher");
    }

    #[test]
    fn an_action_let_go_over_an_icon_row_joins_it_and_anything_else_takes_the_place() {
        let items = vec![SideItem::Icons(vec![builtin("lock")]), SideItem::Divider, SideItem::Action(builtin("snip"))];
        let mut view = view_of(items.clone());
        let (joined, words, _) = committed(view.drop_band_line(3, 1));
        assert_eq!(joined, [SideItem::Icons(vec![builtin("snip"), builtin("lock")]), SideItem::Divider]);
        assert_eq!(words, "Moved Snip in the side panel");
        let mut view = view_of(items);
        let (moved, _, _) = committed(view.drop_band_line(2, 0));
        assert_eq!(moved[0], SideItem::Divider);
        assert_eq!(view.drop_band_line(1, 1).action, SettingsAction::None, "an icon never lifts");
    }

    #[test]
    fn an_icon_row_from_add_lands_at_the_end_focused_and_scrolled_into_view() {
        let mut view = view_of(vec![SideItem::Action(builtin("lock")), SideItem::Unreadable("bad".to_owned())]);
        view.activate(Target::BandAdd, Instant::now());
        assert!(view.band.menu);
        let (items, words, _) = committed(view.activate(Target::BandInsert(EmptyItem::IconRow), Instant::now()));
        assert_eq!(items[2], SideItem::Icons(Vec::new()));
        assert_eq!(words, "Added an icon row to the side panel");
        assert_eq!(view.focus, Some(Target::BandRow(2)));
        assert!(view.band.reveal && !view.band.menu);
    }

    #[test]
    fn an_entry_the_panel_shows_already_is_refused_under_the_list() {
        let mut model = with_items(model(), vec![SideItem::Icons(vec![builtin("lock")]), SideItem::Action(builtin("snip"))]);
        model.band_choices = vec![BandOffer { cascade: BandCascade::Tools, choice: chip(&builtin("lock")) }];
        let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
        assert_eq!(view.activate(Target::BandChoice(0), Instant::now()).action, SettingsAction::None);
        let (_, words) = view.note.clone().expect("a refusal");
        assert_eq!(words.render(Catalog::english()), "That is on the side panel already.");
    }

    #[test]
    fn a_full_panel_refuses_under_the_list_and_writes_nothing() {
        let mut view = view_of(vec![SideItem::Divider; 32]);
        let outcome = view.activate(Target::BandInsert(EmptyItem::Divider), Instant::now());
        assert_eq!(outcome.action, SettingsAction::None);
        let (row, words) = view.note.clone().expect("a refusal");
        assert_eq!(row, RowId::Band);
        assert_eq!(words.render(Catalog::english()), "The side panel is full: it holds 32 items at most.");
    }

    #[test]
    fn a_cascade_opens_beside_add_and_esc_closes_one_level_at_a_time() {
        let mut model = with_items(model(), Vec::new());
        model.band_choices = vec![BandOffer { cascade: BandCascade::Places, choice: chip(&builtin("downloads")) }];
        let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
        let now = Instant::now();
        view.activate(Target::BandAdd, now);
        assert_eq!(view.activate(Target::BandCascade(BandCascade::Tools), now).action, SettingsAction::None);
        assert_eq!(view.band.cascade, None, "an empty list opens nothing");
        view.focus = Some(Target::BandCascade(BandCascade::Places));
        key(&mut view, StartKey::Right, false);
        assert_eq!(view.band.cascade, Some(BandCascade::Places));
        assert_eq!(view.focus, Some(Target::BandChoice(0)), "on its first row");
        key(&mut view, StartKey::Escape, false);
        assert_eq!((view.band.menu, view.band.cascade), (true, None));
        assert_eq!(view.focus, Some(Target::BandCascade(BandCascade::Places)));
        key(&mut view, StartKey::Escape, false);
        assert!(!view.band.menu);
        assert_eq!(view.focus, Some(Target::BandAdd));
        view.activate(Target::BandAdd, now);
        view.activate(Target::BandCascade(BandCascade::Routines), now);
        assert_eq!(view.band.cascade, Some(BandCascade::Routines), "it always offers a new routine");
        let (items, words, _) = committed(view.activate(Target::BandChoice(0), now));
        assert_eq!(items, [SideItem::Action(builtin("downloads"))]);
        assert_eq!(words, "Added Downloads to the side panel");
        let SettingsAction::OpenRecord(request) = view.activate(Target::BandNew(BandCascade::Routines), now).action else {
            panic!("the editor opens");
        };
        assert!(request.to_side, "the new routine lands on the panel once written");
    }

    #[test]
    fn the_panel_side_row_puts_the_panel_on_the_side_chosen() {
        let mut view = view_of(Vec::new());
        assert_eq!(view.chosen(RowId::PanelSide), Some(1), "on the right by default");
        let outcome = view.activate(Target::Segment(RowId::PanelSide, 0), Instant::now());
        let SettingsAction::Commit { label, edits, .. } = outcome.action else {
            panic!("a commit");
        };
        assert_eq!(edits, [Edit::StartSide(PanelSide::Left)]);
        assert_eq!(label.render(Catalog::english()), "Panel side to Left");
    }
}
