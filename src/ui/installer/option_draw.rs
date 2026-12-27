//! The first page's folder line and option lines, measured and drawn. The
//! folder line wraps its sentence at the spaces, with Default folder and
//! Change... at its end, small and centred on the sentence, and its refusals
//! under both across the card. The licence line is built the same, quiet, with
//! the button that opens it. An option line is 36 DIP at least: the label
//! with an aside on its line, quiet lines under it, and the checkbox at its
//! end, centred on the label's line so it never moves when a quiet line
//! opens under it. The whole line toggles its box.

// -- Crate Imports --
use super::InstallerView;
use super::copy;
use super::page::Part;
use super::part_draw::{BODY_LINE, CAPTION_LINE, draw_lines, lines_of};
use super::row_draw::LOGO_ROOM;
use super::target::Target;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{
    ButtonKind, ButtonState, CHECKBOX_SIDE, SMALL_BUTTON_HEIGHT, button_width, draw_button, draw_checkbox,
};

/// A line's padding across and down, and its shortest height.
const PADDING: (f32, f32) = (16.0, 8.0);
const LEAST: f32 = 36.0;
/// The gap before the folder's buttons and between them; the gap over each
/// refusal.
const BUTTONS_GAP: f32 = 16.0;
const BUTTON_GAP: f32 = 8.0;
const NOTE_GAP: f32 = 6.0;
/// The gap between a label and its aside, before the checkbox, and over a
/// quiet line.
const ASIDE_GAP: f32 = 12.0;
const BOX_GAP: f32 = 16.0;
const BELOW_GAP: f32 = 4.0;

impl InstallerView {
    /// The folder line's buttons, as labels: Default folder, then Change...
    fn where_buttons(&self, default: bool, change: bool) -> Vec<(&'static str, Target)> {
        let mut buttons = Vec::new();
        if default {
            buttons.push((self.catalog.text(copy::FOLDER_DEFAULT), Target::DefaultFolder));
        }
        if change {
            buttons.push((self.catalog.text(copy::FOLDER_CHANGE), Target::ChangeFolder));
        }
        buttons
    }

    /// The room a line's buttons take, their gap before them included.
    fn buttons_room(&self, context: &RenderContext<'_>, buttons: &[(&str, Target)]) -> f32 {
        if buttons.is_empty() {
            return 0.0;
        }
        let widths: f32 = buttons.iter().map(|(label, _)| button_width(context, label, true)).sum();
        BUTTONS_GAP + widths + BUTTON_GAP * (buttons.len() - 1) as f32
    }

    /// How tall the folder line draws at `width`.
    pub(super) fn where_height(&self, context: &RenderContext<'_>, part: &Part, width: f32) -> f32 {
        let Part::Where { text, default, change, notes, .. } = part else {
            return 0.0;
        };
        let room = width - PADDING.0 * 2.0;
        let buttons = self.where_buttons(*default, *change);
        let sentence = lines_of(context, text, TextStyle::Body, room - self.buttons_room(context, &buttons));
        let notes: f32 = notes
            .iter()
            .map(|note| NOTE_GAP + self.refusal_lines(context, &note.text, room, note.try_again).len().max(1) as f32 * BODY_LINE)
            .sum();
        (PADDING.1 * 2.0 + sentence.len().max(1) as f32 * BODY_LINE + notes).max(LEAST)
    }

    /// Draw the folder line in `bounds`, recording its buttons.
    pub(super) fn draw_where(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        part: &Part,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let Part::Where { text, default, change, disabled, notes } = part else {
            return Ok(());
        };
        let (left, right) = (bounds.left + PADDING.0, bounds.right - PADDING.0);
        let buttons = self.where_buttons(*default, *change);
        let sentence = lines_of(context, text, TextStyle::Body, right - left - self.buttons_room(context, &buttons));
        let top = bounds.top + PADDING.1;
        for (index, line) in sentence.iter().enumerate() {
            let line_top = top + index as f32 * BODY_LINE;
            let line_bounds = LogicalRect { left, top: line_top, right, bottom: line_top + BODY_LINE };
            context.draw_text(line, TextStyle::Body, line_bounds, palette.text_primary, TextAlignment::Leading)?;
        }
        let sentence_bottom = top + sentence.len().max(1) as f32 * BODY_LINE;
        let center = (top + sentence_bottom) / 2.0;
        self.draw_end_buttons(context, palette, &buttons, *disabled, (right, center))?;
        let mut below = sentence_bottom;
        for note in notes {
            below = self.draw_refusal(context, palette, &note.text, (left, below + NOTE_GAP, right), note.try_again)?;
        }
        Ok(())
    }

    /// Draw a line's small `buttons`, the last ending at `right`, centred on
    /// `center`; one that is `disabled` answers nothing.
    fn draw_end_buttons(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        buttons: &[(&str, Target)],
        disabled: bool,
        (right, center): (f32, f32),
    ) -> Result<(), RenderError> {
        let mut button_right = right;
        for (label, target) in buttons.iter().rev() {
            let width = button_width(context, label, true);
            let button = LogicalRect {
                left: button_right - width,
                top: center - SMALL_BUTTON_HEIGHT / 2.0,
                right: button_right,
                bottom: center + SMALL_BUTTON_HEIGHT / 2.0,
            };
            let state = ButtonState {
                hovered: self.hover == Some(*target),
                pressed: self.pressed == Some(*target),
                disabled,
                small: true,
            };
            draw_button(context, palette, self.style, button, label, ButtonKind::Plain, state)?;
            if !disabled {
                self.hits.push((button, *target));
            }
            button_right = button.left - BUTTON_GAP;
        }
        Ok(())
    }

    /// The licence line's words and its button, at `width`.
    fn licence_line(&self, context: &RenderContext<'_>, text: &str, width: f32) -> (Vec<String>, [(&'static str, Target); 1]) {
        let button = [(self.catalog.text(copy::READ_LICENCE), Target::ReadLicence)];
        let room = width - PADDING.0 * 2.0 - self.buttons_room(context, &button);
        (lines_of(context, text, TextStyle::Body, room), button)
    }

    /// How tall the licence line draws at `width`.
    pub(super) fn licence_height(&self, context: &RenderContext<'_>, text: &str, width: f32) -> f32 {
        let (lines, _) = self.licence_line(context, text, width);
        (PADDING.1 * 2.0 + lines.len().max(1) as f32 * BODY_LINE).max(LEAST)
    }

    /// Draw the licence line in `bounds`, recording its button.
    pub(super) fn draw_licence(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        text: &str,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let (left, right) = (bounds.left + PADDING.0, bounds.right - PADDING.0);
        let (lines, button) = self.licence_line(context, text, bounds.width());
        let style = (TextStyle::Body, BODY_LINE, palette.text_secondary);
        draw_lines(context, &lines, style, (left, bounds.top + PADDING.1, right))?;
        self.draw_end_buttons(context, palette, &button, false, (right, (bounds.top + bounds.bottom) / 2.0))
    }

    /// The room an option line's words take beside its checkbox.
    fn words_room(width: f32, under_logo: bool) -> f32 {
        width - PADDING.0 * 2.0 - logo_room(under_logo) - BOX_GAP - CHECKBOX_SIDE
    }

    /// Whether the aside fits on the label's line, at `room`.
    fn aside_fits(context: &RenderContext<'_>, label: &str, aside: &str, room: f32) -> bool {
        let label = context.measure_text(label, TextStyle::Body).width;
        label + ASIDE_GAP + context.measure_text(aside, TextStyle::Caption).width <= room
    }

    /// The quiet lines under an option's label, an aside that does not fit
    /// beside it first.
    fn under_label(context: &RenderContext<'_>, part: &Part, room: f32) -> Vec<Vec<String>> {
        let Part::Check { label, aside, below, .. } = part else {
            return Vec::new();
        };
        let mut under: Vec<&String> = Vec::new();
        if let Some(aside) = aside.as_ref().filter(|aside| !Self::aside_fits(context, label, aside, room)) {
            under.push(aside);
        }
        under.extend(below);
        under.into_iter().map(|text| lines_of(context, text, TextStyle::Caption, room)).collect()
    }

    /// How tall an option line draws at `width`.
    pub(super) fn check_height(&self, context: &RenderContext<'_>, part: &Part, width: f32) -> f32 {
        let under_logo = matches!(part, Part::Check { under_logo: true, .. });
        let under: f32 = Self::under_label(context, part, Self::words_room(width, under_logo))
            .iter()
            .map(|lines| BELOW_GAP + lines.len() as f32 * CAPTION_LINE)
            .sum();
        (PADDING.1 * 2.0 + BODY_LINE + under).max(LEAST)
    }

    /// Draw an option line in `bounds`; the box and the whole line toggle it.
    pub(super) fn draw_check(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        part: &Part,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let Part::Check { label, aside, check, on, disabled, under_logo, .. } = part else {
            return Ok(());
        };
        let room = Self::words_room(bounds.width(), *under_logo);
        let (left, right) = (bounds.left + PADDING.0 + logo_room(*under_logo), bounds.right - PADDING.0);
        let top = bounds.top + PADDING.1;
        let (label_ink, quiet_ink) = if *disabled {
            (palette.text_tertiary, palette.text_tertiary)
        } else {
            (palette.text_primary, palette.text_secondary)
        };
        let label_box = LogicalRect { left, top, right: left + room, bottom: top + BODY_LINE };
        context.draw_text(label, TextStyle::Body, label_box, label_ink, TextAlignment::Leading)?;
        if let Some(aside) = aside.as_ref().filter(|aside| Self::aside_fits(context, label, aside, room)) {
            let aside_left = left + context.measure_text(label, TextStyle::Body).width.ceil() + ASIDE_GAP;
            // On the label's baseline: the caption's line sits low in the
            // body's.
            let aside_box = LogicalRect { left: aside_left, top: top + 3.0, right: left + room, bottom: top + 3.0 + CAPTION_LINE };
            context.draw_text(aside, TextStyle::Caption, aside_box, quiet_ink, TextAlignment::Leading)?;
        }
        let mut below = top + BODY_LINE;
        for lines in Self::under_label(context, part, room) {
            below += BELOW_GAP;
            for line in lines {
                let line_box = LogicalRect { left, top: below, right: left + room, bottom: below + CAPTION_LINE };
                context.draw_text(&line, TextStyle::Caption, line_box, quiet_ink, TextAlignment::Leading)?;
                below += CAPTION_LINE;
            }
        }
        let center = top + BODY_LINE / 2.0;
        let box_ = LogicalRect {
            left: right - CHECKBOX_SIDE,
            top: center - CHECKBOX_SIDE / 2.0,
            right,
            bottom: center + CHECKBOX_SIDE / 2.0,
        };
        draw_checkbox(context, palette, self.style, box_, *on, *disabled)?;
        if !*disabled {
            // The box first, where the focus ring goes; then the whole line.
            self.hits.push((box_, Target::Check(*check)));
            self.hits.push((bounds, Target::Check(*check)));
        }
        Ok(())
    }
}

/// How far in an option's words start when they line up with a row that has a
/// logo.
fn logo_room(under_logo: bool) -> f32 {
    if under_logo { LOGO_ROOM } else { 0.0 }
}
