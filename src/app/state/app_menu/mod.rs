//! The app a top bar names, and what the bars keep of it: each top bar
//! follows the window in front on its own screen as the window lists do, by
//! the same changes and never by a timer, and a name is measured only when
//! it changes. With no top bar there is nothing to follow. The menu the name
//! opens is in `open_menu`, what its rows do in `window_acts`.

// Submodules.
mod menu_facts;
mod open_menu;
mod window_acts;

// -- Crate Imports --
use super::AppState;
use crate::app::windows::app_name::{StandingOrder, named_window};
use crate::app::windows::bar_place::program_name;
use crate::app::windows::identity::program_path;
use crate::app::windows::model::WindowEntry;
use crate::config::BarPart;
use crate::platform::{ForeignWindow, WindowHandle, topmost_of};
use crate::ui::APP_NAME_TEXT;

/// A window as it was when a bar named it: a handle used again is another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NamedWindow {
    window: ForeignWindow,
    generation: u32,
}

impl NamedWindow {
    fn of(entry: &WindowEntry) -> NamedWindow {
        NamedWindow { window: entry.window(), generation: entry.generation }
    }
}

/// What the top bars' names and their menu keep.
#[derive(Default)]
pub(in crate::app::state) struct AppMenus {
    /// The window each top bar names.
    named: Vec<(WindowHandle, NamedWindow)>,
    open: Option<open_menu::OpenMenu>,
    /// The windows a menu sent to a place, until the arranger answers.
    placing: Vec<NamedWindow>,
    order: StandingOrder,
}

impl AppState {
    /// Bring each top bar's name in line with the window in front on its
    /// screen, and the cell with its menu, drawing the bars they change.
    pub(in crate::app::state) fn sync_app_names(&mut self) {
        self.app_menus.named.clear();
        let mut order = std::mem::take(&mut self.app_menus.order);
        for index in 0..self.bars.len() {
            if self.bars[index].spec.part != BarPart::TopBar {
                continue;
            }
            let handle = self.bars[index].handle;
            let open = self.app_menu_open(handle);
            let entry = self.named_on(&self.bars[index].monitor_device_name, &mut order);
            let shown = entry.map(|entry| (NamedWindow::of(entry), self.window_app_name(entry)));
            let (named, name) = shown.unzip();
            self.app_menus.named.extend(named.map(|named| (handle, named)));
            let core = self.render_device.text_core();
            let measure = |name: &str| core.measure_context().measure_text(name, APP_NAME_TEXT).width;
            if self.bars[index].bar.follow_app(open, name, measure) {
                handle.invalidate_all();
            }
        }
        order.end_pass(self.hives.switch.is_none());
        self.app_menus.order = order;
    }

    /// The window a top bar on `screen` names.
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
