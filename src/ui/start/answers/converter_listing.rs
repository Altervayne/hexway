//! The units of a kind as the converter window lists them: grouped by the
//! kind's browsing groups in its own order, then by size.

// -- Crate Imports --
use super::converter_core::{CategoryRef, UnitRef};
use super::unit_table::{Context, units};

/// The units of `category` in the order a picker lists them: by browsing
/// group, in the kind's order of groups, then by size (a kind that keeps the
/// table's order, by its place in the table).
pub(in crate::ui) fn units_of(category: CategoryRef) -> Vec<UnitRef> {
    let table = units();
    let members: Vec<usize> = (0..table.len()).filter(|&at| table[at].category() == category.0).collect();
    let order = category.0.group_order();
    let group_rank = |at: usize| {
        let group = table[at].group();
        order.iter().position(|held| *held == group).or_else(|| {
            members.iter().position(|&other| table[other].group() == group).map(|place| order.len() + place)
        })
    };
    let size = |at: usize| match category.0.keeps_table_order() {
        true => at as f64,
        false => table[at].base_of(1.0, Context::default()).unwrap_or(f64::MAX),
    };
    let mut listed = members.clone();
    listed.sort_by(|&left, &right| {
        group_rank(left)
            .cmp(&group_rank(right))
            .then(size(left).partial_cmp(&size(right)).unwrap_or(std::cmp::Ordering::Equal))
    });
    listed.into_iter().map(UnitRef).collect()
}
