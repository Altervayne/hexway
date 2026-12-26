//! What is asked before the history is cleared or an app is kept out of it,
//! over the whole panel: the question, a choice that can be ticked, Cancel
//! and the button that does it. That button arms after a moment, and later
//! under the pointer that opened it. An Enter or a click that began before
//! then does nothing, nor does an Enter held down.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::acts::{BoardAct, asking};
use super::layout::rect;
use super::pointer::Target;
use super::BoardPanel;
use crate::locale::TextKey;
use crate::render::{LogicalRect, TextStyle};
use crate::ui::controls::{CHECKBOX_SIDE, keycap_width, wrap};
use crate::ui::copy::{
    BOARD_CLEAR, BOARD_CLEAR_ASK, BOARD_CLEAR_ASK_ALL, BOARD_CLEAR_PINS, BOARD_EVERYTHING, BOARD_EVERYTHING_ASK, BOARD_EVERYTHING_WHAT, BOARD_NEVER,
    BOARD_NEVER_ASK, BOARD_NEVER_REMOVE, HISTORY_CONFIRM_CANCEL, KEY_ENTER, KEY_ESCAPE,
};
use crate::ui::start::{Arming, StartKey, StartKeyEvent};
use crate::ui::status::PanelOutcome;

const WIDTH: f32 = 360.0;
const PADDING: f32 = 16.0;
const GAP: f32 = 10.0;
const LINE: f32 = 20.0;
const WHAT_LINE: f32 = 16.0;
const BUTTON: f32 = 28.0;
const BUTTON_PADDING: f32 = 12.0;
const BUTTON_GAP: f32 = 8.0;
/// Between a button's words and its key.
pub(super) const KEY_GAP: f32 = 6.0;

/// What is asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum AskWhat {
    /// Keep nothing more from `program`, whose name is `app`.
    NeverKeep { program: String, app: String },
    Clear,
    Everything,
}

/// The words of an ask in lines, and its buttons' widths.
#[derive(Clone, Debug, PartialEq)]
struct Fitted {
    /// The question, and as it is with the choice ticked.
    titles: [Vec<String>; 2],
    what: Vec<String>,
    tick: Option<String>,
    buttons: [f32; 2],
}

/// An open ask.
#[derive(Debug)]
pub(super) struct Ask {
    pub(super) what: AskWhat,
    /// The choice under the question is ticked.
    pub(super) ticked: bool,
    /// How many items of the app are kept.
    count: usize,
    pub(super) arming: Arming,
    /// When the Enter that is down went down here.
    entered: Option<Instant>,
    fitted: Option<Fitted>,
}

/// Where the parts of an ask lie, in the panel's own DIPs.
pub(super) struct AskLayout {
    pub(super) plate: LogicalRect,
    pub(super) title: Vec<(String, LogicalRect)>,
    pub(super) what: Vec<(String, LogicalRect)>,
    /// The choice: its row, and the words after the box.
    pub(super) tick: Option<(String, LogicalRect)>,
    pub(super) cancel: LogicalRect,
    pub(super) accept: LogicalRect,
}

impl Ask {
    pub(super) fn is_arming(&self) -> bool {
        self.arming.arms_at().is_some()
    }

    /// The words of the button that does it.
    pub(super) fn accept_words(&self) -> TextKey {
        match self.what {
            AskWhat::NeverKeep { .. } => BOARD_NEVER,
            AskWhat::Clear => BOARD_CLEAR,
            AskWhat::Everything => BOARD_EVERYTHING,
        }
    }
}

impl BoardPanel {
    /// Ask `what`, over everything. `pointer` is the double-click time when a
    /// click opened it.
    pub(super) fn ask(&mut self, what: AskWhat, pointer: Option<Duration>) -> PanelOutcome {
        let now = Instant::now();
        let count = match &what {
            AskWhat::NeverKeep { program, .. } => self.count_from(program),
            _ => 0,
        };
        let arming = pointer.map_or_else(|| Arming::begin(now, false), |double_click| Arming::begin_under_pointer(now, double_click));
        self.armed = None;
        self.acts.menu = None;
        self.acts.ask = Some(Ask { what, ticked: false, count, arming, entered: None, fitted: None });
        PanelOutcome::redraw(true)
    }

    /// How many items came from `program`, the pinned ones too.
    fn count_from(&self, program: &str) -> usize {
        let program = program.to_lowercase();
        let from = |source: &str| source.to_lowercase() == program;
        let items = self.listed.items().iter().filter(|item| !self.is_out(item));
        items.filter(|item| item.source.as_deref().is_some_and(from)).count()
    }

    /// Take one key while an ask is open.
    pub(super) fn ask_key(&mut self, event: StartKeyEvent) -> PanelOutcome {
        let now = Instant::now();
        let Some(ask) = &mut self.acts.ask else {
            return PanelOutcome::redraw(false);
        };
        match event {
            StartKeyEvent::Pressed { key: StartKey::Escape, repeat: false, .. } => return self.cancel_ask(),
            StartKeyEvent::Pressed { key: StartKey::Enter, repeat: false, .. } => {
                ask.arming.enter_pressed(now);
                ask.entered = Some(now);
            }
            StartKeyEvent::Released(StartKey::Enter) => {
                let armed = ask.entered.take().is_some_and(|began| ask.arming.is_armed(began));
                ask.arming.enter_released();
                if armed {
                    return self.accept_ask();
                }
            }
            StartKeyEvent::Character(' ') => return self.tick_ask(),
            _ => {}
        }
        PanelOutcome::redraw(false)
    }

    pub(super) fn cancel_ask(&mut self) -> PanelOutcome {
        self.acts.ask = None;
        PanelOutcome::redraw(true)
    }

    /// Tick the choice, or take the tick away.
    pub(super) fn tick_ask(&mut self) -> PanelOutcome {
        let Some(ask) = self.acts.ask.as_mut().filter(|ask| ask.fitted.as_ref().is_some_and(|fitted| fitted.tick.is_some())) else {
            return PanelOutcome::redraw(false);
        };
        ask.ticked = !ask.ticked;
        PanelOutcome::redraw(true)
    }

    /// The button was clicked, the press having begun at `began`.
    pub(super) fn click_ask(&mut self, began: Option<Instant>) -> PanelOutcome {
        let armed = self.acts.ask.as_ref().zip(began).is_some_and(|(ask, began)| ask.arming.is_armed(began));
        if armed { self.accept_ask() } else { PanelOutcome::redraw(true) }
    }

    fn accept_ask(&mut self) -> PanelOutcome {
        let Some(ask) = self.acts.ask.take() else {
            return PanelOutcome::redraw(false);
        };
        asking(match ask.what {
            AskWhat::NeverKeep { program, app } => {
                self.acts.left_out = Some((program, app));
                BoardAct::NeverKeep { remove: ask.ticked }
            }
            AskWhat::Clear => BoardAct::Clear { pinned: ask.ticked },
            AskWhat::Everything => BoardAct::ClearEverything,
        })
    }

    /// Break the words of the open ask into lines, once.
    pub(super) fn fit_ask(&mut self, measure: &dyn Fn(&str, TextStyle) -> f32) {
        let (catalog, room) = (self.catalog, self.ask_width() - PADDING * 2.0);
        let Some(ask) = self.acts.ask.as_mut().filter(|ask| ask.fitted.is_none()) else {
            return;
        };
        let (title, ticked, what, tick) = match &ask.what {
            AskWhat::NeverKeep { app, .. } => {
                let tick = (ask.count > 0).then(|| catalog.count(BOARD_NEVER_REMOVE, ask.count, []));
                (catalog.fill(BOARD_NEVER_ASK, [app]), None, None, tick)
            }
            AskWhat::Clear => {
                let tick = catalog.text(BOARD_CLEAR_PINS).to_owned();
                (catalog.text(BOARD_CLEAR_ASK).to_owned(), Some(catalog.text(BOARD_CLEAR_ASK_ALL)), None, Some(tick))
            }
            AskWhat::Everything => (catalog.text(BOARD_EVERYTHING_ASK).to_owned(), None, Some(catalog.text(BOARD_EVERYTHING_WHAT)), None),
        };
        let lines = |text: &str, style| wrap(&|text| measure(text, style), text, room);
        let button = |words: TextKey, style, key: TextKey| {
            let (words, key) = (measure(catalog.text(words), style), measure(catalog.text(key), TextStyle::Label));
            words.ceil() + KEY_GAP + keycap_width(key) + BUTTON_PADDING * 2.0
        };
        ask.fitted = Some(Fitted {
            titles: [&title, ticked.unwrap_or(&title)].map(|title| lines(title, TextStyle::BodyStrong)),
            what: what.map(|what| lines(what, TextStyle::Caption)).unwrap_or_default(),
            tick,
            buttons: [button(HISTORY_CONFIRM_CANCEL, TextStyle::Caption, KEY_ESCAPE), button(ask.accept_words(), TextStyle::CaptionStrong, KEY_ENTER)],
        });
    }

    fn ask_width(&self) -> f32 {
        WIDTH.min(self.size.width - PADDING * 2.0)
    }

    /// Where the open ask lies, once its words were measured.
    pub(super) fn ask_layout(&self) -> Option<AskLayout> {
        let ask = self.acts.ask.as_ref()?;
        let fitted = ask.fitted.as_ref()?;
        // The tick moves nothing, whichever question is the longer.
        let asked = fitted.titles.iter().map(Vec::len).max().unwrap_or(0);
        let block = |lines: usize, line: f32| if lines == 0 { 0.0 } else { lines as f32 * line + GAP };
        let height = PADDING * 2.0 + block(asked, LINE) + block(fitted.what.len(), WHAT_LINE)
            + block(usize::from(fitted.tick.is_some()), LINE) + BUTTON;
        let width = self.ask_width();
        let plate = rect((self.size.width - width) / 2.0, ((self.size.height - height) / 2.0).max(0.0).round(), width, height);
        let (left, room) = (plate.left + PADDING, width - PADDING * 2.0);
        let mut top = plate.top + PADDING;
        let mut stack = |lines: &[String], room_for: usize, line: f32| {
            let placed = lines.iter().enumerate().map(|(at, text)| (text.clone(), rect(left, top + line * at as f32, room, line))).collect();
            top += block(room_for, line);
            placed
        };
        let (title, what) = (stack(&fitted.titles[usize::from(ask.ticked)], asked, LINE), stack(&fitted.what, fitted.what.len(), WHAT_LINE));
        let tick: Vec<(String, LogicalRect)> = stack(fitted.tick.as_slice(), usize::from(fitted.tick.is_some()), LINE);
        let accept = rect(left + room - fitted.buttons[1], top, fitted.buttons[1], BUTTON);
        let cancel = rect(accept.left - BUTTON_GAP - fitted.buttons[0], top, fitted.buttons[0], BUTTON);
        Some(AskLayout { plate, title, what, tick: tick.into_iter().next(), cancel, accept })
    }

    /// What `point` is on while an ask is open: never anything under it.
    pub(super) fn ask_target(&self, point: crate::render::LogicalPoint) -> Option<Target> {
        let layout = self.ask_layout()?;
        match () {
            () if layout.accept.contains(point) => Some(Target::Accept),
            () if layout.cancel.contains(point) => Some(Target::Cancel),
            () if layout.tick.is_some_and(|(_, row)| row.contains(point)) => Some(Target::Tick),
            () => None,
        }
    }
}

/// Where the box of a choice stands in its `row`, and its words.
pub(super) fn tick_parts(row: LogicalRect) -> (LogicalRect, LogicalRect) {
    let side = CHECKBOX_SIDE;
    let mark = rect(row.left, row.top + (row.height() - side) / 2.0, side, side);
    (mark, LogicalRect { left: mark.right + 8.0, ..row })
}
