//! The verbs a module's own program asks for (`hexpick.exe` the loupe,
//! `hexspan.exe` the ruler, `hexsnap.exe` the capture bar): handed to Hexway, each opens its
//! tool as its action does; in the module's own process, the launch's verb
//! opens it there. A verb is idempotent: while a session is open or its grab
//! under way, it stays as it is, never closed by a second launch. A module's
//! own process ends on its clock once nothing of it is open or on its way.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::surface_exit::SurfaceId;
use super::active_tool::ToolKind;
use super::snap_output::SnapOutput;
use crate::app::standalone::{Awaited, ModuleFacts, ModuleOpen, WORK_CAP, ends_now};
use crate::platform::{ForeignWindow, ModuleVerb, request_exit, take_module_verbs};

/// The tool `verb` opens.
fn tool_of(verb: ModuleVerb) -> ToolKind {
    match verb {
        ModuleVerb::Pick => ToolKind::Pick,
        ModuleVerb::Measure => ToolKind::Span,
        ModuleVerb::Snap => ToolKind::Snap,
    }
}

/// Whether a verb opens its tool: not while a session is open or its grab
/// is under way.
fn opens(session_open: bool, grab_waiting: bool) -> bool {
    !session_open && !grab_waiting
}

/// What a verb does now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VerbStep {
    /// Nothing: its tool or grab is under way.
    Skip,
    /// Open this tool.
    Toggle(ToolKind),
    /// Hexsnap's own trigger, as its hotkey goes: no grab opens over a
    /// recording, and a delay counting down is stopped.
    SnapTrigger,
}

/// What `verb` does with a session open, a grab under way, a recording
/// under way or a delay counting.
fn verb_step(verb: ModuleVerb, session_open: bool, grab_waiting: bool, recording: bool, delay: bool) -> VerbStep {
    match verb {
        ModuleVerb::Snap if recording || delay => VerbStep::SnapTrigger,
        _ if !opens(session_open, grab_waiting) => VerbStep::Skip,
        ModuleVerb::Snap => VerbStep::SnapTrigger,
        _ => VerbStep::Toggle(tool_of(verb)),
    }
}

impl AppState {
    /// Do what `verb` asks now.
    fn run_module_verb(&mut self, verb: ModuleVerb) {
        let tool = &self.screen_tool;
        let step = verb_step(verb, tool.session.is_some(), tool.waiting.is_some(), tool.recording.is_some(), tool.snap_delay.is_some());
        match step {
            VerbStep::Skip => {}
            VerbStep::Toggle(kind) => self.toggle_tool(kind),
            VerbStep::SnapTrigger => self.toggle_snap(),
        }
    }

    /// Open the tool of each verb handed over, unless one is open already;
    /// a module's own program refuses another module's verb, opening nothing,
    /// and Hexway one of a module that is not added.
    pub(in crate::app::state) fn on_module_verbs(&mut self) {
        for verb in take_module_verbs() {
            if self.role.hosts(verb.module()) && !self.refuses(tool_of(verb).needs()) {
                self.run_module_verb(verb);
            }
        }
    }

    /// In a module's own process: open the launch's tool, the focus going
    /// back to `return_to` when it closes.
    pub fn open_module_verb(&mut self, verb: ModuleVerb, return_to: Option<ForeignWindow>) {
        self.screen_tool.launch_return = return_to;
        self.run_module_verb(verb);
    }

    /// The work handed to workers a module's process waits for: a Recycle
    /// Bin request, a copy, a launch.
    fn history_work(&self) -> [Awaited; 3] {
        let [recycling, copying] = self.module_history.work_awaited();
        [recycling, copying, self.launches_awaited()]
    }

    /// What a module's process has open or on its way at `now`.
    fn module_open(&self, now: Instant) -> ModuleOpen {
        let (tool, panes) = (&self.screen_tool, &self.settings_app);
        ModuleOpen::from(ModuleFacts {
            session: tool.session.is_some(),
            grab_waiting: tool.waiting.is_some(),
            refreezing: tool.refreezing.is_some(),
            chip_shown: self.runs.chip.shown,
            chip_leaving: self.exits.is_leaving(SurfaceId::RunChip),
            windows: [
                panes.colour_window.is_some(),
                panes.instance.is_some(),
                panes.record.is_some(),
                panes.modules_window.is_some(),
                !self.snap_editors.open.is_empty(),
            ],
            snap_pending: tool.snap_pending.is_some(),
            snap_text: tool.snap_text.awaits(),
            snap_delay: tool.snap_delay.is_some(),
            snap_chip: tool.snap_chip.showing(),
            recording: tool.records(),
            snap_edit: self.snap_editors.owes_writes(),
            history_work: self.history_work().map(|work| work.holds(now)),
        })
    }

    /// End a module's own process once nothing of it is open: its loop ends,
    /// and the writers save what they hold as they drop. Work unanswered
    /// past its cap is given up on, and said.
    pub(in crate::app::state) fn end_module_when_idle(&mut self) {
        self.forget_lost_snap_answers();
        let now = Instant::now();
        if ends_now(self.module_open(now)) {
            if self.history_work().iter().any(|work| work.overdue(now)) {
                eprintln!("hexway: work handed to a worker went unanswered for {} s; the program ends without it", WORK_CAP.as_secs());
            }
            request_exit();
        }
    }

    /// The snap output worker ended with jobs owed: the capture and the text
    /// it was answering are let go, so nothing holds the program open for
    /// answers that will never come, and no editor waits for them.
    fn forget_lost_snap_answers(&mut self) {
        if !self.screen_tool.snap_output.as_ref().is_some_and(SnapOutput::has_ended) {
            return;
        }
        eprintln!("hexway: the snap output worker stopped, so the capture is not copied or saved");
        self.screen_tool.snap_output = None;
        self.screen_tool.snap_pending = None;
        self.screen_tool.snap_text.forget();
        self.drop_history_masters();
        self.editor_captures_lost();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::snap_delay::{SnapTrigger, snap_trigger};
    use super::{ToolKind, VerbStep, opens, tool_of, verb_step};
    use crate::platform::ModuleVerb;

    #[test]
    fn a_snap_verb_goes_the_hotkey_s_way_over_a_recording_or_a_delay_and_opens_no_session() {
        // Under way (ending or not), whatever else is open: the trigger.
        for (session, grab) in [(false, false), (true, false), (false, true)] {
            assert_eq!(verb_step(ModuleVerb::Snap, session, grab, true, false), VerbStep::SnapTrigger);
            assert_eq!(verb_step(ModuleVerb::Snap, session, grab, true, true), VerbStep::SnapTrigger);
        }
        // What the trigger does there: stop it, say it is saving, or stop the delay; never open.
        assert_eq!(snap_trigger(Some(false), false), SnapTrigger::Recording);
        assert_eq!(snap_trigger(Some(true), false), SnapTrigger::StillSaving);
        assert_eq!(verb_step(ModuleVerb::Snap, false, false, false, true), VerbStep::SnapTrigger);
        assert_eq!(snap_trigger(None, true), SnapTrigger::Delay);
        // Idle: it opens, and stays put when a session is open or a grab waits.
        assert_eq!(verb_step(ModuleVerb::Snap, false, false, false, false), VerbStep::SnapTrigger);
        assert_eq!(snap_trigger(None, false), SnapTrigger::Open);
        assert_eq!(verb_step(ModuleVerb::Snap, true, false, false, false), VerbStep::Skip);
        assert_eq!(verb_step(ModuleVerb::Snap, false, true, false, false), VerbStep::Skip);
    }

    #[test]
    fn the_pick_and_measure_verbs_are_unchanged_by_a_recording_or_a_delay() {
        for (verb, kind) in [(ModuleVerb::Pick, ToolKind::Pick), (ModuleVerb::Measure, ToolKind::Span)] {
            assert_eq!(verb_step(verb, false, false, false, false), VerbStep::Toggle(kind));
            assert_eq!(verb_step(verb, false, false, true, true), VerbStep::Toggle(kind), "{verb:?}");
            assert_eq!(verb_step(verb, true, false, false, false), VerbStep::Skip);
            assert_eq!(verb_step(verb, false, true, true, false), VerbStep::Skip);
        }
    }

    #[test]
    fn hexpick_s_launch_opens_the_loupe_and_its_measure_launch_opens_hexspan() {
        assert_eq!(tool_of(ModuleVerb::Pick), ToolKind::Pick);
        assert_eq!(tool_of(ModuleVerb::Measure), ToolKind::Span);
        assert_eq!(tool_of(ModuleVerb::Snap), ToolKind::Snap, "hexsnap.exe opens Hexsnap's bar");
    }

    #[test]
    fn a_verb_opens_its_tool_only_when_nothing_is_open_or_on_its_way() {
        assert!(opens(false, false));
        assert!(!opens(true, false), "an open session stays as it is");
        assert!(!opens(false, true), "a grab under way stays as it is");
        assert!(!opens(true, true));
    }
}
