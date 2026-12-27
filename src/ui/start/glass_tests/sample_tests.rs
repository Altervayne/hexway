//! The states of Start its glass is looked at in, and a frame of one as it
//! stands on screen: the base and every layer of its scene over it, each at
//! its place, order and opacity.

// -- Std Imports --
use std::rc::Rc;
use std::time::Duration;

// -- Crate Imports --
use crate::config::{StartItem, TileTarget};
use crate::render::theme::{GlassPanel, Palette};
use crate::render::{Error as RenderError, Fill, LayerContent, LayerKey, LayerPainter, LayerScene, LayerSpec, RenderContext, RenderDevice, Shape};
use crate::ui::bar::{CallKind, CallShown, SlotBadge};
use crate::ui::glass_frame_tests::Frame;
use crate::ui::start::commands::{SideSlot, SideTarget};
use crate::ui::start::drag::Spot;
use crate::ui::start::drag::drag_harness::{Harness, point};
use crate::ui::start::edit::NameSubject;
use crate::ui::start::{
    AccountView, AppList, Rendition, Start, StartActionEntry, StartApp, StartKey, StartKeyEvent, StartPainter, StartWindow, Target, layers, layers_arrange,
    start_tests,
};
use crate::ui::widget::QuickAction;

/// A panel of tabs, a group, a label, tiles of every size and one whose app
/// is gone.
const PAGE: &str = "[page.p1]\norder = 1\nname = Work\n[page.p2]\norder = 2\nname = Home\n\
    [container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 12x4\n\
    [tab.one]\nparent = container.c\norder = 1\nname = Proton\n\
    [tab.two]\nparent = container.c\norder = 2\nname = Communication\n\
    [tile.mail]\nparent = tab.one\norder = 1\ncol = 0\nrow = 0\nsize = medium\ntarget = app:Mail!App\nlabel = Mail\n\
    [folder.f]\nparent = tab.one\norder = 2\ncol = 2\nrow = 0\nsize = medium\nname = Box\n\
    [tile.a]\nparent = folder.f\norder = 1\nsize = medium\ntarget = app:A!App\nlabel = Alpha\n\
    [tile.b]\nparent = folder.f\norder = 2\nsize = medium\ntarget = app:B!App\nlabel = Beta\n\
    [label.inner]\nparent = tab.one\norder = 3\ncol = 5\nrow = 0\nsize = 2x1\ntext = Head\n\
    [tile.page]\nparent = page.p1\norder = 2\ncol = 0\nrow = 4\nsize = medium\ntarget = app:Page!App\nlabel = Page\n\
    [label.outer]\nparent = page.p1\norder = 3\ncol = 2\nrow = 4\nsize = 4x1\ntext = Tools\n\
    [tile.wide]\nparent = page.p1\norder = 4\ncol = 2\nrow = 5\nsize = wide\ntarget = app:Wide!App\nlabel = Wide one\n\
    [tile.large]\nparent = page.p1\norder = 5\ncol = 6\nrow = 4\nsize = large\ntarget = app:Large!App\nlabel = Large one\n\
    [tile.small]\nparent = page.p1\norder = 6\ncol = 10\nrow = 4\nsize = small\ntarget = app:Small!App\nlabel = Small\n";

fn app(name: &str, is_new: bool) -> StartApp {
    let parsing_name = format!("{name}!App");
    StartApp { name: name.to_owned(), parsing_name: parsing_name.clone(), link_target: None, module: None, is_new, jump_id: parsing_name }
}

fn window(id: u64, title: &str, app: &str, attention: bool) -> StartWindow {
    StartWindow {
        id,
        title: title.to_owned(),
        app_name: app.to_owned(),
        app: id,
        icon: None,
        initial: 'W',
        targets: vec![TileTarget::App(format!("{app}!App"))],
        launchable: true,
        active: id == 1,
        attention,
    }
}

const APPS: [&str; 9] = ["Mail", "A", "B", "Page", "Wide", "Large", "Small", "Calendar", "Editor"];

/// Home over the sample page, in edit mode or not.
fn home(editing: bool) -> Start {
    furnished(Harness::new(PAGE, editing).start)
}

/// `start` with apps, windows, a person and a side panel.
fn furnished(mut start: Start) -> Start {
    start.set_apps(AppList { apps: APPS.map(|name| app(name, name == "Editor")).into(), known: true, identities: Vec::new() });
    let action = |label: &str| SideTarget::Action { label: label.to_owned(), action: QuickAction::Snip };
    start.runs.commands.side = vec![
        SideSlot::Action(action("Downloads")),
        SideSlot::Divider,
        SideSlot::Icons(vec![action("Snip"), action("Record")]),
        SideSlot::Action(action("This PC")),
    ];
    start.account.view = AccountView { name: Some("Ada Lovelace".to_owned()), ..AccountView::default() };
    let entry = |label: &str, action, confirm: Option<&str>| StartActionEntry {
        label: label.to_owned(),
        action,
        confirm: confirm.map(str::to_owned),
        keywords: String::new(),
        note: None,
    };
    start.actions = vec![entry("Lock", QuickAction::Lock, None), entry("Restart", QuickAction::Restart, Some("Restart?"))];
    start.windows = vec![window(1, "Notes - Wide", "Wide", false), window(2, "Letter", "Mail", true)];
    let calls = [("Page", CallKind::Attention), ("Wide", CallKind::Error), ("Large", CallKind::Paused)];
    start.set_tile_badges(
        calls.map(|(name, kind)| {
            let call = Some(CallShown { kind, breath: None });
            (TileTarget::App(format!("{name}!App")), SlotBadge { call, ..SlotBadge::default() })
        }).into(),
        true,
    );
    start
}

pub(super) fn typed(query: &str) -> Start {
    let mut start = home(false);
    query.chars().for_each(|character| {
        start.on_key(StartKeyEvent::Character(character));
    });
    assert!(start.in_results());
    start
}

/// What Start shows on its own ground.
pub(super) fn states() -> Vec<(&'static str, Start)> {
    let mut all_apps = home(false);
    all_apps.open_all_apps();
    let mut asks = typed("restart");
    asks.on_key(start_tests::press(StartKey::Enter, false));
    // Its answers are dimmed until it arms.
    asks.on_key(StartKeyEvent::Released(StartKey::Enter));
    asks.confirm.as_mut().expect("a confirm").age(Duration::from_secs(2));
    let mut scrolled = long_list();
    scroll_between_words(&mut scrolled);
    let mut windows = home(false);
    windows.show_windows_view();
    vec![
        ("home", home(false)),
        ("edit", home(true)),
        ("all apps", all_apps),
        ("scrolled", scrolled),
        ("dragging", dragging(false)),
        ("results", typed("a")),
        ("answer", typed("12*3")),
        ("no match", typed("zzzz")),
        ("confirm", asks),
        ("windows", windows),
    ]
}

/// All apps, longer than its page.
fn long_list() -> Start {
    let mut start = home(false);
    let more = ('C'..='Z').map(|letter| app(&format!("{letter} program"), false));
    start.set_apps(AppList { apps: APPS.map(|name| app(name, false)).into_iter().chain(more).collect(), known: true, identities: Vec::new() });
    start.open_all_apps();
    start
}

/// Scroll the list to where neither end of its page cuts through a line's
/// words: a letter cut in two is no measure of what it stands on.
fn scroll_between_words(start: &mut Start) {
    let page = start.all_apps_viewport();
    let whole = |start: &Start| {
        start.app_line_places().iter().all(|(_, line)| {
            let middle = (line.top + line.bottom) / 2.0;
            middle - 10.0 >= page.top && middle + 10.0 <= page.bottom
        })
    };
    let reached = (40..600).find(|scroll| {
        start.arrange.all_apps.as_mut().expect("the list").scroll = *scroll as f32;
        whole(start)
    });
    assert!(reached.is_some());
}

/// The tile "Page" held by the pointer over an empty cell, or over the middle
/// of another tile until they would group.
pub(super) fn dragging(groups: bool) -> Start {
    let mut harness = Harness::new(PAGE, true);
    harness.start = furnished(harness.start);
    harness.refresh_hits();
    let to = if groups { point(516.0, 316.0) } else { point(60.0, 550.0) };
    harness.lift_to(point(60.0, 340.0), to);
    harness.rest(1200);
    harness.start
}

/// Start before and after something is laid over it.
pub(super) fn laid_over() -> Vec<(&'static str, Start, Start)> {
    let mut renamed = home(true);
    let tile = renamed.current_items().iter().position(|item| matches!(item, StartItem::Tile(tile) if tile.label == "Page")).expect("the tile");
    renamed.begin_rename(NameSubject::Item(renamed.spot_address(Spot::page(tile)).expect("its address")));
    let mut menu = home(false);
    menu.open_menu_on(Some(Target::Tile(tile)), point(60.0, 340.0));
    assert!(menu.arrange.menu.is_some());
    let mut letters = long_list();
    letters.arrange.all_apps.as_mut().expect("the list").letters = true;
    vec![
        ("a tile renamed", home(true), renamed),
        ("a menu on a tile", home(false), menu),
        ("the letter grid", long_list(), letters),
        ("a tile over another", dragging(false), dragging(true)),
    ]
}

/// The dragged tile, as its own window paints it.
pub(super) struct Lifted<'a>(pub(super) &'a Start, pub(super) &'a Palette);

impl LayerPainter for Lifted<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        self.0.paint_lifted(context, self.1, point(40.0, 40.0), Rendition::Full)
    }

    fn scene(&mut self) -> LayerScene {
        LayerScene { layers: Vec::new() }
    }

    fn paint_layer(&mut self, _key: LayerKey, _context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}

/// What opens over Start's content, by the layers each brings.
pub(super) fn opened_over() -> Vec<(&'static str, Start, LayerKey)> {
    let mut power = home(false);
    power.power_menu_open = true;
    let mut group = home(false);
    group.open_folder_at(0, Some(1));
    let mut account = home(false);
    account.open_account_menu(false);
    vec![
        ("power menu", power, layers::MENU_KEY),
        ("group", group, layers_arrange::OVERLAY_KEY),
        ("account menu", account, layers_arrange::CONTEXT_KEY),
    ]
}

/// The whole of Start as it is on screen.
pub(super) struct Whole<'a>(pub(super) StartPainter<'a>);

impl LayerPainter for Whole<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        self.0.paint_base(context)?;
        for LayerSpec { key, content, bounds, corner_radius, opacity, .. } in self.0.scene().layers {
            match content {
                _ if opacity == 0.0 => {}
                LayerContent::Solid(color) => {
                    let shape = Shape::RoundedRect { bounds, radius: corner_radius };
                    context.fill_shape(&shape, Fill::Solid(color.with_alpha(color.alpha * opacity)))?;
                }
                LayerContent::Painted => context.with_clip(bounds, |context| self.0.paint_layer(key, context))?,
            }
        }
        Ok(())
    }

    fn scene(&mut self) -> LayerScene {
        LayerScene { layers: Vec::new() }
    }

    fn paint_layer(&mut self, _key: LayerKey, _context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}

/// `start` drawn as `palette` has it, on `glass` or not.
pub(in crate::ui::start) fn whole(device: &RenderDevice, start: &mut Start, palette: &Palette, glass: Option<&Rc<GlassPanel>>, dpi: u32) -> Frame {
    start.set_glass(glass.cloned());
    let size = start.size;
    Frame::of(device, &mut Whole(StartPainter { start, palette }), size, dpi)
}

/// The middle of every control of `start` that is drawn, one of each kind.
pub(super) fn controls(start: &Start) -> Vec<(Target, crate::render::LogicalPoint)> {
    let mut kinds = Vec::new();
    let mut found = Vec::new();
    for (bounds, target) in &start.hits {
        let kind = std::mem::discriminant(target);
        if !kinds.contains(&kind) {
            kinds.push(kind);
            let middle = crate::render::LogicalPoint { x: (bounds.left + bounds.right) / 2.0, y: (bounds.top + bounds.bottom) / 2.0 };
            found.push((*target, middle));
        }
    }
    found
}
