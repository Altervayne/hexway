//! What an applied layout edit says about itself: its label, what Start
//! announces, and where Start looks afterwards.

// -- Crate Imports --
use super::places::address_of;
use super::tree::{NodeId, Tree};
use super::words::{EditLabel, EditSaid};
use super::{ItemAddress, TabAddress};

/// What an applied edit says about itself.
pub(super) struct Applied {
    pub(super) label: EditLabel,
    pub(super) announcement: Vec<EditSaid>,
    pub(super) page: Option<usize>,
    pub(super) focus: Option<ItemAddress>,
    pub(super) to_name: Option<ItemAddress>,
    /// The node `focus` names, so its record can be filled in once written.
    pub(super) focus_id: Option<NodeId>,
    /// A tab the edit made, in the panel `focus` names, and its node.
    pub(super) to_name_tab: Option<(TabAddress, NodeId)>,
}

impl Applied {
    pub(super) fn labelled(label: EditLabel) -> Applied {
        Applied {
            label,
            announcement: Vec::new(),
            page: None,
            focus: None,
            to_name: None,
            focus_id: None,
            to_name_tab: None,
        }
    }
}

/// Look at `id` afterwards.
pub(super) fn focus_on(tree: &Tree, id: &NodeId, applied: &mut Applied) {
    applied.focus = address_of(tree, id);
    applied.focus_id = Some(id.clone());
    applied.page = applied.focus.as_ref().map(|address| address.page);
}
