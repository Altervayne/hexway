//! The window `hexway-setup.exe` and `hexway.exe --uninstall` show: one
//! fixed 600 DIP wide window built from the settings window's parts. Hexway's
//! caption, a body that scrolls between it and the footer when the screen is
//! short, a heading and a card of one-line facts and checkbox rows, and a
//! footer with the language switch at its start and the buttons at its end,
//! the primary last. An inline confirm takes the footer. The window draws
//! and answers input here; what the buttons start runs in the application.

// Submodules.
mod body_draw;
#[cfg(test)]
mod budget_tests;
mod caption;
mod confirm;
mod confirm_input;
mod copy;
mod finish_page;
mod first_pages;
mod focus;
mod folder_refusal;
mod footer;
mod input;
#[cfg(test)]
mod input_tests;
#[cfg(test)]
mod licence_line_tests;
mod model;
#[cfg(test)]
mod modules_page_drawn_tests;
#[cfg(test)]
mod modules_page_tests;
mod option_draw;
#[cfg(test)]
mod option_tests;
mod page;
#[cfg(test)]
mod page_tests;
mod part_draw;
mod progress_page;
mod row_draw;
mod sheet_draw;
mod target;
mod tools_page;
#[cfg(test)]
mod tools_page_tests;
mod uninstall_page;
#[cfg(test)]
mod uninstall_words_tests;
mod where_line;

pub use input::InstallerOutcome;
pub use model::{
    Busy, FinishCase, FinishProblem, FolderRefusal, FolderRefused, InstallerFacts, InstallerFlow, InstallerModel,
    InstallerPage, InstallerProgram, LeftBehind, LinkMissing, LinksMissing, ModuleOffer, ModulesUndone, NotOpened, RunProgress,
    ProgressStep, RunFailure, SettingsEnd, TaskbarEnd,
};
pub use target::InstallerAction;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalPoint, LogicalRect, LogicalSize, RenderContext};
use crate::ui::start::Arming;
use confirm::ConfirmId;
use page::{Choices, PageSpec, page_spec};
use target::{CheckId, Target};
use tools_page::starting_modules;

/// The window's client, in DIPs, before a short screen clamps its height.
pub const INSTALLER_SIZE: LogicalSize = LogicalSize { width: 600.0, height: 472.0 };

/// What the window keeps clear of a short work area's edges, together.
const WORK_AREA_MARGIN: f32 = 16.0;

/// The caption's height.
pub const INSTALLER_CAPTION_HEIGHT: f32 = 40.0;

/// The window's client height on a work area `available` DIPs tall: its own
/// height, or the work area less a margin.
pub fn installer_height(available: f32) -> f32 {
    INSTALLER_SIZE.height.min((available - WORK_AREA_MARGIN).floor())
}

/// The caption's buttons, for the window's hit test: Minimize, then Close.
pub fn installer_caption_buttons(width: f32) -> [LogicalRect; 2] {
    caption::caption_cells(width)
}

/// The installer's window as the application keeps it.
pub struct InstallerView {
    model: InstallerModel,
    catalog: &'static Catalog,
    style: BarStyle,
    size: LogicalSize,
    active: bool,
    choices: Choices,
    scroll: f32,
    /// The body's height as last drawn, and the body's region.
    content_height: f32,
    body: LogicalRect,
    /// Where each target was drawn, in window coordinates.
    hits: Vec<(LogicalRect, Target)>,
    focus: Option<Target>,
    /// The focus ring shows: the keyboard moved the focus last.
    focus_visible: bool,
    hover: Option<Target>,
    pressed: Option<Target>,
    confirm: Option<(ConfirmId, Arming)>,
    /// A primary button acted at this spot until then: the second click of
    /// a double click lands on the next page and is ignored.
    guard: Option<(Instant, LogicalPoint)>,
    double_click: Duration,
    /// What just opened under this row: scroll it into view at the next draw.
    reveal: Option<CheckId>,
}

impl InstallerView {
    /// A view of `model` in `catalog`'s language, drawn in `style`; a
    /// confirm a click opens arms after `double_click` and a frame.
    pub fn new(model: InstallerModel, catalog: &'static Catalog, style: BarStyle, double_click: Duration) -> Self {
        let mut choices = Choices {
            start_menu: true,
            desktop: false,
            start_with_windows: model.facts.run_other,
            open_now: true,
            remove_settings: false,
            sheet: false,
            fresh_links: None,
            modules: starting_modules(model.flow, &model.facts),
            delete_history: false,
            tools: false,
        };
        choices.follow_flow(None, &model);
        InstallerView {
            model,
            catalog,
            style,
            size: INSTALLER_SIZE,
            active: true,
            choices,
            scroll: 0.0,
            content_height: 0.0,
            body: LogicalRect::default(),
            hits: Vec::new(),
            focus: None,
            focus_visible: false,
            hover: None,
            pressed: None,
            confirm: None,
            guard: None,
            double_click,
            reveal: None,
        }
    }

    /// Take a new model. A new page starts at its top with nothing focused
    /// or asking; the same page keeps its place, less a focus or confirm on
    /// a button it now disables.
    pub fn set_model(&mut self, model: InstallerModel) {
        let new_page = std::mem::discriminant(&model.page) != std::mem::discriminant(&self.model.page)
            || failure_of(&model.page) != failure_of(&self.model.page);
        // A folder that turns out to hold the install makes the page its
        // repair, its boxes ticked as recorded.
        if model.flow != self.model.flow {
            self.choices.follow_flow(Some(self.model.flow), &model);
            self.choices.modules = starting_modules(model.flow, &model.facts);
            self.choices.delete_history = false;
        }
        if new_page {
            self.scroll = 0.0;
            self.focus = None;
            self.focus_visible = false;
            self.confirm = None;
            self.choices.sheet = false;
            if let InstallerPage::Finish(case) = &model.page {
                // A fresh install opens Hexway at the end; an update only
                // when it was running, which reopened it already.
                self.choices.open_now = model.flow == InstallerFlow::Install && !case.reopened;
            }
        }
        self.model = model;
        if !new_page {
            self.settle_on_disabled();
        }
    }

    pub fn set_catalog(&mut self, catalog: &'static Catalog) {
        self.catalog = catalog;
    }

    pub fn set_size(&mut self, size: LogicalSize) {
        self.size = size;
    }

    /// Whether the window is the one in front.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// The window's name in its language.
    pub fn title(&self) -> &'static str {
        self.catalog.text(match self.model.program {
            InstallerProgram::Setup => copy::SETUP_WINDOW,
            InstallerProgram::Uninstaller => copy::UNINSTALLER_WINDOW,
        })
    }

    /// Whether the person is being asked to stop the run: it waits at its
    /// commit point until they answer.
    pub fn asks_to_stop(&self) -> bool {
        matches!(self.confirm, Some((ConfirmId::Cancel, _)))
    }

    /// When the open confirm arms, while it has not yet: a frame then shows
    /// its button at full strength.
    pub fn wake_at(&self) -> Option<Instant> {
        self.confirm.as_ref().and_then(|(_, arming)| arming.arms_at())
    }

    /// Draw the whole window.
    pub fn draw(&mut self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        self.hits.clear();
        let spec = page_spec(&self.model, self.choices, self.catalog);
        context.fill_rect(self.bounds(), palette.surface_base)?;
        let footer_top = self.draw_footer(context, palette, &spec)?;
        self.body = LogicalRect { top: INSTALLER_CAPTION_HEIGHT, bottom: footer_top, ..self.bounds() };
        self.draw_body(context, palette, &spec)?;
        self.draw_caption(context, palette)?;
        self.draw_focus(context, palette)
    }

    fn bounds(&self) -> LogicalRect {
        LogicalRect { left: 0.0, top: 0.0, right: self.size.width, bottom: self.size.height }
    }

    /// The page as it is now, for the input's rules.
    fn spec(&self) -> PageSpec {
        page_spec(&self.model, self.choices, self.catalog)
    }

    /// The farthest the body scrolls.
    fn scroll_limit(&self) -> f32 {
        (self.content_height - self.body.height()).max(0.0)
    }
}

/// The failure a progress page shows, so a new one counts as a new page.
fn failure_of(page: &InstallerPage) -> Option<RunFailure> {
    match page {
        InstallerPage::Progress(progress) => progress.failure,
        _ => None,
    }
}
