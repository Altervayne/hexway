//! Laying items in lines: as many as fit in the room on each line, in order,
//! the next line taking the rest. A control too wide for its column wraps
//! this way instead of running past it.

// -- Std Imports --
use std::ops::Range;

/// The items of `widths`, `gap` apart, in lines no wider than `room`. An
/// item wider than the room has a line of its own.
pub(in crate::ui) fn flow(widths: &[f32], gap: f32, room: f32) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut line_width = 0.0;
    for (index, width) in widths.iter().enumerate() {
        if index > start && line_width + gap + width > room {
            lines.push(start..index);
            start = index;
            line_width = 0.0;
        }
        line_width += if index > start { gap + width } else { *width };
    }
    if start < widths.len() {
        lines.push(start..widths.len());
    }
    lines
}

/// The widest of `lines`, for items of `widths` `gap` apart.
pub(in crate::ui) fn widest_line(widths: &[f32], gap: f32, lines: &[Range<usize>]) -> f32 {
    lines
        .iter()
        .map(|line| {
            widths[line.clone()].iter().sum::<f32>() + gap * line.len().saturating_sub(1) as f32
        })
        .fold(0.0, f32::max)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{flow, widest_line};

    #[test]
    fn items_fill_each_line_in_order_and_a_wide_one_stands_alone() {
        let widths = [40.0, 40.0, 40.0, 200.0, 10.0];
        let lines = flow(&widths, 10.0, 100.0);
        assert_eq!(lines, [0..2, 2..3, 3..4, 4..5]);
        assert_eq!(widest_line(&widths, 10.0, &lines), 200.0);
        assert_eq!(flow(&widths, 10.0, 1000.0).len(), 1);
        assert!(flow(&[], 10.0, 100.0).is_empty());
    }
}
