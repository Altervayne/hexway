//! The app a top bar names, and what the bars keep of it: each top bar
//! follows the window in front on its own screen as the window lists do, by
//! the same changes and never by a timer, and a name is measured only when
//! it changes. An app window of Hexway's own is named as any other; its bars,
//! Start, menus and notices are not, and leave the name of what they opened
//! over. With no top bar there is nothing to follow. The menu the name
//! opens is in `open_menu`, what its rows do in `window_acts`; the app's own
//! menus after the name are read by `menu_follow` and open in `entry_menu`.

// Submodules.
mod entry_choice;
mod entry_lines;
mod entry_menu;
mod entry_use;
mod menu_facts;
mod menu_follow;
mod menu_reads;
mod menu_use;
mod menu_worker;
mod open_menu;
mod own_window;
mod window_acts;

pub(in crate::app) use menu_worker::AppMenusWorker;

// -- Crate Imports --
use super::AppState;
use crate::app::windows::app_name::{StandingOrder, named_window};
use crate::app::windows::bar_place::program_name;
use crate::app::windows::identity::program_path;
use crate::app::windows::model::WindowEntry;
use crate::app::windows::own_fronts::OwnFronts;
use crate::config::BarPart;
use crate::platform::{ForeignWindow, WindowHandle, topmost_of};
use crate::ui::APP_NAME_TEXT;
use own_window::OwnNamed;

/// A window as it was when a bar named it: a handle used again is another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct NamedWindow {
    window: ForeignWindow,
    generation: u32,
}

impl NamedWindow {
    fn of(entry: &WindowEntry) -> NamedWindow {
        NamedWindow { window: entry.window(), generation: entry.generation }
    }
}

/// What a bar names.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Named {
    /// Another program's window.
    App(NamedWindow),
    /// An app window of Hexway's own.
    Own(OwnNamed),
}

/// What the top bars' names and their menu keep.
#[derive(Default)]
pub(in crate::app::state) struct AppMenus {
    /// The window each top bar names.
    named: Vec<(WindowHandle, Named)>,
    open: Option<open_menu::OpenMenu>,
    /// The menu bars of the windows named, and the use of one under way.
    reads: menu_reads::MenuReads,
    used: menu_use::MenuUse,
    /// The windows a menu sent to a place, until the arranger answers.
    placing: Vec<NamedWindow>,
    order: StandingOrder,
    /// Hexway's own app windows as they came to the front.
    fronts: OwnFronts<OwnNamed>,
}

impl AppState {
    /// Bring each top bar's name in line with the window in front on its
    /// screen, and the cell with its menu, drawing the bars they change.
    pub(in crate::app::state) fn sync_app_names(&mut self) {
        self.app_menus.named.clear();
        let mut fronts = std::mem::take(&mut self.app_menus.fronts);
        fronts.follow(self.own_in_front(), self.windows.model.count(), |own| self.is_own_open(own));
        let mut order = std::mem::take(&mut self.app_menus.order);
        for index in 0..self.bars.len() {
            if self.bars[index].spec.part != BarPart::TopBar {
                continue;
            }
            let handle = self.bars[index].handle;
            let open = self.open_part(handle);
            let screen = &self.bars[index].monitor_device_name;
            let entry = self.named_on(screen, &mut order);
            let own = fronts.named(|own| self.own_stands_on(own, screen), entry.map(|entry| entry.last_active));
            let shown = match (own, entry) {
                (Some(own), _) => Some((Named::Own(own), self.own_window_name(own.own))),
                (None, Some(entry)) => Some((Named::App(NamedWindow::of(entry)), self.window_app_name(entry))),
                (None, None) => None,
            };
            let (named, name) = shown.unzip();
            self.app_menus.named.extend(named.map(|named| (handle, named)));
            let entries = self.menu_words_of(named);
            let core = self.render_device.text_core();
            let width = |words: &str, style| core.measure_context().measure_text(words, style).width;
            let followed = self.bars[index].bar.follow_app_entries(entries, width);
            if self.bars[index].bar.follow_app(open, name, |name| width(name, APP_NAME_TEXT)) || followed {
                handle.invalidate_all();
            }
        }
        order.end_pass(self.hives.switch.is_none());
        self.app_menus.order = order;
        self.app_menus.fronts = fronts;
        self.follow_menu_reads();
    }

    /// The window of another program a top bar on `screen` names.
    fn named_on(&self, screen: &str, order: &mut StandingOrder) -> Option<&WindowEntry> {
        let model = &self.windows.model;
        let active = model.active().map(WindowEntry::bits);
        named_window(model.entries(), active, screen, |window| self.windows.net.hides(window), |windows| {
            order.topmost(windows, topmost_of)
        })
    }

    /// The name of the app a window is of: the installed app's, the
    /// program's, else the window's own title.
    fn window_app_name(&self, entry: &WindowEntry) -> String {
        let name = match self.windows.lookup.app_of(entry) {
            Some(app) => app.display_name.clone(),
            None => program_name(program_path(entry)),
        };
        if name.is_empty() { entry.reading.title.clone() } else { name }
    }
}
