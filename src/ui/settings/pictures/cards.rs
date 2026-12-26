//! A row whose choices are pictures: full cards under its words, or small
//! keys beside them. A click, or Space and Enter, chooses one and applies it
//! at once; the arrows move along them, up and down too where they stand in
//! more than one line, and the row is one Tab stop. Where `config.ini` sets
//! the row, the picture chosen stays clear and the others show dimmed.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::SettingsView;
use super::super::colours::live_ground;
use super::super::content_draw::shifted;
use super::super::control_size::ControlSize;
use super::super::layout::RowLayout;
use super::super::model::SettingsModel;
use super::super::outcome::SettingsOutcome;
use super::super::picture_cells::{KEY_NAME_GAP, KEY_NAME_LINE, PICTURE_HEIGHT, PictureCell, PictureCells, RING};
use super::super::rows::{Control, RowId, spec_of};
use super::super::style_rows::{is_offered, piece_of};
use super::super::target::Target;
use super::preset_cards::{SAVED_FROM, preset_names, preset_picture, save_place};
use super::{Look, Picture, Piece, Placed, Style};
use crate::config::{BarAlignment, BarForm, BarWidth, ColourMode, DockEdge, DockStart, HiddenLook, WindowButtons};
use crate::locale::{Catalog, TextKey};
use crate::render::theme::{Ground, Palette};
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextStyle};
use crate::ring::Shape as RingShape;

/// How many stand beside each other: a line of the few most rows have is as
/// wide as three.
const COLUMNS: [usize; 3] = [3, 2, 1];
const PRESET_COLUMNS: [usize; 3] = [4, 3, 2];
/// A picture key, and the wider one that shows a whole screen.
const KEY: (f32, f32) = (84.0, 52.0);
const WIDE_KEY: (f32, f32) = (96.0, 60.0);
const KEY_GAP: f32 = 10.0;

pub(super) fn names_of(model: &SettingsModel, id: RowId, labels: &[TextKey], catalog: &Catalog) -> Vec<String> {
    if id == RowId::Preset {
        return preset_names(model, catalog);
    }
    labels.iter().map(|label| catalog.text(*label).to_owned()).collect()
}

/// How the cards of the row `id` stand in `width`. A name the person gave
/// never narrows them: one too long ends in an ellipsis.
pub(super) fn cards_of(id: RowId, names: &[String], width: f32, measure: &dyn Fn(&str, TextStyle) -> f32) -> PictureCells {
    let (columns, saved) = if id == RowId::Preset { (&PRESET_COLUMNS, SAVED_FROM..names.len() - 1) } else { (&COLUMNS, 0..0) };
    let own = names.iter().enumerate().filter(|(index, _)| !saved.contains(index));
    let widest = own.map(|(_, name)| measure(name, TextStyle::Body)).fold(0.0, f32::max);
    PictureCells::named(width, (names.len(), widest), columns)
}

/// The room the cards of the row `id` take in `room` of width.
pub(in crate::ui::settings) fn cards_size(
    model: &SettingsModel,
    (id, labels): (RowId, &[TextKey]),
    room: f32,
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> ControlSize {
    let cells = cards_of(id, &names_of(model, id, labels, catalog), room, measure);
    ControlSize { width: room, height: cells.height(), forced_wide: true }
}

/// A key of the row `id`: its picture, and the width that holds every name.
fn key_of(id: RowId, labels: &[TextKey], measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> ((f32, f32), f32) {
    let picture = if id == RowId::DockStart { WIDE_KEY } else { KEY };
    let names = labels.iter().map(|label| measure(catalog.text(*label), TextStyle::Caption).ceil());
    (picture, names.fold(picture.0, f32::max))
}

/// The room the keys of the row `id` take.
pub(in crate::ui::settings) fn keys_size(
    (id, labels): (RowId, &[TextKey]),
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> ControlSize {
    let ((_, high), wide) = key_of(id, labels, measure, catalog);
    let count = labels.len() as f32;
    ControlSize {
        width: count * (wide + KEY_GAP) - KEY_GAP,
        height: RING + high + KEY_NAME_GAP + KEY_NAME_LINE,
        forced_wide: false,
    }
}

/// The look in use on the ground in effect.
pub(in crate::ui::settings) fn look_now(model: &SettingsModel) -> Look {
    look_on(model, live_ground(model))
}

/// The look in use as `ground` draws it, on the main screen's edge. Glass,
/// solid too, has surfaces of its own.
fn look_on(model: &SettingsModel, ground: Ground) -> Look {
    let settings = &model.settings;
    let main = model.screens.iter().find(|line| line.bar.is_main).map(|line| line.bar);
    let placed = Placed {
        centred: settings.window_list.alignment == BarAlignment::Centred,
        cornered: settings.dock.start == DockStart::Corner,
        edge: main.map_or(DockEdge::Bottom, |bar| bar.edge),
        width: main.map_or(BarWidth::DEFAULT, |bar| bar.width),
        solid: model.glass_solid.is_some(),
    };
    Look::of(&settings.look, (*model.colours.bar_on(ground), *model.colours.palette_on(ground)), placed)
}

impl SettingsView {
    /// What the picture at `index` of the row `id` shows.
    pub(super) fn picture(&self, id: RowId, index: usize) -> Option<Picture> {
        let model = &self.model;
        let look = look_now(model);
        Some(match id {
            RowId::Preset => preset_picture(model, look, index),
            RowId::Form => {
                let form = *[BarForm::Docked, BarForm::Islands, BarForm::Dock].get(index)?;
                Picture::Desk { look: Look { form, ..look }, window: false, menu: false }
            }
            RowId::BarStyle | RowId::StartStyle => {
                let piece = if id == RowId::BarStyle { Piece::Bar } else { Piece::Start };
                let style = match piece_of(index)? {
                    Style::Glass if look.placed.solid => Style::Premium,
                    style => style,
                };
                // A style other than glass has the colours the look has without it.
                let palette = match (piece_of(index)?, live_ground(model)) {
                    (Style::Glass, ..) if id == RowId::BarStyle => look.palette,
                    (Style::Glass, ..) => look.panel,
                    (_, Ground::Dark) => model.colours.dark,
                    (_, Ground::Light) => model.colours.light,
                };
                Picture::Piece(palette, style, piece)
            }
            RowId::DockStart => {
                let placed = Placed { cornered: index == 1, ..look.placed };
                Picture::Desk { look: Look { form: BarForm::Dock, placed, ..look }, window: false, menu: true }
            }
            // A dock and a bar down a side have no alignment: the picture is
            // of the bar that would.
            RowId::Alignment => {
                let form = if look.form == BarForm::Dock { BarForm::Docked } else { look.form };
                let edge = if look.placed.edge.is_horizontal() { look.placed.edge } else { DockEdge::Bottom };
                let placed = Placed { centred: index == 1, edge, ..look.placed };
                Picture::Desk { look: Look { form, placed, ..look }, window: false, menu: false }
            }
            // A dock and a slim bar down a side show icons alone.
            RowId::Grouping => {
                let chosen = model.settings.window_list.buttons != WindowButtons::Icons;
                let flat = look.form != BarForm::Dock && look.edge().is_horizontal();
                let labelled = look.is_wide() || (flat && chosen);
                Picture::Grouping { look, per_app: index == 0, labelled }
            }
            RowId::Mode => {
                let mode = *ColourMode::ALL.get(index)?;
                let on = |ground| Box::new(look_on(model, ground));
                Picture::Mode { dark: on(Ground::Dark), light: on(Ground::Light), mode }
            }
            RowId::HiddenLook => {
                let bar = model.screens.get(self.selected_screen()).map(|line| line.bar);
                let form = bar.map_or(look.form, |bar| bar.form);
                let placed = bar.map_or(look.placed, |bar| Placed {
                    centred: bar.alignment == BarAlignment::Centred,
                    edge: bar.edge,
                    ..look.placed
                });
                let line = *[HiddenLook::Line, HiddenLook::Nothing].get(index)? == HiddenLook::Line;
                Picture::Hidden { look: Look { form, placed, ..look }, line }
            }
            RowId::RingShape => Picture::Ring(look.panel, *[RingShape::Comb, RingShape::Signposts].get(index)?),
            _ => return None,
        })
    }

    /// Draw `row`'s pictures in `bounds`, and record where each answers.
    pub(in crate::ui::settings) fn draw_picture_row(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let (id, text) = (row.spec.id, &row.text);
        let labels = row.spec.control.labels().unwrap_or(&[]);
        let names = names_of(&self.model, id, labels, self.catalog);
        let measure = |text: &str, style| context.measure_text(text, style).width;
        let (cells, height): (Vec<LogicalRect>, f32) = if let Control::PictureKeys(_) = row.spec.control {
            let ((wide, high), step) = key_of(id, labels, &measure, self.catalog);
            let left = |index: usize| bounds.left + index as f32 * (step + KEY_GAP);
            ((0..names.len()).map(|index| LogicalRect { left: left(index), right: left(index) + step.max(wide), ..bounds }).collect(), high)
        } else {
            let cells = cards_of(id, &names, bounds.width(), &measure);
            ((0..names.len()).map(|index| cells.cell(index, bounds.left, bounds.top)).collect(), PICTURE_HEIGHT)
        };
        let chosen = self.chosen(id);
        for (index, (cell, name)) in cells.into_iter().zip(&names).enumerate() {
            let Some(picture) = self.picture(id, index) else {
                continue;
            };
            let chosen = chosen == Some(index);
            // Saving a preset sets nothing config.ini could hold.
            let locked = text.locked() && picture != Picture::Save;
            let away = !is_offered(&self.model, id, index);
            let cell = PictureCell {
                bounds: cell,
                height,
                place: (id, index),
                picture,
                name,
                words: &[],
                chosen,
                disabled: text.held || away || (locked && !chosen),
                answers: !(text.held || away || locked),
            };
            self.draw_picture_cell(context, palette, cell)?;
        }
        Ok(())
    }

    /// Whether the focus is on a choice shown as pictures, which can stand in
    /// more than one line.
    pub(in crate::ui::settings) fn focus_on_pictures(&self) -> bool {
        let Some(Target::Segment(row, _)) = self.focus else {
            return false;
        };
        spec_of(row).is_some_and(|spec| spec.control.is_pictures() || spec.control == Control::DockRooms)
    }

    /// The pictures of `row` that answer, by their place in it, as last drawn.
    fn answering(&self, row: RowId) -> Vec<(usize, LogicalRect)> {
        let of_row = |(cell, target): &(LogicalRect, Target)| match target {
            Target::Segment(id, index) if *id == row => Some((*index, *cell)),
            _ => None,
        };
        let mut cells: Vec<_> = self.hits.iter().filter_map(of_row).collect();
        cells.sort_by_key(|(index, _)| *index);
        cells
    }

    /// Up or Down on the picture at `index` of `row`: the one above or below,
    /// the last one where the line below ends before. `None` where there is
    /// no such line, and the key scrolls the page.
    pub(in crate::ui::settings) fn picture_above_or_below(&mut self, (row, index): (RowId, usize), down: bool, now: Instant) -> Option<SettingsOutcome> {
        let cells = self.answering(row);
        let from = cells.iter().find(|(at, _)| *at == index)?.1;
        let beyond = |cell: &LogicalRect| if down { cell.top > from.top } else { cell.top < from.top };
        let mut ahead = cells.iter().filter(|(_, cell)| beyond(cell)).map(|(at, cell)| (*at, *cell));
        // The nearest line comes first below, and last above.
        let nearest = if down { ahead.clone().next()? } else { ahead.clone().next_back()? }.1.top;
        let next = ahead.clone().find(|(_, cell)| cell.top == nearest && cell.left == from.left);
        let next = next.or_else(|| ahead.rfind(|(_, cell)| cell.top == nearest))?;
        Some(self.go_to_picture(row, next, now))
    }

    /// Left or Right on the picture at `index` of `row`: the one beside it
    /// that can be chosen.
    pub(in crate::ui::settings) fn picture_beside(&mut self, (row, index): (RowId, usize), right: bool, now: Instant) -> SettingsOutcome {
        let cells = self.answering(row);
        let next = if right { cells.iter().find(|(at, _)| *at > index) } else { cells.iter().rfind(|(at, _)| *at < index) };
        match next.copied() {
            Some(next) => self.go_to_picture(row, next, now),
            None => SettingsOutcome::unchanged(),
        }
    }

    /// Move the focus to the picture drawn at `cell`, in view, and choose it.
    /// The place that saves a preset is taken by Enter, not by passing it.
    fn go_to_picture(&mut self, row: RowId, (index, cell): (usize, LogicalRect), now: Instant) -> SettingsOutcome {
        let target = Target::Segment(row, index);
        self.focus = Some(target);
        self.scroll_into_view(shifted(cell, self.beyond.drawn_scroll - self.regions().viewport.top));
        if row == RowId::Preset && index == save_place(&self.model) {
            return SettingsOutcome::redraw(true);
        }
        self.activate(target, now)
    }
}
