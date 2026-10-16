//! "Pick" for a member a click bound by guess, from its row on the hive's
//! card: a list of the windows it could be, which takes the focus, the bound
//! one marked. Choosing one binds the member to it, in memory only, and
//! places that member alone where the hive keeps it, recorded for put back
//! like any switch; the switch is never run again, and the line's Undo for
//! it stays. Esc keeps the automatic choice.

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_card::member_key;
use super::super::hive_state::{HiveState, SwitchUnderWay, candidates_of, expanded_path, hive_key};
use super::super::hive_words::hive_phrase;
use crate::app::hives::hive_steps::HiveStep;
use crate::app::hives::put_back::PutBackRecord;
use crate::app::hives::switch_members::{ConnectedRecord, place_target, switch_members};
use crate::platform::{ForeignWindow, WindowHandle, WindowSnapshot, snapshot_windows};
use crate::ui::copy::Phrase;
use crate::ui::{FlyoutKind, FlyoutRow, IconOf, WindowButtonHit, WindowFlyout};

impl SwitchUnderWay {
    /// Whether ending with nothing to say takes the line's Undo away: a
    /// switch's end does, a pick's leaves it.
    pub(in crate::app::state) fn withdraws_line_undo(&self) -> bool {
        !self.keeps_line
    }
}

impl HiveState {
    /// A pick placing `window` alone for the hive `hive`, named `name`: a
    /// switch of its own, recorded for put back from `desktop` and `front` as
    /// any switch is, whose end leaves the line as it is.
    pub(in crate::app::state) fn start_pick(
        &mut self,
        (hive, name): (String, Phrase),
        window: ForeignWindow,
        (desktop, front): (&[WindowSnapshot], Option<ForeignWindow>),
    ) -> SwitchUnderWay {
        let number = self.next_switch();
        self.put_back.push(PutBackRecord::of(number, desktop, front, &[window]));
        SwitchUnderWay {
            hive: Some(hive),
            name,
            number,
            windows: vec![window],
            keeps_line: true,
            ..SwitchUnderWay::default()
        }
    }
}

impl AppState {
    /// Open the list of windows the member `member` of the hive on `key`
    /// could be, beside the hive's button on `bar`.
    pub(in crate::app::state) fn pick_member_window(&mut self, bar: WindowHandle, key: u64, member: u64) {
        let Some(hive) = self.hive_of_key(key) else {
            return;
        };
        let Some(id) = hive.members.iter().find(|known| member_key(&known.id) == member).map(|known| known.id.clone()) else {
            return;
        };
        let (rows, mark) = {
            let candidates = candidates_of(&self.windows.model);
            let bound = self.hives.bindings.tentative(&hive, &candidates, &expanded_path);
            let held = bound.iter().find(|(known, _)| *known == id).and_then(|(_, at)| *at);
            let choices = self.hives.bindings.choices(&hive, &id, &candidates, &bound, &expanded_path);
            let mark = choices.iter().position(|at| Some(*at) == held);
            let rows: Vec<FlyoutRow> = choices
                .iter()
                .map(|at| {
                    let window = candidates[*at].window;
                    let title = candidates[*at].facts.title.to_owned();
                    FlyoutRow::Window {
                        id: window.bits() as u64,
                        own_icon: Some(IconOf::Window {
                            bits: window.bits(),
                            process_id: window.process_id(),
                        }),
                        icon: None,
                        initial: title.chars().next().unwrap_or('?'),
                        title,
                        active: Some(*at) == held,
                        hung: false,
                        closable: false,
                        badge: Default::default(),
                        card: Default::default(),
                    }
                })
                .collect();
            (rows, mark)
        };
        if rows.len() < 2 {
            return;
        }
        self.close_flyout(false);
        let style = self.settings.effective.look.start_style;
        let flyout = WindowFlyout::new(FlyoutKind::Picker, rows, style, mark, self.catalog()).for_member(&hive.id, &id);
        let return_to = self.windows.model.active().map(|entry| entry.window());
        self.open_flyout(bar, WindowButtonHit::Slot(hive_key(&hive.id)), flyout, return_to);
    }

    /// The window `bits` was picked for the member `member` of the hive
    /// `id`: it binds, and that member alone is placed.
    pub(in crate::app::state) fn on_member_picked(&mut self, id: &str, member: &str, bits: isize) {
        self.close_flyout(false);
        let Some(hive) = self.hive_named(id) else {
            return;
        };
        let screens: Vec<ConnectedRecord> = self
            .hive_screens()
            .into_iter()
            .map(|screen| (screen.record, screen.device_name))
            .collect();
        let placed = {
            let candidates = candidates_of(&self.windows.model);
            let Some(chosen) = candidates.iter().find(|candidate| candidate.window.bits() == bits) else {
                return;
            };
            self.hives.bindings.rebind(id, member, chosen);
            let bound = self.hives.bindings.tentative(&hive, &candidates, &expanded_path);
            let (members, _) = switch_members(&hive, &bound, &candidates, &screens);
            members.into_iter().find(|planned| planned.member == member)
        };
        self.hives.guessed.retain(|(hive, known)| hive != id || known != member);
        let Some(planned) = placed else {
            return;
        };
        let front = self.window_in_front();
        let named = (hive.id.clone(), hive_phrase(hive.name.as_deref()));
        let mut switch = self.hives.start_pick(named, planned.window, (&snapshot_windows(), front));
        let mut steps = vec![(planned.window, HiveStep::Restore)];
        if let Some(target) = &planned.target {
            steps.push((planned.window, HiveStep::Place(place_target(target))));
        }
        self.send_hive_steps(steps, &mut switch);
        self.hives.switch = Some(switch);
        self.finish_switch_if_done();
        self.refresh_window_lists();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::super::hive_state::{HiveState, SwitchUnderWay};
    use crate::platform::ForeignWindow;
    use crate::ui::copy::Phrase;

    #[test]
    fn a_pick_is_recorded_for_put_back_and_leaves_the_line_alone() {
        let mut hives = HiveState::default();
        let window = ForeignWindow::for_test(7, 3);
        let first = hives.start_pick(("h".to_owned(), Phrase::verbatim("H")), window, (&[], None));
        let second = hives.start_pick(("h".to_owned(), Phrase::verbatim("H")), window, (&[], None));
        assert_eq!((first.number, second.number), (1, 2), "each pick stops the switch before it");
        assert_eq!(second.windows, [window]);
        assert!(!second.withdraws_line_undo());
        assert!(SwitchUnderWay::default().withdraws_line_undo(), "a switch's end does");
        assert!(hives.put_back.take(second.number).is_some());
        assert!(hives.put_back.take(first.number).is_some());
    }
}
