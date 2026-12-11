//! A harness that drives Start the way the application does: presses, glides
//! of 16 ms steps on an injected clock, rests, releases, and the deadlines
//! Start asks for fired as their moments pass, with every edit committed
//! through the model and the layout handed back.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::config::{
    ArrangeRefusal, BarStyle, GRID_ROWS, IdSource, LayoutEdit, PanelSide, SettingsStore, arrange_shown,
    resolve_start_layout, store_from_text,
};
use crate::locale::{Catalog, TextKey};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::copy::edit_said;
use crate::ui::start::edit::Landing;
use crate::ui::start::{
    Start, StartAction, StartButton, StartContent, StartModifiers, StartOutcome, StartPlacement,
    StartPointerEvent, Target, start_size,
};

pub(in crate::ui::start) const STEP: Duration = Duration::from_millis(16);
/// What the application says when the page has no room for an edit.
const NO_ROOM: TextKey = TextKey::new("start.refusal.no_room");

pub(in crate::ui::start) struct Counter(pub(in crate::ui::start) u64);

impl IdSource for Counter {
    fn next_value(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}

/// Start over a store, driven like the application drives it.
pub(in crate::ui::start) struct Harness {
    pub(in crate::ui::start) start: Start,
    pub(in crate::ui::start) store: SettingsStore,
    pub(in crate::ui::start) now: Instant,
    pub(in crate::ui::start) ids: Counter,
    /// Every action Start asked for that was not an edit.
    pub(in crate::ui::start) actions: Vec<StartAction>,
    /// Every edit committed.
    pub(in crate::ui::start) edits: Vec<LayoutEdit>,
    /// Page dots, as the indicator would draw them: their boxes and pages.
    pub(in crate::ui::start) dots: Vec<(LogicalRect, usize)>,
}

impl Harness {
    pub(in crate::ui::start) fn new(text: &str, editing: bool) -> Harness {
        Harness::sized(text, editing, GRID_ROWS)
    }

    /// Start opened `rows` rows tall, as a shorter screen opens it.
    pub(in crate::ui::start) fn sized(text: &str, editing: bool, rows: u32) -> Harness {
        let store = store_from_text(text);
        let layout = resolve_start_layout(store.start(), &[]);
        let mut start = Start::new(crate::locale::Catalog::english());
        start.prepare_open(
            StartContent {
                catalog: crate::locale::Catalog::english(),
                layout,
                actions: Vec::new(),
                style: BarStyle::Premium,
                side: PanelSide::Right,
                lock_layout: false,
                lock_layout_in_config: false,
                commands: Default::default(),
                windows: Vec::new(),
                answer_sources: crate::ui::start::answers::utc_sources(),
                account: Default::default(),
            },
            StartPlacement {
                size: start_size(rows),
                seam: None,
                flush_edge: None,
                account_layout: Default::default(),
                notch_size: Default::default(),
            },
        );
        if editing {
            start.enter_edit_mode();
        }
        let mut harness = Harness {
            start,
            store,
            now: Instant::now(),
            ids: Counter(0),
            actions: Vec::new(),
            edits: Vec::new(),
            dots: Vec::new(),
        };
        harness.refresh_hits();
        harness
    }

    pub(in crate::ui::start) fn refresh_hits(&mut self) {
        let body = self.start.geometry().body;
        self.start.hits.clear();
        // Seven DIP a character stands in for the caption's measure.
        self.start.measure_strips_by(&mut |text| text.chars().count() as f32 * 7.0);
        self.start.record_tile_hits(body);
        self.start.record_folder_hits();
        let dots = self
            .dots
            .iter()
            .map(|(bounds, page)| (*bounds, Target::PageDot(*page)));
        self.start.hits.extend(dots);
    }

    /// Act on an outcome: commit an edit and hand the layout back.
    pub(in crate::ui::start) fn apply(&mut self, outcome: StartOutcome) {
        match outcome.action {
            StartAction::Edit(edit) => {
                let rows = self.start.shown_rows();
                let landing =
                    match arrange_shown(self.store.start(), &[], &edit, rows, &mut self.ids, &[], &|_| None) {
                        Ok(arrangement) => {
                            let (next, _) = self
                                .store
                                .with_operations(&arrangement.operations)
                                .expect("the step applies");
                            self.store = next;
                            Landing {
                                page: arrangement.page,
                                focus: arrangement.focus,
                                to_name: arrangement.to_name,
                                to_name_tab: arrangement.to_name_tab,
                                announcement: edit_said(
                                    &arrangement.announcement,
                                    Catalog::english(),
                                ),
                                offers_redo: false,
                                refusal: false,
                            }
                        }
                        // The page's refusal is said, as the application says it.
                        Err(ArrangeRefusal::NoRoom) => Landing {
                            announcement: Some(Catalog::english().text(NO_ROOM).to_owned()),
                            refusal: true,
                            ..Landing::default()
                        },
                        Err(_) => Landing::default(),
                    };
                self.edits.push(edit);
                let layout = resolve_start_layout(self.store.start(), &[]);
                self.start.set_layout(layout, landing, self.now);
            }
            StartAction::None => {}
            action => self.actions.push(action),
        }
        self.refresh_hits();
    }

    /// Let time pass by one step, firing what came due.
    pub(in crate::ui::start) fn tick(&mut self) {
        self.now += STEP;
        for _ in 0..8 {
            match self.start.deadline() {
                Some(at) if at <= self.now => {
                    let outcome = self.start.on_deadline_at(self.now);
                    self.apply(outcome);
                }
                _ => break,
            }
        }
    }

    pub(in crate::ui::start) fn rest(&mut self, milliseconds: u64) {
        for _ in 0..milliseconds / 16 {
            self.tick();
        }
    }

    pub(in crate::ui::start) fn pointer(&mut self, event: StartPointerEvent) {
        let outcome = self.start.on_pointer_at(event, self.now);
        self.apply(outcome);
    }

    pub(in crate::ui::start) fn press(&mut self, at: LogicalPoint, touch: bool) {
        self.pointer(StartPointerEvent::Pressed {
            position: at,
            button: StartButton::Primary,
            modifiers: StartModifiers::default(),
            touch,
        });
    }

    pub(in crate::ui::start) fn move_to(&mut self, at: LogicalPoint) {
        self.pointer(StartPointerEvent::Moved { position: at });
        self.tick();
    }

    /// Glide from `from` to `to` in `steps` moves, one every 16 ms.
    pub(in crate::ui::start) fn glide(&mut self, from: LogicalPoint, to: LogicalPoint, steps: u32) {
        for step in 1..=steps {
            let fraction = step as f32 / steps as f32;
            self.move_to(point(
                from.x + (to.x - from.x) * fraction,
                from.y + (to.y - from.y) * fraction,
            ));
        }
    }

    pub(in crate::ui::start) fn release(&mut self, at: LogicalPoint) {
        self.pointer(StartPointerEvent::Released {
            position: at,
            button: StartButton::Primary,
            modifiers: StartModifiers::default(),
        });
    }

    /// Press on `from`, lift past the threshold, and glide to `to`.
    pub(in crate::ui::start) fn lift_to(&mut self, from: LogicalPoint, to: LogicalPoint) {
        self.press(from, false);
        self.move_to(point(from.x + 10.0, from.y));
        assert!(self.start.arrange.drag.is_some(), "the tile lifted");
        self.glide(point(from.x + 10.0, from.y), to, 12);
    }

    /// Esc until no folder, name field or menu is open.
    pub(in crate::ui::start) fn settle_transients(&mut self) {
        for _ in 0..4 {
            let open = self.start.arrange.folder.is_some()
                || self.start.arrange.name.is_some()
                || self.start.arrange.menu.is_some();
            if !open {
                break;
            }
            let outcome = self.start.on_key_at(
                crate::ui::start::StartKeyEvent::Pressed {
                    key: crate::ui::start::StartKey::Escape,
                    modifiers: StartModifiers::default(),
                    repeat: false,
                },
                self.now,
            );
            self.apply(outcome);
        }
    }

    /// Every tile's target in the store's layout, sorted.
    pub(in crate::ui::start) fn targets(&self) -> Vec<String> {
        let layout = resolve_start_layout(self.store.start(), &[]);
        let mut found: Vec<String> = layout.tiles().map(|tile| format!("{:?}", tile.target)).collect();
        found.sort();
        found
    }
}

pub(in crate::ui::start) fn point(x: f32, y: f32) -> LogicalPoint {
    LogicalPoint { x, y }
}

/// A page of `count` medium app tiles, `T0` onward.
pub(in crate::ui::start) fn page_of(count: usize) -> String {
    let mut text = String::from("[page.p1]\norder = 1\n");
    for index in 0..count {
        text.push_str(&format!(
            "[tile.t{index}]\nparent = page.p1\norder = {}\nsize = medium\ntarget = app:A{index}!App\nlabel = T{index}\n",
            index + 1
        ));
    }
    text
}

/// The centre of medium tile `index` on a page of mediums.
pub(in crate::ui::start) fn centre(index: usize) -> LogicalPoint {
    let column = (index % 6) as f32;
    let row = (index / 6) as f32;
    point(16.0 + column * 96.0 + 44.0, 104.0 + row * 96.0 + 44.0)
}

/// The item drawn under `at` on the page shown, if any.
pub(in crate::ui::start) fn item_under(start: &Start, at: LogicalPoint) -> Option<usize> {
    start
        .item_places()
        .into_iter()
        .find(|(_, rect)| rect.contains(at))
        .map(|(index, _)| index)
}
