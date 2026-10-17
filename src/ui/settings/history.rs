//! Where Back and Forward go in the settings window: a list of steps, each a
//! place (a page, a search's results, an open record) with the scroll and
//! the focus it was left at. A new step drops the steps ahead of it; a step
//! to the place already shown is none; walking the rail moves one step
//! however far it goes. Thirty steps at most, the oldest dropped. A step
//! whose place is gone is skipped. Nothing is kept once the window closes.

// -- Crate Imports --
use super::pages::Page;
use super::target::Target;

/// How many steps the history keeps.
pub(in crate::ui) const HISTORY_STEPS: usize = 30;

/// A record a step opens: a routine or quick command by its section, a hive
/// by its id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Record {
    Routine(String),
    Hive(String),
}

/// One place the window showed, and how it was left.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct Step {
    pub(in crate::ui) page: Page,
    /// The query while the step is a search's results; empty on a page.
    pub(in crate::ui) query: String,
    pub(in crate::ui) record: Option<Record>,
    /// The screen the Screens page set up, by device name.
    pub(in crate::ui) screen: Option<String>,
    pub(in crate::ui) scroll: f32,
    pub(in crate::ui) focus: Option<Target>,
    /// Made by walking the rail: the next walk moves it on.
    pub(in crate::ui) walk: bool,
}

impl Step {
    /// `page` from its top, the focus on `focus`.
    pub(in crate::ui) fn page(page: Page, focus: Option<Target>) -> Step {
        Step {
            page,
            query: String::new(),
            record: None,
            screen: None,
            scroll: 0.0,
            focus,
            walk: false,
        }
    }

    /// Whether both steps show the same place.
    fn same_place(&self, other: &Step) -> bool {
        self.page == other.page && self.query == other.query && self.record == other.record
    }
}

/// The steps, and the one shown.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct History {
    steps: Vec<Step>,
    index: usize,
}

impl History {
    pub(in crate::ui) fn new(first: Step) -> History {
        History {
            steps: vec![first],
            index: 0,
        }
    }

    pub(in crate::ui) fn current(&self) -> &Step {
        &self.steps[self.index]
    }

    pub(in crate::ui) fn current_mut(&mut self) -> &mut Step {
        &mut self.steps[self.index]
    }

    /// Put `first` in place of the only step: where a window that has shown
    /// nothing yet opens.
    pub(in crate::ui) fn restart(&mut self, first: Step) {
        *self = History::new(first);
    }

    /// Take a step to `next`. A step to the place shown is none: it only
    /// takes `next`'s focus, and the steps ahead stay. Returns whether a step
    /// was taken.
    pub(in crate::ui) fn push(&mut self, next: Step) -> bool {
        if self.current().same_place(&next) {
            let current = self.current_mut();
            current.focus = next.focus;
            current.walk = false;
            return false;
        }
        self.steps.truncate(self.index + 1);
        self.steps.push(next);
        if self.steps.len() > HISTORY_STEPS {
            self.steps.remove(0);
        }
        self.index = self.steps.len() - 1;
        true
    }

    /// Walk the rail to `next`: the walk's own step moves, else one is taken.
    pub(in crate::ui) fn walk(&mut self, next: Step) {
        if self.current().walk {
            self.steps.truncate(self.index + 1);
            *self.current_mut() = Step { walk: true, ..next };
            self.collapse();
        } else if !self.push(Step { walk: true, ..next }) {
            self.current_mut().walk = true;
        }
    }

    /// Fold the step shown into the one before when both show the same place
    /// (a walk that came back, a record closed by hand), so Back always moves.
    pub(in crate::ui) fn collapse(&mut self) {
        if self.index == 0 || !self.steps[self.index - 1].same_place(self.current()) {
            return;
        }
        let shown = self.steps.remove(self.index);
        self.index -= 1;
        let kept = self.current_mut();
        kept.scroll = shown.scroll;
        kept.focus = shown.focus;
        kept.screen = shown.screen;
        kept.walk = false;
    }

    /// Whether Back has a step to go to, `gone` naming the places that no
    /// longer exist.
    pub(in crate::ui) fn can_go_back(&self, gone: impl Fn(&Step) -> bool) -> bool {
        self.steps[..self.index].iter().any(|step| !gone(step))
    }

    /// Go back to the nearest step whose place still exists.
    pub(in crate::ui) fn back(&mut self, gone: impl Fn(&Step) -> bool) -> Option<&Step> {
        let index = (0..self.index).rev().find(|index| !gone(&self.steps[*index]))?;
        self.index = index;
        Some(self.current())
    }

    /// Go forward to the nearest step whose place still exists.
    pub(in crate::ui) fn forward(&mut self, gone: impl Fn(&Step) -> bool) -> Option<&Step> {
        let index = (self.index + 1..self.steps.len()).find(|index| !gone(&self.steps[*index]))?;
        self.index = index;
        Some(self.current())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HISTORY_STEPS, History, Record, Step};
    use crate::ui::settings::pages::Page;
    use crate::ui::settings::rows::RowId;
    use crate::ui::settings::target::Target;

    fn page(page: Page) -> Step {
        Step::page(page, Some(Target::Nav(page)))
    }

    fn shown(history: &History) -> Page {
        history.current().page
    }

    const NOTHING_GONE: fn(&Step) -> bool = |_| false;

    #[test]
    fn back_and_forward_walk_the_steps_and_a_new_step_drops_the_ones_ahead() {
        let mut history = History::new(page(Page::Appearance));
        assert!(!history.can_go_back(NOTHING_GONE));
        history.push(page(Page::Bar));
        history.push(page(Page::QuickSettings));
        assert_eq!(history.back(NOTHING_GONE).map(|step| step.page), Some(Page::Bar));
        history.push(page(Page::Keyboard));
        assert!(history.forward(NOTHING_GONE).is_none(), "Quick settings is dropped");
        assert_eq!(history.back(NOTHING_GONE).map(|step| step.page), Some(Page::Bar));
        assert_eq!(history.back(NOTHING_GONE).map(|step| step.page), Some(Page::Appearance));
        assert!(history.back(NOTHING_GONE).is_none(), "the start of history stays put");
        assert_eq!(shown(&history), Page::Appearance);
        assert_eq!(history.forward(NOTHING_GONE).map(|step| step.page), Some(Page::Bar));
    }

    #[test]
    fn a_step_to_the_place_shown_is_none_and_takes_its_focus() {
        let mut history = History::new(page(Page::Screens));
        assert!(!history.push(Step::page(Page::Screens, Some(Target::Toggle(RowId::ScreenBar)))));
        assert!(!history.can_go_back(NOTHING_GONE));
        assert_eq!(history.current().focus, Some(Target::Toggle(RowId::ScreenBar)));
        let results = Step { query: "tray".to_owned(), ..page(Page::Screens) };
        assert!(history.push(results), "the same page's results are another place");
        let record = Step { record: Some(Record::Routine("routine.r1".to_owned())), ..page(Page::Commands) };
        history.push(page(Page::Commands));
        assert!(history.push(record), "an open record is another place");
    }

    #[test]
    fn walking_the_rail_is_one_step_wherever_it_stops() {
        let mut history = History::new(page(Page::QuickSettings));
        history.walk(page(Page::Tray));
        history.walk(page(Page::Start));
        assert_eq!(shown(&history), Page::Start);
        assert_eq!(history.back(NOTHING_GONE).map(|step| step.page), Some(Page::QuickSettings));
        history.push(page(Page::Hives));
        history.walk(page(Page::Keyboard));
        assert_eq!(history.back(NOTHING_GONE).map(|step| step.page), Some(Page::Hives), "a walk after a step starts its own");
    }

    #[test]
    fn the_history_keeps_thirty_steps_and_skips_places_that_are_gone() {
        let mut history = History::new(page(Page::Appearance));
        let pages = [Page::Bar, Page::Screens];
        for index in 0..40 {
            history.push(page(pages[index % 2]));
        }
        let mut count = 1;
        while history.back(NOTHING_GONE).is_some() {
            count += 1;
        }
        assert_eq!(count, HISTORY_STEPS);
        let mut history = History::new(page(Page::GetStarted));
        history.push(page(Page::Screens));
        history.push(page(Page::Bar));
        let gone = |step: &Step| step.page == Page::Screens;
        assert_eq!(history.back(gone).map(|step| step.page), Some(Page::GetStarted));
        let gone = |step: &Step| step.page == Page::GetStarted;
        assert!(!history.can_go_back(gone), "nothing but a finished Get started is behind");
        assert_eq!(history.forward(gone).map(|step| step.page), Some(Page::Screens));
    }

    #[test]
    fn a_walk_back_to_the_step_before_folds_into_it_and_the_same_place_keeps_forward() {
        let mut history = History::new(page(Page::Appearance));
        history.push(page(Page::Hives));
        history.walk(page(Page::Keyboard));
        history.walk(page(Page::Hives));
        assert_eq!(history.back(NOTHING_GONE).map(|step| step.page), Some(Page::Appearance), "no second Hives");
        assert!(!history.push(page(Page::Appearance)), "the place shown");
        assert_eq!(history.forward(NOTHING_GONE).map(|step| step.page), Some(Page::Hives), "Forward is kept");
        history.push(Step { record: Some(Record::Hive("hive.h1".to_owned())), ..page(Page::Hives) });
        history.current_mut().record = None;
        history.collapse();
        assert_eq!(history.back(NOTHING_GONE).map(|step| step.page), Some(Page::Appearance));
    }
}
