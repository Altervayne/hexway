//! Each open of Start: the content the application hands over, where Start
//! sits, and a fresh state for the open; and where it sits again when a
//! display change moves it while it is open.

// -- Crate Imports --
use super::Start;
use super::content::{StartContent, StartPlacement};

impl Start {
    /// Prepare one open: the content, the look, where Start sits, and a fresh
    /// state (first page, no query, caret in search, out of edit mode). The
    /// sweep and the caret start again.
    pub fn prepare_open(&mut self, content: StartContent, placement: StartPlacement) {
        let StartContent {
            catalog,
            layout,
            actions,
            style,
            side,
            lock_layout,
            lock_layout_in_config,
            commands,
            windows,
            answer_sources,
            account,
        } = content;
        self.catalog = catalog;
        self.answer_sources = Some(answer_sources);
        self.windows = windows;
        self.account.view = account;
        self.account.tip = None;
        self.runs.commands = commands;
        self.runs.ask = None;
        self.picker.open = None;
        self.actions = actions;
        self.style = style;
        self.side = side;
        self.size = placement.size;
        self.seam = placement.seam;
        self.flush_edge = placement.flush_edge;
        self.account.layout = placement.account_layout;
        self.account.notch_size = placement.notch_size;
        self.page = 0;
        self.focus = None;
        self.arrange.reset_for_open();
        self.take_layout(layout, std::time::Instant::now());
        self.arrange.layout_locked = lock_layout;
        self.arrange.lock_set_in_config = lock_layout_in_config;
        self.query.clear();
        self.lines.clear();
        self.selected = None;
        self.scroll = 0.0;
        self.windows_view = false;
        self.hover = None;
        self.pressed = None;
        self.press_began = None;
        self.enter_down = false;
        self.menu_enter_held = false;
        self.power_menu_open = false;
        self.confirm = None;
        self.closing = false;
        self.last_wheel = None;
        self.motion.on_open();
    }

    /// Place this open again where a display change moved it: its size, its
    /// seam, the edge it sits flush on and the account layout that fits
    /// there. The query, the page and the focus stay as they are.
    pub fn place_again(&mut self, placement: StartPlacement) {
        self.size = placement.size;
        self.seam = placement.seam;
        self.flush_edge = placement.flush_edge;
        self.account.layout = placement.account_layout;
        self.account.notch_size = placement.notch_size;
    }

    /// Open on the Windows section (Win+T): every window, the first selected,
    /// until the first typed character.
    pub fn show_windows_view(&mut self) {
        self.windows_view = true;
        self.refilter();
    }
}
