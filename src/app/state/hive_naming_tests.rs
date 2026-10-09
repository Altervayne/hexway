//! The naming popover's Done: a hive that follows the default mode keeps
//! following it unless the person picks the other one.

#[cfg(test)]
mod tests {
    use crate::app::state::hive_naming::chosen_mode;
    use crate::config::HiveMode;

    #[test]
    fn the_mode_shown_and_left_alone_is_never_written() {
        assert_eq!(chosen_mode(None, HiveMode::OnTop, Some(false)), None);
        assert_eq!(chosen_mode(None, HiveMode::OnlyThis, Some(true)), None);
        assert_eq!(
            chosen_mode(Some(HiveMode::OnlyThis), HiveMode::OnlyThis, Some(true)),
            None
        );
        assert_eq!(chosen_mode(None, HiveMode::OnTop, None), None);
    }

    #[test]
    fn the_other_mode_picked_is_written() {
        assert_eq!(
            chosen_mode(None, HiveMode::OnTop, Some(true)),
            Some(HiveMode::OnlyThis)
        );
        assert_eq!(
            chosen_mode(Some(HiveMode::OnlyThis), HiveMode::OnlyThis, Some(false)),
            Some(HiveMode::OnTop)
        );
    }
}
