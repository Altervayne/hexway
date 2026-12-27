//! The pictures Settings' choices are shown as. Each is described by what it
//! shows and painted from that alone, so one already painted is drawn again
//! until something it shows changes (`kept`). They share one set of pieces:
//! the scene, the apps on it, and what a desktop's surfaces are made of. The
//! rows that offer a choice as pictures are laid out and drawn in `cards`,
//! the Preset row's own in `preset_cards`.

// Submodules.
mod band;
mod behaviour;
mod cards;
mod corner;
mod desk;
mod kept;
mod parts;
mod piece;
mod preset_cards;
mod ring;
mod scene;
mod sketch;
#[cfg(test)]
mod harness;
#[cfg(test)]
mod cards_tests;
#[cfg(test)]
mod drawn_tests;

// -- Crate Imports --
use super::colours::draw_material;
use super::dock_room_picture::draw_room;
use super::modules_page::draw_module_picture;
use crate::config::{ColourMode, DockRoom, Module};
use crate::render::theme::{GlassBar, Palette};
use crate::render::{Color, Error as RenderError, LogicalPoint, LogicalRect, OwnedPath, RenderContext};
use crate::ring::Shape as RingShape;

pub(in crate::ui::settings) use cards::{cards_size, keys_size, look_now};
pub(in crate::ui::settings) use kept::KeptPictures;
pub(in crate::ui::settings) use parts::{Look, Style, TOP};
use parts::Placed;
pub(in crate::ui::settings) use piece::Piece;
pub use preset_cards::PresetLook;
pub(in crate::ui::settings) use preset_cards::{chosen_preset, kept_by_hand, preset_in_use, preset_stop, saved_preset_edits};
pub(in crate::ui::settings) use scene::{draw_app, draw_scene};
pub(in crate::ui::settings) use sketch::Sketch;

/// The line between the two halves of the mode that follows Windows.
const DIAGONAL: f32 = 1.5;

/// One picture, by everything it shows.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui::settings) enum Picture {
    /// The corner of a look's bar with a menu over it.
    Corner(Look),
    /// A look's desktop, with an app's window, or with a dock's Start menu.
    Desk { look: Look, window: bool, menu: bool },
    /// One corner of a surface in a style.
    Piece(Palette, Style, Piece),
    /// The desktop on the dark ground, on the light one, or half and half.
    Mode { dark: Box<Look>, light: Box<Look>, mode: ColourMode },
    /// A bar with a button per app, or per window, with or without titles.
    Grouping { look: Look, per_app: bool, labelled: bool },
    /// What a hidden bar leaves on the edge.
    Hidden { look: Look, line: bool },
    Ring(Palette, RingShape),
    /// A bar and a dock of one glass.
    Material(Box<GlassBar>),
    /// What a look's dock does for a window, that far through its play.
    Room { look: Look, way: DockRoom, played: f32 },
    /// What a module does.
    Module(Palette, Module),
    /// Nothing yet: the place of a preset to be saved.
    Save,
}

impl Picture {
    /// Whether it draws its own corners rather than taking the card's.
    fn cuts_itself(&self) -> bool {
        matches!(self, Picture::Material(_))
    }

    /// Whether the next frame shows it changed, so keeping it would be for
    /// nothing.
    fn passes(&self) -> bool {
        matches!(self, Picture::Room { played, .. } if *played < 1.0)
    }

    /// Draw it in `view`.
    fn paint(&self, context: &mut RenderContext<'_>, view: LogicalRect) -> Result<(), RenderError> {
        let size = (view.width(), view.height());
        match self {
            Picture::Corner(look) => on_scene(context, view, |sketch| sketch.corner(look, size)),
            Picture::Desk { look, window, menu } => desk::draw_desk(context, view, look, (*window, *menu)),
            Picture::Piece(palette, style, piece) => on_scene(context, view, |sketch| sketch.piece(palette, (*style, *piece), size)),
            Picture::Mode { dark, light, mode } => draw_mode(context, view, (dark, light), *mode),
            Picture::Grouping { look, per_app, labelled } => {
                on_scene(context, view, |sketch| sketch.grouping(look, (*per_app, *labelled), size))
            }
            Picture::Hidden { look, line } => on_scene(context, view, |sketch| sketch.hidden(look, *line, size)),
            Picture::Ring(palette, shape) => on_scene(context, view, |sketch| sketch.ring(palette, *shape, size)),
            Picture::Material(glass) => draw_material(context, view, glass),
            Picture::Room { look, way, played } => on_scene(context, view, |sketch| draw_room(sketch, look, size, (*way, *played))),
            Picture::Module(palette, module) => draw_module_picture(context, view, palette, *module),
            Picture::Save => Ok(()),
        }
    }
}

/// The scene in `view`, and `body` over it in the picture's own coordinates.
fn on_scene(
    context: &mut RenderContext<'_>,
    view: LogicalRect,
    body: impl FnOnce(&mut Sketch<'_, '_>) -> Result<(), RenderError>,
) -> Result<(), RenderError> {
    draw_scene(context, view)?;
    body(&mut Sketch { context, corner: LogicalPoint { x: view.left, y: view.top }, scale: 1.0 })
}

fn draw_mode(
    context: &mut RenderContext<'_>,
    view: LogicalRect,
    (dark, light): (&Look, &Look),
    mode: ColourMode,
) -> Result<(), RenderError> {
    let draw = |context: &mut RenderContext<'_>, look: &Look| desk::draw_desk(context, view, look, (true, false));
    match mode {
        ColourMode::Dark => return draw(context, dark),
        ColourMode::Light => return draw(context, light),
        ColourMode::System => draw(context, light)?,
    }
    let head = LogicalPoint { x: view.right, y: view.top };
    let foot = LogicalPoint { x: view.left, y: view.bottom };
    let mut half = OwnedPath::new();
    half.move_to(head).line_to(LogicalPoint { x: view.right, y: view.bottom }).line_to(foot).close();
    context.with_path_clip(&half, |context| draw(context, dark))?;
    context.draw_line(foot, head, DIAGONAL, Color::from_rgb8(0xFF, 0xFF, 0xFF))
}
