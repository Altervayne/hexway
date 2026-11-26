//! The line a popped-out bar leaves on its edge while it hides: a thin
//! quiet rule the bar's length, or one segment under each hidden island of an
//! islands bar, the corridor's short orange segment where the
//! Start button sits, and a bead where an app calls for the person, in its
//! call's colour and its lane's shape: whole for attention, notched for an
//! error, two dashes for a pause. Drawn into a click-through strip along the
//! edge, so the line never takes a click and a hidden bar repaints nothing.

// -- Crate Imports --
use crate::config::DockEdge;
use crate::render::theme::InstrumentPalette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::bar::CallKind;

/// The strip's thickness: the line, and the bead standing proud of it.
pub const EDGE_LINE_BAND: f32 = 4.0;
const LINE: f32 = 2.0;
const CORRIDOR_LENGTH: f32 = 16.0;
const BEAD_LENGTH: f32 = 12.0;
const BEAD: f32 = 4.0;
/// The line's opacity: present, never loud.
const LINE_ALPHA: f32 = 0.6;

/// What the line shows.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeLine {
    pub edge: DockEdge,
    /// The rule itself; off, only the beads show.
    pub rule: bool,
    /// Where the rule runs along the bar, start and end: `None` for the
    /// bar's whole length.
    pub spans: Option<Vec<(f32, f32)>>,
    /// The middle of the Start button along the bar, for the corridor.
    pub corridor: Option<f32>,
    /// The middle of each button that calls for the person, and its call.
    pub beads: Vec<(f32, CallKind)>,
}

/// The pieces of a bead of `kind`, from and to, along its 12 DIP from its
/// start.
fn bead_pieces(kind: CallKind) -> &'static [(f32, f32)] {
    match kind {
        CallKind::Attention => &[(0.0, BEAD_LENGTH)],
        CallKind::Error => &[(0.0, 6.0), (8.0, BEAD_LENGTH)],
        CallKind::Paused => &[(1.0, 5.0), (7.0, 11.0)],
    }
}

/// Draw `line` filling its strip.
pub fn draw_edge_line(
    context: &mut RenderContext<'_>,
    palette: &InstrumentPalette,
    line: &EdgeLine,
) -> Result<(), RenderError> {
    let size = context.bar_size();
    let horizontal = line.edge.is_horizontal();
    let length = if horizontal { size.width } else { size.height };
    // A piece along the bar from `start` to `end`, `depth` thick from the
    // screen edge.
    let piece = |start: f32, end: f32, depth: f32| match line.edge {
        DockEdge::Bottom => LogicalRect {
            left: start,
            top: size.height - depth,
            right: end,
            bottom: size.height,
        },
        DockEdge::Top => LogicalRect {
            left: start,
            top: 0.0,
            right: end,
            bottom: depth,
        },
        DockEdge::Left => LogicalRect {
            left: 0.0,
            top: start,
            right: depth,
            bottom: end,
        },
        DockEdge::Right => LogicalRect {
            left: size.width - depth,
            top: start,
            right: size.width,
            bottom: end,
        },
    };
    if line.rule {
        let pixel = context.dpi_scale().device_pixel();
        let whole = [(0.0, length)];
        let spans = line.spans.as_deref().unwrap_or(&whole);
        for (start, end) in spans {
            context.fill_rect(
                piece(*start, *end, LINE + pixel),
                palette.surface_base.with_alpha(LINE_ALPHA),
            )?;
            context.fill_rect(
                piece(*start, *end, LINE),
                palette.text_tertiary.with_alpha(LINE_ALPHA),
            )?;
        }
        if let Some(centre) = line.corridor {
            let half = CORRIDOR_LENGTH / 2.0;
            context.fill_rect(piece(centre - half, centre + half, LINE), palette.accent)?;
        }
    }
    for (centre, kind) in &line.beads {
        let start = centre - BEAD_LENGTH / 2.0;
        for (from, to) in bead_pieces(*kind) {
            context.fill_rect(piece(start + from, start + to, BEAD), kind.color(palette))?;
        }
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BEAD_LENGTH, bead_pieces};
    use crate::ui::bar::CallKind;

    #[test]
    fn a_bead_takes_its_lane_s_shape_whole_notched_or_dashed() {
        assert_eq!(bead_pieces(CallKind::Attention), [(0.0, 12.0)]);
        assert_eq!(bead_pieces(CallKind::Error), [(0.0, 6.0), (8.0, 12.0)], "the notch");
        assert_eq!(bead_pieces(CallKind::Paused), [(1.0, 5.0), (7.0, 11.0)], "two dashes");
        for kind in [CallKind::Attention, CallKind::Error, CallKind::Paused] {
            assert!(bead_pieces(kind).iter().all(|(from, to)| 0.0 <= *from && from < to && *to <= BEAD_LENGTH), "{kind:?}");
        }
    }
}
