//! What the pointer and the keys do in the installer's window. Tab and
//! Shift+Tab walk the controls (only a confirm's two answers while it asks),
//! Space acts on the focus, Enter acts on a focused button or else the
//! page's primary, Esc and the close box back out of a confirm or press the
//! page's way out. Nothing acts on a control the page disables or no longer
//! shows. A confirm opens with the focus on its safe answer and
//! accepts only an input that began after it armed. A primary button acts
//! once: the second click of a double click lands on the next page and is
//! ignored.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::InstallerView;
use super::footer::language_choices;
use super::target::{CheckId, InstallerAction, Target};
use super::tools_page::keeps_history;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::start::{StartButton, StartKey, StartKeyEvent, StartPointerEvent};

/// How long and how near a second press is taken for the end of a double
/// click on a primary button.
pub(super) const GUARD_TIME: Duration = Duration::from_millis(300);
const GUARD_SPOT: f32 = 8.0;
/// How far a wheel notch and an arrow key scroll the body.
const NOTCH: f32 = 64.0;
const ARROW_STEP: f32 = 40.0;
/// The room kept above and below a control Tab brings into view.
pub(super) const IN_VIEW_MARGIN: f32 = 8.0;

/// What an input did: whether to draw again, and what to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallerOutcome {
    pub redraw: bool,
    pub action: InstallerAction,
}

impl InstallerOutcome {
    pub(super) fn redraw(redraw: bool) -> Self {
        InstallerOutcome { redraw, action: InstallerAction::None }
    }

    pub(super) fn action(action: InstallerAction) -> Self {
        InstallerOutcome { redraw: true, action }
    }
}

/// How an activation came about.
#[derive(Clone, Copy, Debug)]
pub(super) struct Via {
    pub(super) pointer: bool,
    pub(super) enter: bool,
    pub(super) began: Instant,
}

impl InstallerView {
    /// Fold one pointer event in.
    pub fn on_pointer(&mut self, event: StartPointerEvent, now: Instant) -> InstallerOutcome {
        match event {
            StartPointerEvent::Moved { position } => {
                let hover = self.hit_at(position);
                let changed = hover != self.hover;
                self.hover = hover;
                InstallerOutcome::redraw(changed)
            }
            StartPointerEvent::Exited => InstallerOutcome::redraw(self.hover.take().is_some()),
            StartPointerEvent::Pressed { position, button: StartButton::Primary, .. } => {
                if self.guard.is_some_and(|(until, spot)| now < until && near(spot, position)) {
                    self.pressed = None;
                    return InstallerOutcome::redraw(false);
                }
                self.pressed = self.hit_at(position);
                self.focus_visible = false;
                if let Some(target) = self.pressed.filter(|target| !matches!(target, Target::Minimize | Target::Close)) {
                    self.focus = Some(target);
                }
                InstallerOutcome::redraw(true)
            }
            StartPointerEvent::Released { position, button: StartButton::Primary, .. } => {
                let Some(pressed) = self.pressed.take() else {
                    return InstallerOutcome::redraw(false);
                };
                let released = self.hit_at(position);
                // A press on a language acts on it; the release may land on
                // the track beside it.
                let lands = released == Some(pressed)
                    || matches!((pressed, released), (Target::Language(_), Some(Target::Language(_))));
                if !lands {
                    return InstallerOutcome::redraw(true);
                }
                self.activate(pressed, Via { pointer: true, enter: false, began: now })
            }
            StartPointerEvent::Wheel { delta, .. } => self.scroll_by(-(delta as f32) / 120.0 * NOTCH),
            StartPointerEvent::CaptureLost => InstallerOutcome::redraw(self.pressed.take().is_some()),
            _ => InstallerOutcome::redraw(false),
        }
    }

    /// Fold one key in.
    pub fn on_key(&mut self, event: StartKeyEvent, now: Instant) -> InstallerOutcome {
        let via = Via { pointer: false, enter: false, began: now };
        match event {
            StartKeyEvent::Character(' ') => match self.focus.filter(|_| self.focus_visible) {
                Some(target) => self.activate(target, via),
                None => InstallerOutcome::redraw(false),
            },
            StartKeyEvent::Released(StartKey::Enter) => match self.confirm.as_mut() {
                Some((_, arming)) => InstallerOutcome::redraw(arming.enter_released()),
                None => InstallerOutcome::redraw(false),
            },
            StartKeyEvent::Pressed { key, modifiers, repeat } => match key {
                StartKey::Tab => self.move_focus(!modifiers.shift),
                StartKey::Escape => self.escape(via),
                // Never a repeat: a held Enter acts once.
                StartKey::Enter if !repeat => self.enter(now),
                StartKey::Left | StartKey::Right if matches!(self.focus, Some(Target::Language(_))) => {
                    let index = if key == StartKey::Left { 0 } else { language_choices().len().saturating_sub(1) };
                    self.activate(Target::Language(index), via)
                }
                StartKey::Up => self.scroll_by(-ARROW_STEP),
                StartKey::Down => self.scroll_by(ARROW_STEP),
                StartKey::PageUp => self.scroll_by(-(self.body.height() - ARROW_STEP)),
                StartKey::PageDown => self.scroll_by(self.body.height() - ARROW_STEP),
                _ => InstallerOutcome::redraw(false),
            },
            _ => InstallerOutcome::redraw(false),
        }
    }

    /// The close box, or Alt+F4: what Esc does.
    pub fn on_close_box(&mut self, now: Instant) -> InstallerOutcome {
        self.escape(Via { pointer: true, enter: false, began: now })
    }

    /// Enter: a confirm's focused answer, a focused button, else the
    /// primary.
    fn enter(&mut self, now: Instant) -> InstallerOutcome {
        let via = Via { pointer: false, enter: true, began: now };
        if let Some((_, arming)) = self.confirm.as_mut() {
            if self.focus == Some(Target::ConfirmYes) {
                if !arming.is_armed(now) {
                    arming.enter_pressed(now);
                    return InstallerOutcome::redraw(true);
                }
                return self.activate(Target::ConfirmYes, via);
            }
            return self.activate(Target::ConfirmNo, via);
        }
        if let Some(target) = self.focus.filter(|target| self.focus_visible && target.is_button()) {
            return self.activate(target, via);
        }
        match self.spec().buttons.iter().find(|button| button.primary && !button.disabled) {
            Some(button) => self.activate(Target::Button(button.id), via),
            None => InstallerOutcome::redraw(false),
        }
    }

    /// Esc: back out of a confirm, else press the page's way out.
    pub(super) fn escape(&mut self, via: Via) -> InstallerOutcome {
        if self.confirm.is_some() {
            return self.close_confirm();
        }
        match self.spec().buttons.iter().find(|button| button.escape && !button.disabled) {
            Some(button) => self.activate(Target::Button(button.id), via),
            None => InstallerOutcome::redraw(false),
        }
    }

    /// Act on `target`.
    pub(super) fn activate(&mut self, target: Target, via: Via) -> InstallerOutcome {
        let asking = matches!(target, Target::ConfirmYes | Target::ConfirmNo | Target::Minimize | Target::Close);
        if (self.confirm.is_some() && !asking) || !self.can_act(target) {
            return InstallerOutcome::redraw(false);
        }
        match target {
            Target::Minimize => InstallerOutcome::action(InstallerAction::Minimize),
            Target::Close => self.escape(via),
            Target::ConfirmYes => self.accept_confirm(via),
            Target::ConfirmNo => self.close_confirm(),
            Target::Language(index) => {
                self.focus = Some(Target::Language(index));
                match language_choices().get(index) {
                    Some((tag, _)) if *tag != self.catalog.tag() => {
                        InstallerOutcome::action(InstallerAction::Language((*tag).to_owned()))
                    }
                    _ => InstallerOutcome::redraw(true),
                }
            }
            Target::Check(check) => {
                self.focus = Some(target);
                let choices = &mut self.choices;
                match check {
                    CheckId::StartMenu => choices.start_menu = !choices.start_menu,
                    CheckId::Desktop => choices.desktop = !choices.desktop,
                    CheckId::StartWithWindows => choices.start_with_windows = !choices.start_with_windows,
                    CheckId::OpenNow => choices.open_now = !choices.open_now,
                    CheckId::LookForUpdates => choices.look_for_updates = !choices.look_for_updates,
                    CheckId::RemoveSettings => {
                        choices.remove_settings = !choices.remove_settings;
                        choices.sheet &= choices.remove_settings;
                    }
                    CheckId::DeleteHistory => choices.delete_history = !choices.delete_history,
                    CheckId::Module(index) => {
                        choices.modules ^= 1 << index;
                        self.reveal = Some(check);
                        if keeps_history(&self.model.facts, index) {
                            // Asked for afresh each time Hexboard is unticked, and
                            // never by the second click of a double click, which
                            // may land on it.
                            choices.delete_history = false;
                            self.guard_target(target, via, self.double_click);
                        }
                    }
                }
                InstallerOutcome::redraw(true)
            }
            Target::Info => {
                self.focus = Some(target);
                self.choices.sheet = !self.choices.sheet;
                self.reveal = self.choices.sheet.then_some(CheckId::RemoveSettings);
                InstallerOutcome::redraw(true)
            }
            Target::TryAgainSpace => InstallerOutcome::action(InstallerAction::RecheckSpace),
            Target::ChangeFolder => {
                self.focus = Some(target);
                let title = self.catalog.text(super::copy::PICKER_TITLE).to_owned();
                InstallerOutcome::action(InstallerAction::ChangeFolder { title })
            }
            Target::ReadLicence => {
                self.focus = Some(target);
                InstallerOutcome::action(InstallerAction::ReadLicence)
            }
            Target::DefaultFolder => {
                // The button goes with the default folder: Change... takes
                // the focus it held.
                self.focus = Some(Target::ChangeFolder);
                InstallerOutcome::action(InstallerAction::DefaultFolder)
            }
            Target::Button(id) => self.press_button(id, via),
        }
    }

    /// Scroll the body by `step`.
    fn scroll_by(&mut self, step: f32) -> InstallerOutcome {
        let before = self.scroll;
        self.scroll = (self.scroll + step).clamp(0.0, self.scroll_limit()).round();
        InstallerOutcome::redraw(self.scroll != before)
    }

    /// The target at `point`; one in the body only inside the body's region.
    pub(super) fn hit_at(&self, point: LogicalPoint) -> Option<Target> {
        self.hits
            .iter()
            .filter(|(bounds, target)| contains(bounds, point) && (!target.in_body() || contains(&self.body, point)))
            .map(|(_, target)| *target)
            .next_back()
    }
}

fn contains(bounds: &LogicalRect, point: LogicalPoint) -> bool {
    bounds.contains(point)
}

/// Whether two presses are at nearly one spot.
fn near(spot: LogicalPoint, point: LogicalPoint) -> bool {
    (spot.x - point.x).abs() < GUARD_SPOT && (spot.y - point.y).abs() < GUARD_SPOT
}

