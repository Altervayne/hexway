//! A rebuild's ask that ends unanswered: Cancel arranges the open members,
//! and going elsewhere moves nothing at all.

#[cfg(test)]
mod tests {
    use crate::app::state::hive_rebuild_ask::{AfterAsk, AskEnd, after_ask};

    #[test]
    fn cancel_arranges_the_open_members_only() {
        assert_eq!(after_ask(AskEnd::Cancelled), AfterAsk::ArrangeOpenMembers);
    }

    #[test]
    fn going_elsewhere_moves_nothing_at_all() {
        assert_eq!(after_ask(AskEnd::Dismissed), AfterAsk::Nothing);
    }
}
