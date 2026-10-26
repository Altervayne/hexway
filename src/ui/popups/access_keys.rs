//! A menu's access keys: a typed letter answers the rows shown (the open
//! list's own, while one is open), ahead of any typing into a field. One row
//! answering chooses it, Shift from the key going with it; several move the
//! mark to the next of them; a row that cannot act never answers. A menu
//! opened by the keyboard marks no row until an arrow does, as Windows'. The
//! letters are underlined only while Windows underlines access keys.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::flyout::WindowFlyout;
use super::flyout_events::FlyoutOutcome;
use super::rows::FlyoutRow;
use crate::ui::copy::Access;

impl WindowFlyout {
    /// What `typed` does as an access key, at `now`; `None` when no row
    /// answers it.
    pub(super) fn answer_access(&mut self, typed: char, now: Instant) -> Option<FlyoutOutcome> {
        let answering: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                matches!(row, FlyoutRow::Action { access: Some(access), note: None, .. } if access.answers(typed))
            })
            .map(|(index, _)| index)
            .collect();
        match answering.as_slice() {
            [] => None,
            [only] => {
                self.selected = Some(*only);
                Some(self.choose(*only, false, now, false))
            }
            several => {
                let next = several.iter().find(|index| Some(**index) > self.selected).or(several.first());
                self.selected = next.copied();
                self.mark_by_keys = true;
                self.reveal_selected();
                Some(FlyoutOutcome {
                    redraw: true,
                    ..FlyoutOutcome::default()
                })
            }
        }
    }

    /// The same surface with no row marked, until an arrow marks one.
    pub fn without_mark(mut self) -> WindowFlyout {
        self.selected = None;
        self
    }

    /// The same surface underlining its access keys or not, as Windows'
    /// "Underline access keys" says; the keys answer either way.
    pub fn with_access_cues(mut self, cues: bool) -> WindowFlyout {
        self.access_cues = cues;
        self
    }

    /// Where the underline of `access` goes in its label, while access keys
    /// are underlined.
    pub(super) fn underline_at(&self, access: Option<Access>) -> Option<usize> {
        access.and_then(|access| access.at).filter(|_| self.access_cues)
    }

    /// Shift is held at the input about to be answered, as its own event says.
    pub fn set_shift(&mut self, held: bool) {
        self.shift = held;
        if let Some(child) = self.child.as_mut() {
            child.set_shift(held);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::flyout::{FlyoutKind, WindowFlyout};
    use super::super::flyout_events::{FlyoutChoice, FlyoutKey};
    use super::super::quick_link::{QuickLinkFacts, QuickLinkItem, QuickLinkScope, quick_link_rows};
    use super::super::menu_action::MenuAction;
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::ui::copy::{Access, Phrase};
    use crate::ui::popups::rows::FlyoutRow;

    fn menu(scope: QuickLinkScope) -> WindowFlyout {
        let rows = quick_link_rows(scope, &QuickLinkFacts::default(), Catalog::english());
        WindowFlyout::new(FlyoutKind::QuickLink, rows, BarStyle::Premium, None, Catalog::english()).without_mark()
    }

    fn row(label: &str, letter: char, note: Option<&str>) -> FlyoutRow {
        FlyoutRow::Action {
            action: MenuAction::Cancel,
            label: label.to_owned(),
            note: note.map(str::to_owned),
            separated: false,
            confirm: None,
            access: Some(Access { letter, at: Some(0) }),
        }
    }

    #[test]
    fn a_letter_chooses_its_row_whatever_its_case_and_shift_goes_with_it() {
        let mut top = menu(QuickLinkScope::Top);
        assert_eq!(top.selected, None, "no row marked until an arrow");
        let run = top.on_key(FlyoutKey::Character('r'));
        assert_eq!(run.choice, Some(FlyoutChoice::Action(MenuAction::QuickLink(QuickLinkItem::Run))));
        let opens = top.on_key(FlyoutKey::Character('U'));
        assert_eq!(opens.choice, Some(FlyoutChoice::Action(MenuAction::QuickLink(QuickLinkItem::ShutDownOrSignOut))));
        let mut power = menu(QuickLinkScope::Power);
        power.set_shift(true);
        let asked = power.on_key(FlyoutKey::Character('U'));
        assert!(asked.choice.is_none() && power.confirm.as_ref().is_some_and(|confirm| confirm.shifted));
        assert_eq!(power.confirm.as_ref().map(|confirm| confirm.question.as_str()), Some("Shut down completely?"));
        let mut plain = menu(QuickLinkScope::Power);
        plain.on_key(FlyoutKey::Character('u'));
        assert_eq!(plain.confirm.as_ref().map(|confirm| confirm.question.as_str()), Some("Shut down?"));
    }

    #[test]
    fn shift_at_either_click_of_a_confirm_names_the_other_way() {
        let shut_down = Some(FlyoutChoice::Action(MenuAction::QuickLink(QuickLinkItem::ShutDown)));
        // Shift at the row, a plain Enter; a plain row, Shift at the Enter;
        // Shift at neither.
        let mut menus = [(true, false), (false, true), (false, false)].map(|(at_row, at_accept)| {
            let mut power = menu(QuickLinkScope::Power);
            power.set_shift(at_row);
            power.on_key(FlyoutKey::Character('u'));
            (power, at_accept)
        });
        std::thread::sleep(Duration::from_millis(350));
        let shifts = menus.each_mut().map(|(power, at_accept)| {
            power.set_shift(*at_accept);
            let accepted = power.on_key(FlyoutKey::Enter { repeat: false });
            assert_eq!(accepted.choice, shut_down);
            accepted.shift
        });
        assert_eq!(shifts, [true, true, false]);
    }

    #[test]
    fn a_shared_letter_moves_the_mark_a_row_that_cannot_act_never_answers_and_other_text_falls_through() {
        let rows = vec![row("Alpha", 'a', None), row("Also", 'a', None), row("Busy", 'b', Some("Off"))];
        let mut flyout = WindowFlyout::new(FlyoutKind::QuickLink, rows, BarStyle::Premium, None, Catalog::english()).without_mark();
        assert!(flyout.on_key(FlyoutKey::Character('a')).choice.is_none());
        assert_eq!(flyout.selected, Some(0));
        flyout.on_key(FlyoutKey::Character('a'));
        assert_eq!(flyout.selected, Some(1), "the next of them");
        flyout.on_key(FlyoutKey::Character('a'));
        assert_eq!(flyout.selected, Some(0), "round to the first");
        assert!(flyout.on_key(FlyoutKey::Character('b')).choice.is_none(), "off, with its reason");
        assert_eq!(flyout.selected, Some(0), "a row that cannot act is never marked by its key");
        let close = vec![FlyoutRow::Action {
            action: MenuAction::CloseAll,
            label: "Close all".to_owned(),
            note: None,
            separated: false,
            confirm: Some(Phrase::verbatim("Close all?")),
            access: None,
        }];
        let mut menu = WindowFlyout::new(FlyoutKind::Menu, close, BarStyle::Premium, None, Catalog::english());
        assert!(!menu.on_key(FlyoutKey::Character('c')).redraw, "no key: nothing happens");
    }
}
